//
//  Zoba
//  begin_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::fs;

use tempfile::tempdir;

use super::*;

fn given(args: &[&str]) -> Given {
    Given::read(args.iter().map(|own| OsString::from(*own)))
}

#[test]
fn it_is_known_what_it_was_started_with() {
    assert_eq!(given(&[]), Given::default());
    let own = given(&["--behind", "/a/home.zob", "-psn_0_12345", "b.pen"]);
    assert!(own.is_behind);
    assert_eq!(own.files, [PathBuf::from("/a/home.zob"), "b.pen".into()]);
}

#[cfg(target_os = "macos")]
#[test]
fn the_command_is_in_the_app_or_beside_it() {
    let folder = tempdir().unwrap();
    let root = fs::canonicalize(folder.path()).unwrap();
    let write = |path: &str| {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "").unwrap();
        path
    };
    let app = write("Zoba.app/Contents/MacOS/Zoba");
    // On a Mac this is the app itself, by another name.
    assert_eq!(command_beside(&app), None);
    let own = write("Zoba.app/Contents/Resources/bin/zoba");
    assert_eq!(command_beside(&app), Some(own));
    let built = write("target/debug/zoba-app");
    assert_eq!(command_beside(&built), None);
    let beside = write("target/debug/zoba");
    assert_eq!(command_beside(&built), Some(beside));
}

#[test]
fn a_shell_that_says_nothing_leaves_the_usual_places() {
    let path = usual_path(FilePath::new("/Users/rudo"));
    let folders: Vec<PathBuf> = env::split_paths(&path).collect();
    let (first, usual) = if cfg!(target_os = "macos") {
        ("/Users/rudo/.local/bin", "/opt/homebrew/bin")
    } else if cfg!(windows) {
        (
            r"\Users\rudo\AppData\Roaming\npm",
            r"\Users\rudo\.local\bin",
        )
    } else {
        ("/Users/rudo/.local/bin", "/usr/local/bin")
    };
    assert_eq!(folders[0], PathBuf::from(first));
    assert!(folders.contains(&usual.into()));
}

#[cfg(not(target_os = "macos"))]
#[test]
fn the_command_is_beside_the_app() {
    let folder = tempdir().unwrap();
    let root = real(folder.path()).unwrap();
    let [app, command] = ["zoba-app", "zoba"].map(|name| {
        let ending = env::consts::EXE_SUFFIX;
        root.join(format!("{name}{ending}"))
    });
    fs::write(&app, "").unwrap();
    assert_eq!(command_beside(&app), None);
    fs::write(&command, "").unwrap();
    assert_eq!(command_beside(&app), Some(command));
}

#[test]
fn a_zoba_without_a_window_makes_room() {
    let home = tempdir().unwrap();
    // The path to a socket can't be long.
    let places = Places::in_home(home.path());
    let first = Engine::start(places.clone(), Clock::default()).unwrap();
    let studio = Studio::with(zoba_draw::Stock::default()).unwrap();
    let old = Desk::new(first, studio.clone());
    let door = Door::open(&old, &places).unwrap();
    let going = thread::spawn(move || {
        door.wait(None);
        drop(door);
        drop(old.engine().shut_down());
    });
    let (new, door) = desk(&places, studio).unwrap();
    going.join().unwrap();
    assert!(door.path().exists());
    drop(door);
    assert!(new.engine().shut_down().is_empty());
}
