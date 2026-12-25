//
//  Zoba
//  place_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use super::*;
use crate::testing::program;

#[test]
fn a_program_says_what_went_wrong() {
    let folder = tempfile::tempdir().unwrap();
    let nowhere = run(folder.path().join("nowhere"), |_| ()).unwrap_err();
    assert!(
        nowhere.starts_with("nowhere can't be started: "),
        "{nowhere}"
    );
    let tar = run("tar", |tar| {
        tar.arg("-xf").arg(folder.path().join("nothing"));
    });
    let tar = tar.unwrap_err();
    assert!(
        tar.starts_with("tar says: ") && tar.contains("nothing"),
        "{tar}"
    );
}

#[cfg(unix)]
#[test]
fn one_that_says_nothing_leaves_its_number() {
    let quiet = run("/bin/sh", |sh| {
        sh.args(["-c", "exit 3"]);
    });
    assert_eq!(quiet.unwrap_err(), "sh went wrong: exit status: 3");
}

#[test]
fn a_command_has_to_be_the_version_it_came_as() {
    let folder = tempfile::tempdir().unwrap();
    let command = folder.path().join("zoba.exe");
    program(&command, "0.3.0");
    let version = |text| Version::read(text).unwrap();
    starts(&command, version("0.3.0")).unwrap();
    let wrong = starts(&command, version("0.3.1")).unwrap_err();
    assert_eq!(wrong.to_string(), "it says that it is \"zoba 0.3.0\"");
    let wrong = starts(&folder.path().join("nowhere"), version("0.3.0"));
    assert!(matches!(wrong, Err(CantUpdate::Unfit(_))));
}

#[test]
fn a_test_cant_be_updated() {
    assert_eq!(here().unwrap_err(), Stuck::OwnBuild);
}

#[test]
fn files_are_named_after_the_processor() {
    let known = cfg!(any(target_arch = "x86_64", target_arch = "aarch64"));
    assert_eq!(matches!(processor(), "x64" | "arm64"), known);
}

#[test]
fn it_knows_a_folder_that_belongs_to_others() {
    let folder = tempfile::tempdir().unwrap();
    may_change(folder.path()).unwrap();
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
    let nowhere = folder.path().join("nowhere");
    assert_eq!(
        may_change(&nowhere),
        Err(Stuck::NotAllowed(nowhere.clone()))
    );
}
