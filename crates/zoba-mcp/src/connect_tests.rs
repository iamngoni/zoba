//
//  Zoba
//  connect_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for telling agents about Zoba, with programs that only look like
//! agents.

use std::time::Duration;

use tempfile::tempdir;

use super::*;

/// Puts a program in a folder.
#[cfg(unix)]
fn program(folder: &Path, name: &str, script: &str) {
    use std::os::unix::fs::PermissionsExt as _;
    let path = folder.join(name);
    fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(windows)]
fn program(folder: &Path, name: &str, script: &str) {
    zoba_windows::testing::program(folder, name, &format!("#!/bin/sh\n{script}\n"));
}

/// How a script names a file.
fn in_script(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

fn test(name: &'static str) -> Known {
    let add: &'static [&'static str] = vec![name, "mcp", "add", "zoba", "--"].leak();
    Known {
        name,
        title: "Test",
        add,
        settings: &[".test/settings.json", ".test/config.toml"],
    }
}

#[test]
fn an_agent_is_told_what_to_start() {
    let kept = tempdir().unwrap();
    let folder = kept.path();
    let own = Path::new("/bin/zoba");
    let path = std::env::join_paths([folder, Path::new("/bin"), Path::new("/usr/bin")]).unwrap();
    let log = folder.join("log");
    program(
        folder,
        "good",
        &format!("echo \"$@\" > {}", in_script(&log)),
    );
    assert_eq!(test("good").add(own, &path).unwrap(), None);
    let told = fs::read_to_string(&log).unwrap();
    assert_eq!(told, "mcp add zoba -- /bin/zoba mcp\n");
    // One that has it already is fine.
    let has = "echo 'MCP server zoba already exists in user config' >&2; exit 1";
    program(folder, "again", has);
    assert_eq!(test("again").add(own, &path).unwrap(), None);
    program(folder, "bad", "echo 'not today' >&2; exit 1");
    let why = test("bad").add(own, &path).unwrap();
    assert_eq!(why.as_deref(), Some("not today"));
    assert!(test("gone").add(own, &path).is_err());
    let folders = [folder.to_owned()];
    assert!(test("good").is_in(&folders) && !test("gone").is_in(&folders));
}

#[test]
fn it_is_known_who_has_it_already() {
    let home = tempdir().unwrap();
    let own = test("any");
    assert!(!own.has_zoba(home.path()));
    fs::create_dir(home.path().join(".test")).unwrap();
    let settings = home.path().join(".test/settings.json");
    // A project with that name isn't the server.
    fs::write(&settings, r#"{"projects": {"/Users/rudo/zoba": {}}}"#).unwrap();
    assert!(!own.has_zoba(home.path()));
    fs::write(&settings, r#"{"mcpServers": {"zoba": {}}}"#).unwrap();
    assert!(own.has_zoba(home.path()));
    fs::remove_file(&settings).unwrap();
    let config = home.path().join(".test/config.toml");
    fs::write(config, "[mcp_servers.zoba]\ncommand = \"/bin/zoba\"\n").unwrap();
    assert!(own.has_zoba(home.path()));
}

#[test]
fn others_can_be_connected_by_hand() {
    let text = by_hand(Path::new("/bin/zoba"));
    let settings: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(settings["mcpServers"]["zoba"]["command"], "/bin/zoba");
    for kind in &Known::ALL {
        assert_eq!(kind.name, kind.name.to_lowercase());
        assert!(kind.add.contains(&"zoba"), "{}", kind.name);
        assert_eq!(Known::named(&kind.name.to_uppercase()), Some(kind));
    }
    assert_eq!(Known::named("nobody"), None);
}

#[cfg(unix)]
#[test]
fn a_shell_says_where_programs_are() {
    let kept = tempdir().unwrap();
    let folder = kept.path();
    let ask = |name: &str, script: &str| {
        program(folder, name, script);
        path_of_shell(folder.join(name).as_os_str(), Duration::from_millis(1_500))
    };
    // Whatever else it says.
    let greets = "echo Good morning; PATH=/opt/agents:/bin; eval \"$2\"; echo Bye";
    let found = ask("greets", greets);
    assert_eq!(found, Some(std::ffi::OsString::from("/opt/agents:/bin")));
    assert_eq!(ask("dumb", "echo /bin"), None);
    assert_eq!(ask("slow", "exec sleep 20"), None);
    assert_eq!(
        path_of_shell(OsStr::new("/no/such/shell"), Duration::ZERO),
        None
    );
}

#[cfg(windows)]
#[test]
fn windows_says_where_programs_are() {
    let path = path_of_shell(&usual_shell(), Duration::ZERO).unwrap();
    let folders: Vec<_> = std::env::split_paths(&path).collect();
    assert!(find("where", &folders).is_some(), "{folders:?}");
}
