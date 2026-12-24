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
    ffi::{OsStr, OsString},
    fs,
    io::{self, Read as _},
    os::unix::ffi::OsStringExt as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

/// An agent that can be told about Zoba.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Known {
    /// The word for it.
    pub name: &'static str,
    /// What people call it.
    pub title: &'static str,
    /// The command that adds a server, up to the server's own.
    add: &'static [&'static str],
    /// The files in the user's home folder that say which servers it has.
    settings: &'static [&'static str],
}

impl Known {
    /// All of them.
    pub const ALL: [Self; 5] = [
        Self {
            name: "claude",
            title: "Claude Code",
            add: &["claude", "mcp", "add", "--scope", "user", "zoba", "--"],
            settings: &[".claude.json"],
        },
        Self {
            name: "codex",
            title: "Codex",
            add: &["codex", "mcp", "add", "zoba", "--"],
            settings: &[".codex/config.toml"],
        },
        Self {
            name: "antigravity",
            title: "Antigravity",
            add: &["agy", "mcp", "add", "zoba", "--"],
            settings: &[
                ".gemini/antigravity/mcp_config.json",
                ".antigravity/settings.json",
            ],
        },
        Self {
            name: "amp",
            title: "Amp",
            add: &["amp", "mcp", "add", "zoba", "--"],
            settings: &[".config/amp/settings.json"],
        },
        Self {
            name: "gemini",
            title: "Gemini CLI",
            add: &["gemini", "mcp", "add", "--scope", "user", "zoba"],
            settings: &[".gemini/settings.json"],
        },
    ];

    /// The one with this name.
    #[must_use]
    pub fn named(name: &str) -> Option<&'static Self> {
        const ALL: &[Known] = &Known::ALL;
        let name = name.to_lowercase();
        ALL.iter().find(|own| own.name == name)
    }

    /// Whether it is installed in one of these folders.
    #[must_use]
    pub fn is_in(&self, folders: &[PathBuf]) -> bool {
        find(self.add[0], folders).is_some()
    }

    /// Whether its settings name Zoba already.
    #[must_use]
    pub fn has_zoba(&self, home: &Path) -> bool {
        self.settings.iter().any(|path| {
            let text = fs::read_to_string(home.join(path)).unwrap_or_default();
            text.contains("\"zoba\"") || text.contains("mcp_servers.zoba")
        })
    }

    /// Has it add Zoba, whose command is `own`. `path` is where it and what it
    /// needs are found, the way a shell knows it. Says why it didn't, when it
    /// didn't.
    ///
    /// # Errors
    ///
    /// Says why it can't be started.
    pub fn add(&self, own: &Path, path: &OsStr) -> io::Result<Option<String>> {
        let folders: Vec<_> = std::env::split_paths(path).collect();
        let program = find(self.add[0], &folders).unwrap_or_else(|| self.add[0].into());
        let done = Command::new(program)
            .args(&self.add[1..])
            .arg(own)
            .arg("mcp")
            .env("PATH", path)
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
}

/// How to connect an agent that isn't known here.
#[must_use]
pub fn by_hand(own: &Path) -> String {
    let settings = serde_json::json!({
        "mcpServers": {"zoba": {"command": own.display().to_string(), "args": ["mcp"]}},
    });
    format!("{settings:#}")
}

/// Where a shell of the user's finds programs. An app that is opened with a
/// click only knows the folders that every Mac has. A shell that takes longer
/// than `most` isn't waited for.
#[must_use]
pub fn path_of_shell(shell: &OsStr, most: Duration) -> Option<OsString> {
    // Shells greet people, so what is wanted needs a mark on both sides.
    const MARK: &[u8] = b"<zoba>";
    let mut child = Command::new(shell)
        .args(["-lic", "printf '<zoba>%s<zoba>' \"$PATH\""])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut said = child.stdout.take()?;
    let (tell, told) = mpsc::channel();
    let reading = thread::Builder::new().spawn(move || {
        let mut words = Vec::new();
        // What was said until then may be enough.
        drop(said.read_to_end(&mut words));
        drop(tell.send(words));
    });
    let words = reading.ok().and_then(|_| told.recv_timeout(most).ok());
    // It may still be there when something it started keeps it.
    drop(child.kill());
    drop(child.wait());
    let words = words?;
    let find = |from: &[u8]| from.windows(MARK.len()).position(|own| own == MARK);
    let rest = &words[find(&words)? + MARK.len()..];
    let path = &rest[..find(rest)?];
    (!path.is_empty()).then(|| OsString::from_vec(path.to_vec()))
}

/// Finds a program by its name.
#[must_use]
pub fn find(program: &str, folders: &[PathBuf]) -> Option<PathBuf> {
    let paths = folders.iter().map(|folder| folder.join(program));
    paths.into_iter().find(|path| path.is_file())
}

#[cfg(test)]
#[path = "connect_tests.rs"]
mod tests;
