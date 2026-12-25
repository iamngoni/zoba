//
//  Zoba
//  agents.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Uses the `zoba` command the way agents and people do: every agent is a
//! program of its own, and so is the Zoba they work with.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::needless_pass_by_value,
    reason = "a test that breaks should fail, and what it says should be easy to read"
)]

use std::{
    fs,
    io::{BufRead as _, BufReader, Write as _},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value as Json, json};
use tempfile::TempDir;
use zoba_engine::Places;
#[cfg(windows)]
use zoba_mcp::Asked;
use zoba_mcp::Door;

/// A Mac with a home folder and a project. Zoba is stopped when it is gone.
struct Mac {
    kept: TempDir,
}

impl Mac {
    fn new() -> Self {
        let kept = tempfile::tempdir().unwrap();
        fs::create_dir(kept.path().join("project")).unwrap();
        Self { kept }
    }

    fn home(&self) -> PathBuf {
        self.kept.path().join("home")
    }

    fn project(&self) -> PathBuf {
        zoba_engine::real(self.kept.path()).unwrap().join("project")
    }

    fn places(&self) -> Places {
        Places::in_home(&self.home())
    }

    /// The `zoba` command, typed in the project's folder.
    fn zoba(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_zoba"));
        command
            .args(args)
            .current_dir(self.project())
            .env("ZOBA_HOME", self.home())
            .env_remove("CLAUDE_PROJECT_DIR");
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.zoba(args).stdin(Stdio::null()).output().unwrap()
    }

    /// What a command prints when all is well.
    fn told(&self, args: &[&str]) -> String {
        let done = self.run(args);
        let why = String::from_utf8_lossy(&done.stderr).into_owned();
        assert!(done.status.success(), "{args:?}: {why}");
        String::from_utf8(done.stdout).unwrap()
    }

    /// The Zoba that works for the agents here, by its number.
    fn server(&self) -> Option<String> {
        #[cfg(windows)]
        return zoba_windows::testing::users_of(&self.places().data.join("running"))
            .first()
            .map(ToString::to_string);
        #[cfg(unix)]
        self.lsof()
    }

    #[cfg(unix)]
    fn lsof(&self) -> Option<String> {
        let lsof = if cfg!(target_os = "macos") {
            "/usr/sbin/lsof"
        } else {
            "lsof"
        };
        let socket = Command::new(lsof)
            .arg("-t")
            .arg(self.places().data.join("running"))
            .output()
            .unwrap();
        let number = String::from_utf8(socket.stdout).unwrap();
        number.lines().next().map(str::to_owned)
    }
}

impl Drop for Mac {
    fn drop(&mut self) {
        let _ = Door::ask_to_stop(&self.places());
        let since = Instant::now();
        while self.server().is_some() && since.elapsed() < Duration::from_secs(10) {
            thread::sleep(Duration::from_millis(20));
        }
    }
}

/// An agent, which has started `zoba mcp`.
struct Agent {
    child: Child,
    to: Option<ChildStdin>,
    from: BufReader<ChildStdout>,
    asked: u64,
}

impl Agent {
    fn start(mac: &Mac, name: &str) -> Self {
        let mut child = mac
            .zoba(&["mcp"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut agent = Self {
            to: child.stdin.take(),
            from: BufReader::new(child.stdout.take().unwrap()),
            child,
            asked: 0,
        };
        let client = json!({"name": name, "version": "1.0"});
        let welcome = agent.ask(
            "initialize",
            json!({"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": client}),
        );
        assert_eq!(welcome["serverInfo"]["name"], "zoba");
        agent.say(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        agent
    }

    fn say(&mut self, line: Json) {
        writeln!(self.to.as_mut().unwrap(), "{line}").unwrap();
    }

    fn ask(&mut self, method: &str, params: Json) -> Json {
        self.asked += 1;
        self.say(json!({"jsonrpc": "2.0", "id": self.asked, "method": method, "params": params}));
        let mut line = String::new();
        self.from.read_line(&mut line).unwrap();
        let answer: Json = serde_json::from_str(&line).expect("an answer");
        assert_eq!(answer["id"], json!(self.asked));
        answer["result"].clone()
    }

    /// What a tool says when all is well.
    fn told(&mut self, tool: &str, args: Json) -> String {
        let answer = self.ask("tools/call", json!({"name": tool, "arguments": args}));
        let parts = answer["content"].as_array().unwrap();
        let texts = parts.iter().filter_map(|part| part["text"].as_str());
        let text = texts.collect::<Vec<_>>().join("\n");
        assert_eq!(answer["isError"], false, "{text}");
        text
    }

    /// Goes away the way agents do.
    fn leave(mut self) {
        self.to = None;
        assert!(self.child.wait().unwrap().success());
    }
}

/// Ends a program by force.
#[cfg(unix)]
fn kill(program: &str) {
    let killed = Command::new("/bin/kill").args(["-9", program]).status();
    assert!(killed.unwrap().success());
}

#[cfg(windows)]
use zoba_windows::testing::kill;

/// Asks the Zoba without a window to end. Windows has no signal for one that
/// has no command line, so it is asked the way the app does it.
#[cfg(windows)]
fn end(mac: &Mac, _: &str) {
    let asked = Door::ask_to_stop(&mac.places()).unwrap();
    assert_eq!(asked, Some(Asked::Stops));
}

#[cfg(unix)]
fn end(_: &Mac, server: &str) {
    let asked = Command::new("/bin/kill").args(["-TERM", server]).status();
    assert!(asked.unwrap().success());
}

fn is_there(path: &Path) -> bool {
    path.exists()
}

#[test]
fn agents_share_a_zoba_and_go_on_when_it_is_killed() {
    let mac = Mac::new();
    let mut claude = Agent::start(&mac, "claude-code");
    let tools = claude.ask("tools/list", json!({}));
    assert!(tools["tools"].as_array().unwrap().len() > 5);
    assert!(!is_there(&mac.places().data), "nothing was asked for yet");

    claude.told("files", json!({"action": "new", "file": "home.zob"}));
    let first = mac.server().expect("a Zoba without a window");
    let code = "insert({type: 'frame', name: 'Home', w: 200, h: 100, fill: '#FFFFFF'})";
    claude.told("edit", json!({"file": "home.zob", "code": code}));
    let mut codex = Agent::start(&mac, "codex-mcp-client");
    let seen = codex.told("read", json!({"file": "home.zob"}));
    assert!(seen.contains("frame \"Home\""), "{seen}");
    assert_eq!(mac.server(), Some(first.clone()), "both use the same one");
    let code = "insert('Home', {type: 'text', name: 'Hello', text: 'Hello'})";
    codex.told("edit", json!({"file": "home.zob", "code": code}));

    // It is killed before it could save.
    kill(&first);
    let seen = claude.told("read", json!({"file": "home.zob", "layers": ["Home"]}));
    assert!(seen.contains("\"Hello\""), "{seen}");
    let second = mac.server().expect("another Zoba");
    assert_ne!(second, first);
    let who = codex.told("history", json!({"file": "home.zob"}));
    assert!(who.contains("Codex: "), "{who}");
    assert!(who.contains("Claude: "), "{who}");
    claude.leave();
    codex.leave();
}

/// Puts a program in a folder.
fn program(folder: &Path, name: &str, script: &str) {
    let script = format!("#!/bin/sh\n{script}\n");
    #[cfg(windows)]
    zoba_windows::testing::program(folder, name, &script);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let path = folder.join(name);
        fs::write(&path, script).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

#[test]
fn agents_are_connected_by_name_or_all_at_once() {
    let mac = Mac::new();
    let folder = mac.kept.path().join("bin");
    fs::create_dir(&folder).unwrap();
    let log = mac.kept.path().join("log");
    program(
        &folder,
        "claude",
        &format!(
            "echo \"$@\" > {}",
            log.display().to_string().replace('\\', "/")
        ),
    );
    program(&folder, "codex", "echo 'not today' >&2; exit 1");
    let connect = |agents: &[&str]| {
        let args = [&["connect"], agents].concat();
        let done = mac.zoba(&args).env("PATH", &folder).output().unwrap();
        let said = String::from_utf8(done.stdout).unwrap();
        let first: Vec<_> = said
            .lines()
            .take_while(|line| !line.is_empty())
            .map(str::to_owned)
            .collect();
        (done.status.success(), first)
    };
    // Those that are installed.
    let (is_done, said) = connect(&[]);
    assert!(!is_done);
    assert_eq!(said, ["Claude Code: connected", "Codex: not today"]);
    let told = fs::read_to_string(&log).unwrap();
    assert!(
        told.starts_with("mcp add --scope user zoba -- ")
            && told.replace(".exe", "").ends_with("zoba mcp\n"),
        "{told}"
    );
    assert_eq!(
        connect(&["Claude"]),
        (true, vec!["Claude Code: connected".to_owned()])
    );
    let (is_done, said) = connect(&["claude", "cursor", "amp"]);
    assert!(!is_done);
    assert_eq!(said[0], "Claude Code: connected");
    assert!(said[1].starts_with("Amp: "), "it isn't installed: {said:?}");
    assert_eq!(said[2], "There is no way yet to connect cursor by itself.");
}

#[test]
fn people_can_do_it_all_from_the_command_line() {
    let mac = Mac::new();
    let at = |name: &str| mac.project().join(name);
    mac.told(&["new", "designs/home", "--name", "Bills"]);
    fs::write(
        at("make.js"),
        "insert({type: 'frame', name: 'Home', w: 60, h: 40, fill: '#1E4B3C'})",
    )
    .unwrap();
    let made = mac.told(&["edit", "designs/home.zob", "make.js"]);
    assert!(made.starts_with("Made 1 layer."), "{made}");
    // A script can be typed in too.
    let typed: [&[&str]; 2] = [
        &["edit", "designs/home.zob"],
        &["edit", "designs/home.zob", "-"],
    ];
    for (line, height) in typed.into_iter().zip([44, 48]) {
        let mut edit = mac.zoba(line);
        let edit = edit.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut editing = edit.spawn().unwrap();
        let mut keys = editing.stdin.take().unwrap();
        write!(keys, "update('Home', {{h: {height}}})").unwrap();
        drop(keys);
        let said = String::from_utf8(editing.wait_with_output().unwrap().stdout).unwrap();
        assert!(said.starts_with("Changed 1."), "{line:?}: {said}");
    }
    let read = mac.told(&["read", "designs/home.zob"]);
    assert!(read.starts_with("\"Bills\" in "), "{read}");
    mac.told(&["screenshot", "designs/home.zob", "Home", "-o", "home.png"]);
    assert!(fs::read(at("home.png")).unwrap().starts_with(b"\x89PNG"));
    mac.told(&[
        "export",
        "designs/home.zob",
        "Home",
        "-t",
        "out/",
        "--format",
        "webp",
        "--scale",
        "1,2",
    ]);
    assert!(is_there(&at("out/Home.webp")) && is_there(&at("out/Home@2x.webp")));
    let checked = mac.told(&["check", "designs/home.zob"]);
    assert!(checked.starts_with("Nothing looks wrong"), "{checked}");
    let tools = mac.told(&["tool"]);
    assert!(tools.contains("screenshot: Take a picture"), "{tools}");

    // What goes wrong is said where scripts look for it.
    let refused = mac.run(&["read", "gone.zob"]);
    assert!(!refused.status.success());
    let why = String::from_utf8(refused.stderr).unwrap();
    assert!(why.starts_with("zoba: there is no design at"), "{why}");
    let refused = mac.run(&["merge", "a", "b", "c"]);
    assert!(!refused.status.success());
    let refused = mac.run(&["edit", "designs/home.zob", "gone.js"]);
    let why = String::from_utf8(refused.stderr).unwrap();
    assert!(why.contains("gone.js: "), "{why}");

    // One more isn't needed, and says so.
    let running = mac.told(&["serve"]);
    assert_eq!(running, "Zoba is running already\n");
    // It ends well when it is asked to.
    let server = mac.server().unwrap();
    end(&mac, &server);
    let since = Instant::now();
    while mac.server().is_some() {
        assert!(since.elapsed() < Duration::from_secs(20), "it goes on");
        thread::sleep(Duration::from_millis(20));
    }
    let log = fs::read_to_string(mac.places().data.join("serve.log")).unwrap();
    assert!(log.ends_with("Stopped\n"), "{log}");
}

#[test]
fn a_home_that_nothing_can_be_kept_in_is_said_so() {
    let mac = Mac::new();
    // A file is in the way of the folder.
    fs::write(mac.home(), "taken").unwrap();
    for args in [&["serve"][..], &["read", "home.zob"]] {
        let refused = mac.run(args);
        assert!(!refused.status.success(), "{args:?}");
        let why = String::from_utf8(refused.stderr).unwrap();
        assert!(why.starts_with("zoba: "), "{why}");
        let says = if cfg!(windows) {
            "Cannot create a file when that file already exists"
        } else {
            "Not a directory"
        };
        assert!(why.contains(says), "{why}");
    }
}
