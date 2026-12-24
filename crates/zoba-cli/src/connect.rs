//
//  Zoba
//  connect.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Lets agents use Zoba.
//!
//! Agents have commands of their own to add a server. Those are used where
//! there are any, so nobody's settings are changed behind an agent's back.

use std::{
    env, io,
    path::{Path, PathBuf},
    process::{Command, ExitCode, Stdio},
};

/// An agent that can be told about Zoba.
#[derive(Debug, PartialEq, Eq)]
struct Kind {
    /// What it is called here.
    name: &'static str,
    /// What people call it.
    title: &'static str,
    /// The command that adds a server, up to the server's own.
    add: &'static [&'static str],
}

const KINDS: [Kind; 5] = [
    Kind {
        name: "claude",
        title: "Claude Code",
        add: &["claude", "mcp", "add", "--scope", "user", "zoba", "--"],
    },
    Kind {
        name: "codex",
        title: "Codex",
        add: &["codex", "mcp", "add", "zoba", "--"],
    },
    Kind {
        name: "antigravity",
        title: "Antigravity",
        add: &["agy", "mcp", "add", "zoba", "--"],
    },
    Kind {
        name: "amp",
        title: "Amp",
        add: &["amp", "mcp", "add", "zoba", "--"],
    },
    Kind {
        name: "gemini",
        title: "Gemini CLI",
        add: &["gemini", "mcp", "add", "--scope", "user", "zoba"],
    },
];

/// Tells agents about Zoba, or all that are installed when none is named.
pub(crate) fn connect(names: &[String]) -> io::Result<ExitCode> {
    let path = env::var_os("PATH").unwrap_or_default();
    let folders: Vec<_> = env::split_paths(&path).collect();
    let has = |kind: &Kind| find(kind.add[0], &folders).is_some();
    let (mut kinds, mut unknown) = (Vec::new(), Vec::new());
    for name in names {
        match KINDS.iter().find(|kind| kind.name == name.to_lowercase()) {
            Some(kind) => kinds.push(kind),
            None => unknown.push(name.as_str()),
        }
    }
    if names.is_empty() {
        kinds = KINDS.iter().filter(|kind| has(kind)).collect();
    }
    let own = own_path(&folders)?;
    let mut code = ExitCode::SUCCESS;
    for kind in kinds {
        let (is_done, line) = match add(kind, &own) {
            Ok(None) => (true, format!("{}: connected", kind.title)),
            Ok(Some(why)) => (false, format!("{}: {why}", kind.title)),
            Err(error) => (false, format!("{}: {error}", kind.title)),
        };
        if !is_done {
            code = ExitCode::FAILURE;
        }
        println!("{line}");
    }
    if !unknown.is_empty() {
        code = ExitCode::FAILURE;
        println!(
            "There is no way yet to connect {} by itself.",
            unknown.join(" or ")
        );
    }
    println!("\n{}", by_hand(&own));
    Ok(code)
}

/// How to connect an agent that isn't known here.
fn by_hand(own: &Path) -> String {
    let settings = serde_json::json!({
        "mcpServers": {"zoba": {"command": own.display().to_string(), "args": ["mcp"]}},
    });
    format!(
        "Any other agent that speaks MCP can use Zoba. Most take this in their settings:\n{settings:#}"
    )
}

/// Has an agent add Zoba. Says why it didn't, when it didn't.
fn add(kind: &Kind, own: &Path) -> io::Result<Option<String>> {
    let done = Command::new(kind.add[0])
        .args(&kind.add[1..])
        .arg(own)
        .arg("mcp")
        .stdin(Stdio::null())
        .output()?;
    if done.status.success() {
        return Ok(None);
    }
    let why = [done.stderr, done.stdout].concat();
    let why = String::from_utf8_lossy(&why);
    let why = why.trim();
    // Then it is what was wanted.
    if why.contains("already exists") {
        return Ok(None);
    }
    Ok(Some(why.to_owned()))
}

/// The path to this program that stays right when Zoba is updated: a link to
/// it that is found by its name, if there is one.
fn own_path(folders: &[PathBuf]) -> io::Result<PathBuf> {
    let own = env::current_exe()?;
    let is_same = |path: &PathBuf| {
        path.canonicalize()
            .is_ok_and(|there| own.canonicalize().is_ok_and(|own| own == there))
    };
    Ok(find("zoba", folders).filter(is_same).unwrap_or(own))
}

fn find(program: &str, folders: &[PathBuf]) -> Option<PathBuf> {
    let paths = folders.iter().map(|folder| folder.join(program));
    paths.into_iter().find(|path| path.is_file())
}

#[cfg(test)]
#[path = "connect_tests.rs"]
mod tests;
