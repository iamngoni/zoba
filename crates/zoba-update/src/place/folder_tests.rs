//
//  Zoba
//  folder_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use tempfile::TempDir;

use super::*;
use crate::{Version, place::run, testing::program};

/// Puts what is in a zip into a folder, with programs that only say a version.
fn make(folder: &Path, version: &str) {
    fs::create_dir_all(folder).unwrap();
    for name in ["zoba.exe", "zoba-app.exe"] {
        program(&folder.join(name), version);
    }
    fs::write(folder.join("LICENSE"), version).unwrap();
}

/// Zoba 0.2.0 in a folder, and a release.
fn desk(version: &str) -> (TempDir, Folder) {
    let desk = tempfile::tempdir().unwrap();
    let own = desk.path().join("My tools");
    make(&own, "0.2.0");
    fs::write(own.join("notes.txt"), "mine").unwrap();
    let new = desk.path().join(NAME);
    make(&new, version);
    fs::create_dir(new.join("more")).unwrap();
    fs::write(new.join("more/new.dll"), version).unwrap();
    run(tar(), |tar| {
        tar.current_dir(desk.path()).args(["-acf", "new.zip", NAME]);
    })
    .unwrap();
    fs::remove_dir_all(new).unwrap();
    fs::create_dir(desk.path().join("room")).unwrap();
    (desk, Folder::of(&own.join("zoba.exe")).unwrap())
}

fn with<T>(desk: &TempDir, work: impl FnOnce(&New<'_>) -> T) -> T {
    work(&New {
        version: Version::read("0.3.0").unwrap(),
        file: &desk.path().join("new.zip"),
        room: &desk.path().join("room"),
    })
}

fn names(folder: &Path) -> Vec<String> {
    let files = room::files(folder).unwrap();
    files.iter().map(|way| way.display().to_string()).collect()
}

#[test]
fn every_file_is_replaced_and_nothing_of_the_users_is_touched() {
    let (desk, folder) = desk("0.3.0");
    assert_eq!(folder.kind(), format!("windows-{}.zip", processor()));
    with(&desk, |new| {
        folder.unpack(new).unwrap();
        folder.put(new).unwrap();
    });
    let new = Path::new("more").join("new.dll").display().to_string();
    let wanted = ["LICENSE", &new, "notes.txt", "zoba-app.exe", "zoba.exe"];
    assert_eq!(names(&folder.0), wanted);
    assert_eq!(
        fs::read_to_string(folder.0.join("LICENSE")).unwrap(),
        "0.3.0"
    );
    starts(&folder.app(), Version::read("0.3.0").unwrap()).unwrap();
}

#[test]
fn when_a_file_cant_come_all_are_as_they_were() {
    let (desk, folder) = desk("0.3.0");
    let before = room::whole(&folder.0).unwrap();
    with(&desk, |new| {
        folder.unpack(new).unwrap();
        // The program that is to say whether it worked is another one.
        program(&new.room.join(NAME).join("zoba.exe"), "0.2.9");
        let wrong = folder.put(new).unwrap_err();
        assert_eq!(wrong.to_string(), "it says that it is \"zoba 0.2.9\"");
    });
    assert_eq!(
        room::whole(&folder.0).unwrap(),
        before,
        "{:?}",
        names(&folder.0)
    );
}

#[test]
fn another_version_than_the_file_says_stays_out() {
    let (desk, folder) = desk("0.2.9");
    let wrong = with(&desk, |new| folder.unpack(new)).unwrap_err();
    assert_eq!(wrong.to_string(), "it says that it is \"zoba 0.2.9\"");
}

#[test]
fn only_what_came_out_of_the_zip_is_updated() {
    let folder = tempfile::tempdir().unwrap();
    let own = folder.path().join("target/debug");
    make(&own, "0.2.0");
    Folder::of(&own.join("zoba-app.exe")).unwrap();
    fs::remove_file(own.join("LICENSE")).unwrap();
    let wrong = Folder::of(&own.join("zoba-app.exe")).unwrap_err();
    assert_eq!(wrong, Stuck::OwnBuild);
}

#[test]
fn what_was_in_use_goes_the_next_time() {
    let (_desk, folder) = desk("0.3.0");
    let mut aside = Aside::default();
    aside.put(&folder.0.join("zoba.exe")).unwrap();
    program(&folder.0.join("zoba.exe"), "0.3.0");
    folder.tidy();
    let wanted = ["LICENSE", "notes.txt", "zoba-app.exe", "zoba.exe"];
    assert_eq!(names(&folder.0), wanted);
}
