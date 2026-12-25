//
//  Zoba
//  prefix_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::{os::unix::fs::PermissionsExt as _, process::Command};

use tempfile::TempDir;

use super::*;
use crate::Version;

/// The real one goes with every release.
const INSTALL: &str = include_str!("../../../../tools/linux/install.sh");

fn script(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// A release as it is unpacked, with programs that only say a version.
fn make(folder: &Path, version: &str) {
    for name in ["zoba", "zoba-app"] {
        let says = format!("#!/bin/sh\necho 'zoba {version}'\n");
        script(&folder.join("bin").join(name), &says);
    }
    for size in [16, 24, 32, 48, 64, 128, 256, 512] {
        let icons = folder.join(format!("share/icons/hicolor/{size}x{size}"));
        for name in ["apps/zoba.png", "mimetypes/application-x-zoba.png"] {
            script(&icons.join(name), version);
        }
    }
    script(&folder.join("share/mime/packages/zoba.xml"), version);
    let entry = format!("Name=Zoba {version}\nExec=zoba-app %F\nTryExec=zoba-app\n");
    script(&folder.join("share/applications/zoba.desktop"), &entry);
}

/// Zoba 0.2.0 in a home, and a release.
struct Desk {
    folder: TempDir,
    place: Prefix,
}

impl Desk {
    fn new(version: &str, install: &str) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let home = folder.path().join("a home/.local");
        make(&home, "0.2.0");
        let name = format!("Zoba-0.3.0-linux-{}", processor());
        let new = folder.path().join("made").join(&name);
        make(&new, version);
        script(&new.join("install.sh"), install);
        fs::create_dir(folder.path().join("room")).unwrap();
        let packed = Command::new("tar")
            .args(["-czf", "new.tar.gz", "-C", "made", &name])
            .current_dir(folder.path())
            .status();
        assert!(packed.unwrap().success());
        let place = Prefix::of(&home.join("bin/zoba-app")).unwrap();
        Self { folder, place }
    }

    fn with<T>(&self, work: impl FnOnce(&Prefix, &New<'_>) -> T) -> T {
        let new = New {
            version: Version::read("0.3.0").unwrap(),
            file: &self.folder.path().join("new.tar.gz"),
            room: &self.folder.path().join("room"),
        };
        work(&self.place, &new)
    }

    /// What is in the home's `bin`, and which version each says it is.
    fn installed(&self) -> Vec<(String, String)> {
        let bin = fs::read_dir(self.place.0.join("bin")).unwrap();
        let mut all: Vec<_> = bin
            .map(|entry| {
                let entry = entry.unwrap();
                let said = Command::new(entry.path()).output().unwrap().stdout;
                let name = entry.file_name().into_string().unwrap();
                (name, String::from_utf8(said).unwrap().trim().to_owned())
            })
            .collect();
        all.sort();
        all
    }
}

fn both(version: &str) -> Vec<(String, String)> {
    let one = |name: &str| (name.to_owned(), format!("zoba {version}"));
    vec![one("zoba"), one("zoba-app")]
}

#[test]
fn what_is_installed_is_replaced_by_what_is_new() {
    let desk = Desk::new("0.3.0", INSTALL);
    desk.with(|place, new| {
        assert_eq!(place.kind(), format!("linux-{}.tar.gz", processor()));
        place.unpack(new).unwrap();
        assert_eq!(desk.installed(), both("0.2.0"));
        place.put(new).unwrap();
    });
    assert_eq!(desk.installed(), both("0.3.0"));
    let share = desk.place.0.join("share");
    let entry = fs::read_to_string(share.join("applications/zoba.desktop")).unwrap();
    assert!(entry.starts_with("Name=Zoba 0.3.0\n"), "{entry}");
    assert!(entry.contains(&format!("Exec=\"{}\" %F", desk.place.app().display())));
    let icon = share.join("icons/hicolor/64x64/apps/zoba.png");
    assert_eq!(fs::read_to_string(icon).unwrap(), "0.3.0");
}

#[test]
fn when_it_goes_wrong_halfway_the_old_ones_come_back() {
    // The disk is full after the first program.
    let stops = "cp \"$(dirname \"$0\")/bin/zoba\" \"$ZOBA_PREFIX/bin/zoba.new\"\n\
        mv \"$ZOBA_PREFIX/bin/zoba.new\" \"$ZOBA_PREFIX/bin/zoba\"\n\
        echo 'no space left on device' >&2\nexit 1\n";
    let desk = Desk::new("0.3.0", stops);
    let wrong = desk.with(|place, new| {
        place.unpack(new).unwrap();
        place.put(new).unwrap_err()
    });
    assert_eq!(wrong.to_string(), "sh says: no space left on device");
    assert_eq!(desk.installed(), both("0.2.0"));
}

#[test]
fn one_that_says_it_worked_and_didnt_is_undone() {
    let desk = Desk::new("0.3.0", "exit 0\n");
    let wrong = desk.with(|place, new| {
        place.unpack(new).unwrap();
        place.put(new).unwrap_err()
    });
    assert_eq!(wrong.to_string(), "it says that it is \"zoba 0.2.0\"");
    assert_eq!(desk.installed(), both("0.2.0"));
}

#[test]
fn a_release_that_is_another_version_stays_out() {
    let desk = Desk::new("0.2.9", INSTALL);
    let wrong = desk.with(|place, new| place.unpack(new).unwrap_err());
    assert_eq!(wrong.to_string(), "it says that it is \"zoba 0.2.9\"");
}

#[test]
fn what_an_update_that_was_cut_off_kept_is_thrown_away() {
    let desk = Desk::new("0.3.0", INSTALL);
    for (own, kept) in desk.place.programs() {
        keep(&own, &kept).unwrap();
        // Also when one is there from another time.
        keep(&own, &kept).unwrap();
    }
    assert_eq!(desk.installed().len(), 4);
    desk.place.tidy();
    assert_eq!(desk.installed(), both("0.2.0"));
}

#[test]
fn it_says_why_a_program_cant_be_updated() {
    let folder = tempfile::tempdir().unwrap();
    let own = folder.path().join("target/debug/zoba-app");
    assert_eq!(Prefix::of(&own).unwrap_err(), Stuck::OwnBuild);
    let prefix = folder.path().join("Zoba-0.2.0-linux-x64");
    let program = prefix.join("bin/zoba");
    script(&program, "");
    assert_eq!(Prefix::of(&program).unwrap_err(), Stuck::OwnBuild);
    script(&prefix.join("share/applications/zoba.desktop"), "");
    script(&prefix.join("install.sh"), "");
    let wrong = Prefix::of(&program).unwrap_err();
    assert_eq!(wrong, Stuck::NotInstalled(prefix.clone()));
    fs::remove_file(prefix.join("install.sh")).unwrap();
    Prefix::of(&program).unwrap();
    let bin = prefix.join("bin");
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o555)).unwrap();
    assert_eq!(
        Prefix::of(&program).unwrap_err(),
        Stuck::NotAllowed(bin.clone())
    );
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
}
