//
//  Zoba
//  server.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Speaks MCP with an agent.
//!
//! It says what tools there are by itself, so an agent that doesn't design
//! anything never starts Zoba. Only when a tool is used does the
//! [`Relay`] look for it.

use std::{future::ready, io, sync::Arc};

use rmcp::{
    ErrorData, RoleServer, ServerHandler, ServiceExt as _,
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
        JsonObject, ListToolsResult, MetaObject, PaginatedRequestParams, ServerCapabilities,
        ServerConfig, ToolAnnotations,
    },
    service::RequestContext,
};
use serde_json::json;
use tokio::{
    io::{AsyncRead, AsyncWrite},
    runtime::Builder,
    task::spawn_blocking,
};

use crate::{
    Relay, Tool,
    wire::{Answer, RELEASE, Said},
};

/// What agents read before anything else. Claude Code shows the first 4,096
/// letters of it, and older ones half of that.
const ABOUT: &str = include_str!("about.txt");

/// How many letters a reply may have before Claude Code puts it in a file
/// instead of showing it. Replies are never that long.
const LETTERS: usize = 100_000;

/// The longest line an agent may send. Text and pictures for a design come
/// this way.
const LONGEST: usize = 128 << 20;

/// Speaks with an agent over standard input and output until it goes away.
///
/// # Errors
///
/// Says why it couldn't begin.
pub fn serve_agent(relay: Relay) -> io::Result<()> {
    let runtime = Builder::new_current_thread().enable_all().build()?;
    let done = runtime.block_on(serve(relay, tokio::io::stdin(), tokio::io::stdout()));
    // What Zoba is still doing for an agent that is gone needs no waiting for.
    runtime.shutdown_background();
    done
}

async fn serve(
    relay: Relay,
    from: impl AsyncRead + Send + Unpin + 'static,
    to: impl AsyncWrite + Send + Unpin + 'static,
) -> io::Result<()> {
    let server = Server {
        relay: Arc::new(relay),
    };
    let line = rmcp::transport::async_rw::AsyncRwTransport::new(from, to);
    let agent = server.serve(line.with_max_line_length(LONGEST)).await;
    let agent = agent.map_err(io::Error::other)?;
    agent.waiting().await.map_err(io::Error::other)?;
    Ok(())
}

/// Zoba, as an agent sees it.
#[derive(Clone)]
struct Server {
    relay: Arc<Relay>,
}

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        let can = ServerCapabilities::builder().enable_tools().build();
        let own = Implementation::new("zoba", RELEASE)
            .with_title("Zoba")
            .with_description("Designs that people and agents work on together");
        ServerConfig::new(can)
            .with_server_info(own)
            .with_instructions(ABOUT.trim())
    }

    fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, ErrorData>> + Send + '_ {
        let tools = Tool::ALL.iter().map(shown).collect();
        ready(Ok(ListToolsResult::with_all_items(tools)))
    }

    async fn call_tool(
        &self,
        call: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let name = who(context.client_info());
        let relay = Arc::clone(&self.relay);
        let done = spawn_blocking(move || {
            let args = call.arguments.unwrap_or_default();
            let tool = Tool::ALL.iter().find(|tool| tool.name == call.name);
            let only_reads = tool.is_some_and(|tool| tool.only_reads);
            relay.call(&name, &call.name, &args, only_reads)
        });
        let done = done.await;
        let done = done.map_err(|error| ErrorData::internal_error(error.to_string(), None))?;
        // Agents read what went wrong only when it is in an answer.
        let result = done.map_or_else(
            |error| CallToolResult::error(vec![ContentBlock::text(error.to_string())]),
            result,
        );
        Ok(result.into())
    }
}

fn result(answer: Answer) -> CallToolResult {
    let parts = answer.parts.into_iter().map(|part| match part {
        Said::Text(text) => ContentBlock::text(text),
        Said::Picture { data, mime } => ContentBlock::image(data, mime),
    });
    if answer.is_error {
        CallToolResult::error(parts.collect())
    } else {
        CallToolResult::success(parts.collect())
    }
}

/// A tool the way agents are told about it.
fn shown(tool: &Tool) -> rmcp::model::Tool {
    let takes: JsonObject = serde_json::from_str(tool.takes).unwrap_or_default();
    let hints = ToolAnnotations::with_title(tool.title)
        .read_only(tool.only_reads)
        // Everything can be undone.
        .destructive(false)
        .open_world(false);
    let mut meta = JsonObject::new();
    meta.insert("anthropic/maxResultSizeChars".to_owned(), json!(LETTERS));
    rmcp::model::Tool::new(tool.name, tool.about, Arc::new(takes))
        .with_title(tool.title)
        .with_annotations(hints)
        .with_meta(MetaObject(meta))
}

/// What people know an agent by. Programs have names such as
/// `codex-mcp-client`.
fn who(client: Option<Implementation>) -> String {
    let Some(client) = client else {
        return "Agent".to_owned();
    };
    let known = [
        ("claude", "Claude"),
        ("codex", "Codex"),
        ("cursor", "Cursor"),
        ("gemini", "Gemini"),
        ("antigravity", "Antigravity"),
        ("opencode", "OpenCode"),
        ("visual studio code", "Copilot"),
        ("copilot", "Copilot"),
        ("windsurf", "Windsurf"),
        ("zed", "Zed"),
        ("amp", "Amp"),
        ("pi", "Pi"),
    ];
    let name = client.name.to_lowercase();
    let is = |part: &str| {
        let rest = name.strip_prefix(part);
        rest.is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
    };
    if let Some((_, known)) = known.iter().find(|(part, _)| is(part)) {
        return (*known).to_owned();
    }
    let title = client.title.filter(|title| !title.trim().is_empty());
    let name = title.unwrap_or(client.name);
    let name = name.trim().trim_end_matches("-mcp-client");
    let mut letters = name.chars();
    letters.next().map_or_else(
        || "Agent".to_owned(),
        |first| first.to_uppercase().chain(letters.take(39)).collect(),
    )
}

#[cfg(test)]
#[path = "server_tests.rs"]
mod tests;
