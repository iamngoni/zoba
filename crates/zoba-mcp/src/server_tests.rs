//
//  Zoba
//  server_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for speaking MCP, with the lines agents send.

use std::{collections::HashSet, sync::Mutex};

use serde_json::Value as Json;
use tokio::{
    io::{
        AsyncBufReadExt as _, AsyncWriteExt as _, BufReader, DuplexStream, ReadHalf, WriteHalf,
        duplex, split,
    },
    task::JoinHandle,
};

use super::*;
use crate::{
    Door,
    desk::lock,
    testing::{HOME, Office, screen},
};

/// An agent that is connected to Zoba by itself.
struct Chat {
    to: WriteHalf<DuplexStream>,
    from: BufReader<ReadHalf<DuplexStream>>,
    asked: u64,
    /// What every request says about the agent, in the newest protocol.
    meta: Option<Json>,
    served: JoinHandle<io::Result<()>>,
}

impl Chat {
    fn start(relay: Relay) -> Self {
        let (own, theirs) = duplex(1 << 16);
        let (from, to) = split(theirs);
        let served = tokio::spawn(serve(relay, from, to));
        let (from, to) = split(own);
        Self {
            to,
            from: BufReader::new(from),
            asked: 0,
            meta: None,
            served,
        }
    }

    async fn say(&mut self, line: Json) {
        let line = format!("{line}\n");
        self.to.write_all(line.as_bytes()).await.unwrap();
    }

    /// Asks for something, and gives the whole answer.
    async fn ask(&mut self, method: &str, mut params: Json) -> Json {
        self.asked += 1;
        if let Some(meta) = &self.meta {
            params["_meta"] = meta.clone();
        }
        self.say(json!({
            "jsonrpc": "2.0", "id": self.asked, "method": method, "params": params,
        }))
        .await;
        let mut line = String::new();
        self.from.read_line(&mut line).await.unwrap();
        let answer: Json = serde_json::from_str(&line).unwrap();
        assert_eq!(answer["id"], json!(self.asked), "{line}");
        answer
    }

    /// Greets the way agents did until 2026.
    async fn initialize(&mut self, client: Json) -> Json {
        let hello = json!({
            "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": client,
        });
        let welcome = self.ask("initialize", hello).await;
        self.say(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
            .await;
        welcome["result"].clone()
    }

    async fn use_tool(&mut self, name: &str, args: Json) -> Json {
        let params = json!({"name": name, "arguments": args});
        self.ask("tools/call", params).await["result"].clone()
    }

    /// Goes away, as agents do: by closing what Zoba listens to.
    async fn leave(self) {
        let Self {
            to, from, served, ..
        } = self;
        drop((to, from));
        served.await.unwrap().unwrap();
    }
}

/// A relay to an office, whose door is opened when it is needed.
fn relay(office: &Office) -> (Relay, Arc<Mutex<Option<Door>>>) {
    let door: Arc<Mutex<Option<Door>>> = Arc::default();
    let own = Arc::clone(&door);
    let desk = office.desk.clone();
    let places = office.desk.engine().places();
    let relay = Relay::new(places, Some(office.at("")), move || {
        *lock(&own) = Some(Door::open(&desk, desk.engine().places())?);
        Ok(())
    });
    (relay, door)
}

fn run<T>(work: impl Future<Output = T>) -> T {
    let runtime = Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(work)
}

fn client(name: &str) -> Json {
    json!({"name": name, "version": "1.0"})
}

#[test]
fn an_agent_that_designs_nothing_starts_nothing() {
    let office = Office::new();
    let (relay, door) = relay(&office);
    run(async {
        let mut chat = Chat::start(relay);
        let welcome = chat.initialize(client("claude-code")).await;
        assert_eq!(welcome["protocolVersion"], "2025-06-18");
        assert_eq!(welcome["serverInfo"]["name"], "zoba");
        assert_eq!(welcome["serverInfo"]["version"], RELEASE);
        let about = welcome["instructions"].as_str().unwrap();
        assert!(about.starts_with("Zoba is a design tool"), "{about}");
        assert_eq!(chat.ask("ping", json!({})).await["result"], json!({}));
        let tools = chat.ask("tools/list", json!({})).await;
        let tools = tools["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), Tool::ALL.len());
        for (tool, own) in tools.iter().zip(Tool::ALL) {
            assert_eq!(tool["name"], own.name);
            assert_eq!(tool["description"], own.about);
            assert_eq!(tool["annotations"]["readOnlyHint"], own.only_reads);
            assert_eq!(tool["annotations"]["destructiveHint"], false);
            assert_eq!(tool["_meta"]["anthropic/maxResultSizeChars"], LETTERS);
            assert_eq!(tool["inputSchema"]["type"], "object", "{}", own.name);
        }
        chat.leave().await;
    });
    assert!(lock(&door).is_none(), "Zoba was started for nothing");
}

#[test]
fn tools_are_used_the_way_agents_do_it() {
    let office = Office::new();
    office.add(HOME, &[screen()]);
    let (relay, _door) = relay(&office);
    run(async {
        let mut chat = Chat::start(relay);
        chat.initialize(client("codex-mcp-client")).await;
        let args = json!({"file": HOME, "code": "update('Rent', {text: 'Gas'}); print('done')"});
        let done = chat.use_tool("edit", args).await;
        assert_eq!(done["isError"], false, "{done}");
        let said = done["content"][0]["text"].as_str().unwrap();
        assert!(said.starts_with("done\n"), "{said}");
        let seen = chat
            .use_tool("screenshot", json!({"file": HOME, "layers": ["Home"]}))
            .await;
        let parts = seen["content"].as_array().unwrap();
        let picture = parts.iter().find(|part| part["type"] == "image").unwrap();
        assert_eq!(picture["mimeType"], "image/png");
        assert!(picture["data"].as_str().unwrap().starts_with("iVBOR"));
        // What can't be done is told where agents look for it.
        let refused = chat.use_tool("read", json!({"file": "nowhere.zob"})).await;
        assert_eq!(refused["isError"], true);
        let why = refused["content"][0]["text"].as_str().unwrap();
        assert!(why.contains("there is no design at"), "{why}");
        let without = chat.ask("tools/call", json!({"name": "files"})).await;
        assert_eq!(without["result"]["isError"], false, "{without}");
        let names: Vec<_> = office.desk.engine().agents();
        assert_eq!(names[0].to_string(), "Codex");
        chat.leave().await;
    });
}

#[test]
fn the_newest_protocol_works_without_a_greeting() {
    let office = Office::new();
    office.add(HOME, &[screen()]);
    let (relay, _door) = relay(&office);
    run(async {
        let mut chat = Chat::start(relay);
        chat.meta = Some(json!({
            "io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientInfo": client("gemini-cli-mcp-client"),
            "io.modelcontextprotocol/clientCapabilities": {},
        }));
        let found = chat.ask("server/discover", json!({})).await;
        let versions = found["result"]["supportedVersions"].as_array().unwrap();
        assert!(versions.contains(&json!("2026-07-28")), "{found}");
        assert!(found["result"]["instructions"].is_string(), "{found}");
        let tools = chat.ask("tools/list", json!({})).await;
        let tools = tools["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), Tool::ALL.len());
        let read = chat.use_tool("read", json!({"file": HOME})).await;
        assert_eq!(read["isError"], false, "{read}");
        assert_eq!(office.desk.engine().agents()[0].to_string(), "Gemini");
        chat.leave().await;
    });
}

#[test]
fn it_says_why_zoba_cannot_be_asked() {
    let office = Office::new();
    let places = office.desk.engine().places();
    let relay = Relay::new(places, None, || Err(io::Error::other("it isn't installed")));
    run(async {
        let mut chat = Chat::start(relay);
        chat.initialize(client("claude-code")).await;
        let refused = chat.use_tool("files", json!({})).await;
        assert_eq!(refused["isError"], true);
        assert_eq!(
            refused["content"][0]["text"],
            "Zoba couldn't be started: it isn't installed"
        );
        chat.leave().await;
    });
}

#[test]
fn people_see_agents_by_names_they_know() {
    let named = |name: &str, title: Option<&str>| {
        let mut client = Implementation::new(name, "1.0");
        client.title = title.map(str::to_owned);
        who(Some(client))
    };
    for (name, seen) in [
        ("claude-code", "Claude"),
        ("claude-ai", "Claude"),
        ("Claude", "Claude"),
        ("codex-mcp-client", "Codex"),
        ("cursor-vscode", "Cursor"),
        ("gemini-cli-mcp-client", "Gemini"),
        ("opencode", "OpenCode"),
        ("Visual Studio Code", "Copilot"),
        ("pi", "Pi"),
        // Not every name that starts like that is one of theirs.
        ("pipeline", "Pipeline"),
        ("ampere-mcp-client", "Ampere"),
        ("éclair", "Éclair"),
        ("", "Agent"),
    ] {
        assert_eq!(named(name, None), seen, "{name}");
    }
    assert_eq!(named("x1-agent", Some("Otis")), "Otis");
    assert_eq!(named("x1-agent", Some("  ")), "X1-agent");
    assert_eq!(named(&"long".repeat(40), None).chars().count(), 40);
    assert_eq!(who(None), "Agent");
}

#[test]
fn what_agents_read_first_is_not_cut_off() {
    // Older ones show this many letters.
    assert!(ABOUT.trim().chars().count() <= 2_048);
    for tool in Tool::ALL {
        let letters = tool.about.trim().chars().count();
        assert!(letters <= 4_096, "{} takes {letters} letters", tool.name);
    }
    let names: HashSet<_> = Tool::ALL.iter().map(|tool| tool.name).collect();
    assert_eq!(names.len(), Tool::ALL.len());
    // Every tool it speaks of is there.
    for word in ABOUT.split('`').skip(1).step_by(2) {
        assert!(names.contains(word) || word == "file", "{word}");
    }
    for tool in Tool::ALL {
        let takes: Json = serde_json::from_str(tool.takes).unwrap();
        assert!(takes["properties"].is_object(), "{}", tool.name);
    }
}
