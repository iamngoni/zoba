//
//  Zoba
//  programs_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for finding programs.

use std::fs;

use proptest::prelude::*;

use super::*;

#[test]
fn only_what_can_be_started_is_found() {
    let own = tempfile::tempdir().unwrap();
    let [first, second] = ["first", "second"].map(|name| own.path().join(name));
    for folder in [&first, &second] {
        fs::create_dir(folder).unwrap();
    }
    // This is what npm puts there.
    for name in ["codex", "codex.cmd", "codex.ps1"] {
        fs::write(first.join(name), "").unwrap();
    }
    fs::write(second.join("codex.exe"), "").unwrap();
    fs::write(second.join("agy.exe"), "").unwrap();
    let folders = [first.clone(), second.clone()];
    assert_eq!(find("codex", &folders), Some(first.join("codex.cmd")));
    assert_eq!(find("agy", &folders), Some(second.join("agy.exe")));
    assert_eq!(find("agy.EXE", &folders), Some(second.join("agy.EXE")));
    assert_eq!(find("agy.cmd", &folders), None);
    assert_eq!(find("amp", &folders), None);
    // The better one of two in the same folder.
    fs::write(first.join("codex.exe"), "").unwrap();
    assert_eq!(find("codex", &folders), Some(first.join("codex.exe")));
}

#[test]
fn the_path_of_the_user_has_what_every_pc_has() {
    let path = path_of_user();
    let folders: Vec<_> = env::split_paths(&path).collect();
    assert!(find("cmd", &folders).is_some(), "{path:?}");
    assert!(find("powershell", &folders).is_some(), "{path:?}");
    assert!(!path.to_string_lossy().contains("%SystemRoot%"));
}

#[test]
fn names_are_filled_in() {
    let root = env::var("SystemRoot").unwrap();
    let own = filled(OsStr::new(r"%SystemRoot%\one;%no_such_name%")).unwrap();
    assert_eq!(own, OsString::from(format!(r"{root}\one;%no_such_name%")));
    assert_eq!(filled(OsStr::new("")).unwrap(), "");
    assert!(value(HKEY_CURRENT_USER, w!("No such key")).is_none());
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(11),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// Every folder is in there once, and in the order they came.
    #[test]
    fn joining_loses_nothing(all in prop::collection::vec("[a-cA-C; .]{0,4}", 0..12)) {
        let quoted = |own: &String| if own.contains(';') { format!("\"{own}\"") } else { own.clone() };
        let given = all.iter().map(quoted).collect::<Vec<_>>().join(";");
        let path = joined([OsString::from(given)].into_iter());
        let back = env::split_paths(&path).filter(|own| !own.as_os_str().is_empty());
        let back: Vec<_> = back.collect();
        let mut expected: Vec<String> = Vec::new();
        for own in all.iter().filter(|own| !own.is_empty()) {
            if !expected.iter().any(|other| other.eq_ignore_ascii_case(own)) {
                expected.push(own.clone());
            }
        }
        prop_assert_eq!(back, expected.iter().map(PathBuf::from).collect::<Vec<_>>());
    }
}
