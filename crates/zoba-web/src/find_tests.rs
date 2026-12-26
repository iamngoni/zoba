//
//  Zoba
//  find_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for finding a browser.

use std::fs;

use super::*;

/// Puts something where a browser would be.
fn put(folder: &Path, program: &str, what: &str) -> PathBuf {
    let path = folder.join(program);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, what).unwrap();
    path
}

fn found(folders: &[PathBuf]) -> Option<(&'static str, PathBuf)> {
    browser(folders).map(|own| (own.name, own.program))
}

#[test]
fn the_usual_one_comes_first_wherever_it_is() {
    let here = tempfile::tempdir().unwrap();
    let [all, own] = ["all", "own"].map(|name| here.path().join(name));
    let folders = [all.clone(), own.clone()];
    assert_eq!(browser(&folders), None);
    let edge = put(&all, KNOWN[2].1, "");
    assert_eq!(found(&folders), Some(("Edge", edge)));
    let chrome = put(&own, KNOWN[0].1, "");
    assert_eq!(found(&folders), Some(("Chrome", chrome)));
    // These see every file there is.
    assert_eq!(browser(&folders).unwrap().kept, None);
}

#[cfg(unix)]
#[test]
fn a_snap_only_comes_where_nothing_else_is() {
    let here = tempfile::tempdir().unwrap();
    let [snaps, own] = ["snap/bin", "own"].map(|name| here.path().join(name));
    let folders = [snaps.clone(), own.clone()];
    // What starts a snap that isn't there is no browser.
    let says = "#!/bin/sh\nexec /snap/bin/chromium \"$@\"\n";
    let stand_in = put(&own, KNOWN[1].1, says);
    assert_eq!(browser(&folders), None);
    let program = snaps.join(KNOWN[1].1);
    let name = program.file_name().unwrap();
    let home = env::home_dir().unwrap();
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    // What starts them is called one or the other, and the first is another
    // name of the second on some systems.
    for starts in ["bin/snap", "lib/snapd/snapd"] {
        let starts = put(here.path(), starts, "");
        drop(fs::remove_file(&program));
        std::os::unix::fs::symlink(starts, &program).unwrap();
        assert_eq!(found(&folders), Some(("Chromium", program.clone())));
        let kept = browser(&folders).unwrap().kept.unwrap();
        assert_eq!(kept.folder, home.join("snap").join(name).join("common"));
        assert!(kept.why.starts_with("Chromium is a snap"), "{}", kept.why);
    }
    // Another script is as good as any program.
    fs::write(&stand_in, "#!/bin/sh\nexec /usr/lib/chromium \"$@\"\n").unwrap();
    assert_eq!(found(&folders), Some(("Chromium", stand_in)));
}

#[test]
fn flatpaks_have_a_folder_of_their_own() {
    let here = tempfile::tempdir().unwrap();
    let name = "com.google.Chrome";
    let program = put(here.path(), &format!("flatpak/exports/bin/{name}"), "");
    let kept = kept("Chrome", &program).unwrap();
    let home = env::home_dir().unwrap();
    assert_eq!(kept.folder, home.join(".var/app").join(name).join("cache"));
    assert!(kept.why.starts_with("Chrome is a Flatpak"), "{}", kept.why);
}
