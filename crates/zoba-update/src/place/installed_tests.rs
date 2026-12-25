//
//  Zoba
//  installed_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use tempfile::TempDir;

use super::*;
use crate::{
    Version, room,
    testing::{Setup, program},
};

/// A library beside the programs. Windows would load one that has the name of a
/// real one, and this is none.
const LIBRARY: &str = "beside.dll";

/// Zoba 0.2.0 as it is installed, and what the next installer brings.
fn desk() -> (TempDir, Installed) {
    let desk = tempfile::tempdir().unwrap();
    let [own, brings] = ["Zoba", "brings"].map(|name| desk.path().join(name));
    for (folder, version) in [(&own, "0.2.0"), (&brings, "0.3.0")] {
        fs::create_dir(folder).unwrap();
        for name in ["zoba.exe", "zoba-app.exe"] {
            program(&folder.join(name), version);
        }
        fs::write(folder.join(LIBRARY), version).unwrap();
        fs::write(folder.join("LICENSE"), version).unwrap();
    }
    for name in [UNINSTALLER, "unins000.dat"] {
        fs::write(own.join(name), "how to take it off").unwrap();
    }
    fs::create_dir(desk.path().join("room")).unwrap();
    assert!(Installed::is(&own.join("zoba.exe")));
    let place = Installed::of(&own.join("zoba.exe")).unwrap();
    (desk, place)
}

/// Runs an installer that brings all of that, and ends with this number.
fn install(desk: &TempDir, place: &Installed, code: i32) -> Result<(), CantUpdate> {
    let setup = Setup {
        from: &desk.path().join("brings"),
        to: &place.0,
        code,
    };
    let file = desk.path().join("setup.exe");
    setup.write(&file);
    let new = New {
        version: Version::read("0.3.0").unwrap(),
        file: &file,
        room: &desk.path().join("room"),
    };
    place.unpack(&new)?;
    place.put(&new)
}

#[test]
fn the_installer_does_its_work_without_a_word() {
    let (desk, place) = desk();
    assert_eq!(place.kind(), format!("windows-{}-setup.exe", processor()));
    install(&desk, &place, 0).unwrap();
    starts(&place.app(), Version::read("0.3.0").unwrap()).unwrap();
    let told = fs::read_to_string(place.0.join("told")).unwrap();
    for word in QUIETLY {
        assert!(told.contains(word), "{told}");
    }
    assert!(told.contains("setup.log"), "{told}");
    fs::remove_file(place.0.join("told")).unwrap();
    let names = room::files(&place.0).unwrap();
    let wanted = [
        "LICENSE",
        LIBRARY,
        "unins000.dat",
        UNINSTALLER,
        "zoba-app.exe",
        "zoba.exe",
    ];
    assert_eq!(names, wanted.map(PathBuf::from));
}

#[test]
fn when_it_fails_the_programs_are_the_old_ones() {
    let (desk, place) = desk();
    let before = Version::read("0.2.0").unwrap();
    // It had copied everything by then.
    let wrong = install(&desk, &place, 5).unwrap_err();
    assert!(wrong.to_string().starts_with("setup.exe "), "{wrong}");
    for name in ["zoba.exe", "zoba-app.exe"] {
        starts(&place.0.join(name), before).unwrap();
    }
    let library = place.0.join(LIBRARY);
    assert_eq!(fs::read_to_string(library).unwrap(), "0.2.0");
}

#[test]
fn one_that_says_it_worked_and_did_nothing_is_undone() {
    let (desk, place) = desk();
    fs::remove_dir_all(desk.path().join("brings")).unwrap();
    fs::create_dir(desk.path().join("brings")).unwrap();
    let wrong = install(&desk, &place, 0).unwrap_err();
    assert_eq!(wrong.to_string(), "it says that it is \"zoba 0.2.0\"");
    starts(&place.app(), Version::read("0.2.0").unwrap()).unwrap();
    let mut aside = Aside::default();
    aside.put(&place.0.join("zoba.exe")).unwrap();
    place.tidy();
    assert!(!place.0.join("zoba.exe.1.old").exists());
}

#[test]
fn what_was_never_installed_has_no_way_off() {
    let folder = tempfile::tempdir().unwrap();
    assert!(!Installed::is(&folder.path().join("zoba.exe")));
    // Somebody else's.
    let nowhere = folder.path().join("nowhere");
    let wrong = Installed::of(&nowhere.join("zoba.exe")).unwrap_err();
    assert_eq!(wrong, Stuck::NotAllowed(nowhere));
}
