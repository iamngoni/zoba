//
//  Zoba
//  connect_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use super::*;

#[cfg(unix)]
#[test]
fn a_link_is_told_rather_than_what_it_leads_to() {
    use std::fs;
    let kept = tempfile::tempdir().unwrap();
    let own = env::current_exe().unwrap();
    let folders = [kept.path().join("a"), kept.path().join("b")];
    for folder in &folders {
        fs::create_dir(folder).unwrap();
    }
    assert_eq!(own_path(&folders).unwrap(), own);
    // Another program with that name isn't this one.
    fs::write(folders[0].join("zoba"), "#!/bin/sh\nexit 1\n").unwrap();
    assert_eq!(own_path(&folders).unwrap(), own);
    fs::remove_file(folders[0].join("zoba")).unwrap();
    std::os::unix::fs::symlink(&own, folders[1].join("zoba")).unwrap();
    assert_eq!(own_path(&folders).unwrap(), folders[1].join("zoba"));
    assert_eq!(find("zoba", &folders), Some(folders[1].join("zoba")));
    assert_eq!(find("nothing", &folders), None);
}

#[cfg(windows)]
#[test]
fn a_program_that_is_not_this_one_is_not_told() {
    // The installer always puts it in the same place, so it is told by that.
    let kept = tempfile::tempdir().unwrap();
    let own = env::current_exe().unwrap();
    let folders = [kept.path().to_owned()];
    assert_eq!(own_path(&folders).unwrap(), own);
    std::fs::write(kept.path().join("zoba.exe"), "").unwrap();
    assert_eq!(own_path(&folders).unwrap(), own);
}

#[test]
fn others_are_told_how() {
    let text = others(Path::new("/bin/zoba"));
    assert!(text.contains("\"mcpServers\""), "{text}");
}
