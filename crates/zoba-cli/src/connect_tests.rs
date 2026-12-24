//
//  Zoba
//  connect_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for telling agents about Zoba, with programs that only look like
//! agents.

use std::{fs, os::unix::fs::PermissionsExt as _};

use tempfile::tempdir;

use super::*;

/// Puts a program in a folder.
fn program(folder: &Path, name: &str, script: &str) -> PathBuf {
    let path = folder.join(name);
    fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

/// An agent whose command is this program.
fn agent(path: PathBuf) -> Kind {
    let path: &'static str = path.into_os_string().into_string().unwrap().leak();
    let add: &'static [&'static str] = vec![path, "mcp", "add", "zoba", "--"].leak();
    Kind {
        name: "test",
        title: "Test",
        add,
    }
}

#[test]
fn an_agent_is_told_what_to_start() {
    let kept = tempdir().unwrap();
    let log = kept.path().join("log");
    let good = program(
        kept.path(),
        "good",
        &format!("echo \"$@\" > {}", log.display()),
    );
    assert_eq!(add(&agent(good), Path::new("/bin/zoba")).unwrap(), None);
    let told = fs::read_to_string(&log).unwrap();
    assert_eq!(told, "mcp add zoba -- /bin/zoba mcp\n");
    // One that has it already is fine.
    let again = program(
        kept.path(),
        "again",
        "echo 'MCP server zoba already exists in user config' >&2; exit 1",
    );
    assert_eq!(add(&agent(again), Path::new("/bin/zoba")).unwrap(), None);
    let bad = program(kept.path(), "bad", "echo 'not today' >&2; exit 1");
    let why = add(&agent(bad), Path::new("/bin/zoba")).unwrap();
    assert_eq!(why.as_deref(), Some("not today"));
    assert!(add(&agent(kept.path().join("gone")), Path::new("/bin/zoba")).is_err());
}

#[test]
fn a_link_is_told_rather_than_what_it_leads_to() {
    let kept = tempdir().unwrap();
    let own = env::current_exe().unwrap();
    let folders = [kept.path().join("a"), kept.path().join("b")];
    for folder in &folders {
        fs::create_dir(folder).unwrap();
    }
    assert_eq!(own_path(&folders).unwrap(), own);
    // Another program with that name isn't this one.
    program(&folders[0], "zoba", "exit 1");
    assert_eq!(own_path(&folders).unwrap(), own);
    fs::remove_file(folders[0].join("zoba")).unwrap();
    std::os::unix::fs::symlink(&own, folders[1].join("zoba")).unwrap();
    assert_eq!(own_path(&folders).unwrap(), folders[1].join("zoba"));
    assert_eq!(find("zoba", &folders), Some(folders[1].join("zoba")));
    assert_eq!(find("nothing", &folders), None);
}

#[test]
fn others_can_be_connected_by_hand() {
    let text = by_hand(Path::new("/bin/zoba"));
    let settings = &text[text.find('{').unwrap()..];
    let settings: serde_json::Value = serde_json::from_str(settings).unwrap();
    assert_eq!(settings["mcpServers"]["zoba"]["command"], "/bin/zoba");
    for kind in &KINDS {
        assert_eq!(kind.name, kind.name.to_lowercase());
        assert!(kind.add.contains(&"zoba"), "{}", kind.name);
    }
}
