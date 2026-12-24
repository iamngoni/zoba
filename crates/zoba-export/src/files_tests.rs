//
//  Zoba
//  files_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for files that were made.

use proptest::prelude::*;
use serde_json::json;
use tempfile::TempDir;
use zoba_file::testing::config;

use super::*;
use crate::testing::{paths, screen, view};

#[test]
fn files_are_written_with_their_folders() {
    let folder = TempDir::new().unwrap();
    let made = |name: &str| Made {
        path: folder.path().join(name),
        data: name.as_bytes().to_vec(),
        what: name.to_owned(),
    };
    write(&[made("a.txt"), made("deep/down/b.txt")]).unwrap();
    let read = |name: &str| fs::read_to_string(folder.path().join(name)).unwrap();
    assert_eq!(read("a.txt"), "a.txt");
    assert_eq!(read("deep/down/b.txt"), "deep/down/b.txt");
    // A file where a folder should be.
    let error = write(&[made("a.txt/c.txt"), made("d.txt")]).unwrap_err();
    assert_eq!(error.path, folder.path().join("a.txt/c.txt"));
    let said = error.to_string();
    assert!(said.contains("a.txt/c.txt can't be written: "), "{said}");
    assert!(!folder.path().join("d.txt").exists());
}

#[test]
fn a_layer_goes_by_its_name() {
    let view = view(&[
        screen(),
        json!({"id": "card0002", "type": "frame", "component": true, "name": "Row", "children": [
            {"id": "1abe1001", "type": "text", "name": "Label", "text": "Hi"},
        ]}),
        json!({"id": "used0001", "type": "use", "of": "card0002"}),
    ]);
    let titles = ["screen01", "used0001/1abe1001", "n0ne0001"];
    let titles: Vec<String> = paths(&titles)
        .iter()
        .map(|path| title(&view, path))
        .collect();
    assert_eq!(titles, ["Home", "Label", "n0ne0001"]);
}

#[test]
fn pages_have_names_for_an_address() {
    let mut taken = HashSet::new();
    let titles = [
        "Home",
        "home",
        "HOME!",
        "Sign in / Email",
        "13.14 Plan",
        "🔥",
        "../../etc",
        "",
    ];
    let names = titles.map(|title| page_name(title, &mut taken));
    let wanted = [
        "home",
        "home-2",
        "home-3",
        "sign-in-email",
        "13-14-plan",
        "page",
        "etc",
        "page-2",
    ];
    assert_eq!(names, wanted);
    let long = page_name(&"word ".repeat(40), &mut taken);
    assert!(long.len() <= 60 && !long.ends_with('-'), "{long}");
}

#[test]
fn jobs_are_done_in_order_until_one_fails() {
    let jobs: Vec<usize> = (0..50).collect();
    let done = side_by_side(&jobs, |job| Ok::<_, String>(job * 2)).unwrap();
    assert_eq!(done, jobs.iter().map(|job| job * 2).collect::<Vec<_>>());
    let none = side_by_side(&[] as &[usize], |job| Ok::<_, String>(*job)).unwrap();
    assert!(none.is_empty());
    let failed = side_by_side(&jobs, |job| if *job == 3 { Err("three") } else { Ok(()) });
    assert_eq!(failed, Err("three"));
}

#[test]
fn weights_are_for_people() {
    assert_eq!(weight(0), "0 bytes");
    assert_eq!(weight(999), "999 bytes");
    assert_eq!(weight(1_000), "1 KB");
    assert_eq!(weight(151_600), "152 KB");
    assert_eq!(weight(2_340_000), "2.3 MB");
}

proptest! {
    #![proptest_config(config(256))]

    /// Whatever layers are called, each gets a file of its own that stays in
    /// the folder.
    #[test]
    fn every_layer_gets_a_file_of_its_own(
        titles in proptest::collection::vec(prop_oneof!["[ab/. ]{0,4}", ".{0,100}"], 1..12),
    ) {
        let mut taken = HashSet::new();
        let names: Vec<String> = titles.iter().map(|title| file_name(title, &mut taken)).collect();
        let different: HashSet<String> = names.iter().map(|name| name.to_lowercase()).collect();
        prop_assert_eq!(different.len(), names.len());
        for name in &names {
            let path = PathBuf::from("out").join(format!("{name}.png"));
            prop_assert_eq!(path.parent(), Some(FilePath::new("out")));
            prop_assert!(!name.starts_with('.') && !name.is_empty() && name.trim() == name);
            prop_assert!(name.chars().count() <= 84);
        }
    }
}
