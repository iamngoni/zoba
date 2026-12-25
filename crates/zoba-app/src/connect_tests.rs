//
//  Zoba
//  connect_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;

use super::*;
use crate::{look::Wanted, shots::Shot};

/// A Mac with these agents, each with what it does when it is told.
fn ways(folder: &FilePath, agents: &[(&str, &str)]) -> Ways {
    let bin = folder.join("bin");
    fs::create_dir_all(&bin).unwrap();
    for (name, script) in agents {
        let script = format!("#!/bin/sh\n{script}\n");
        #[cfg(windows)]
        zoba_windows::testing::program(&bin, name, &script);
        #[cfg(unix)]
        {
            let path = bin.join(name);
            fs::write(&path, script).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    let path = std::env::join_paths([bin, "/bin".into(), "/usr/bin".into()]).unwrap();
    Ways {
        command: "/Applications/Zoba.app/Contents/Resources/bin/zoba".into(),
        path,
        home: folder.to_owned(),
    }
}

fn look(shot: &mut Shot, ways: Ways) {
    shot.with(|shell, _, cx| {
        shell.update(cx, |shell, cx| shell.look_for_agents(ways, cx));
    });
    shot.settle();
}

#[test]
fn agents_are_connected_with_a_click() {
    let mut shot = Shot::new(Wanted::Dark, (1200.0, 700.0));
    let folder = shot.room.folder.clone();
    assert!(!shot.has("connect/other"), "nobody has looked yet");
    fs::write(
        folder.join(".claude.json"),
        r#"{"mcpServers": {"zoba": {}}}"#,
    )
    .unwrap();
    let told = folder.join("told").display().to_string().replace('\\', "/");
    let told = format!("echo \"$@\" > '{told}'");
    let agents = [
        ("claude", ""),
        ("codex", &told),
        ("amp", "echo no >&2; exit 1"),
    ];
    look(&mut shot, ways(&folder, &agents));
    assert!(shot.has("known/claude") && !shot.has("connect/claude"));
    assert!(!shot.has("known/gemini"), "it isn't installed");
    shot.take("home-agents");
    shot.click("connect/codex");
    shot.settle();
    assert!(!shot.has("connect/codex"));
    assert!(
        shot.label("message")
            .starts_with("Codex can draw here now.")
    );
    let told = fs::read_to_string(folder.join("told")).unwrap();
    assert!(told.ends_with("bin/zoba mcp\n"), "{told}");
    // Why one can't be told is said beside it.
    shot.click("connect/amp");
    shot.settle();
    assert_eq!(shot.label("connect/amp"), "Try again: Amp");
}

#[test]
fn any_other_agent_takes_the_settings() {
    let mut shot = Shot::blind();
    let folder = shot.room.folder.clone();
    look(&mut shot, ways(&folder, &[]));
    shot.click("connect/other");
    let copied = shot.with(|_, _, cx| cx.read_from_clipboard().unwrap().text().unwrap());
    assert!(copied.contains("mcpServers") && copied.contains("bin/zoba"));
    assert!(shot.has("message"));
}

#[test]
fn the_settings_have_them_too() {
    let mut shot = Shot::blind();
    let folder = shot.room.folder.clone();
    shot.open("home.zob", &[]);
    look(&mut shot, ways(&folder, &[("claude", "")]));
    assert!(!shot.has("connect/claude"));
    shot.press("cmd-,");
    shot.click("connect/claude");
    shot.settle();
    assert!(shot.has("known/claude") && !shot.has("connect/claude"));
}
