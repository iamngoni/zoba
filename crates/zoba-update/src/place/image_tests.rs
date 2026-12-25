//
//  Zoba
//  image_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use tempfile::TempDir;

use super::*;
use crate::Version;

/// A file that only says a version, like an image that is asked for it.
fn make(path: &Path, version: &str, mode: u32) {
    fs::write(path, format!("#!/bin/sh\necho 'zoba {version}'\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// Zoba 0.2.0 among somebody's apps, and a release.
fn desk(version: &str) -> (TempDir, Image) {
    let folder = tempfile::tempdir().unwrap();
    let apps = folder.path().join("My apps");
    fs::create_dir(&apps).unwrap();
    make(&apps.join("Zoba.AppImage"), "0.2.0", 0o700);
    make(&folder.path().join("new"), version, 0o600);
    let image = Image::of(&apps.join("Zoba.AppImage")).unwrap();
    (folder, image)
}

fn with<T>(folder: &TempDir, work: impl FnOnce(&New<'_>) -> T) -> T {
    work(&New {
        version: Version::read("0.3.0").unwrap(),
        file: &folder.path().join("new"),
        room: folder.path(),
    })
}

#[test]
fn a_new_image_gets_the_name_and_the_rights_of_the_old_one() {
    let (folder, image) = desk("0.3.0");
    assert_eq!(image.kind(), format!("linux-{}.AppImage", processor()));
    with(&folder, |new| {
        image.unpack(new).unwrap();
        image.put(new).unwrap();
    });
    let own = image.app();
    assert!(own.ends_with("My apps/Zoba.AppImage"));
    assert!(fs::read_to_string(&own).unwrap().contains("0.3.0"));
    assert_eq!(
        fs::metadata(&own).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(fs::read_dir(own.parent().unwrap()).unwrap().count(), 1);
}

#[test]
fn a_link_to_it_stays_a_link() {
    let (folder, image) = desk("0.3.0");
    let link = folder.path().join("zoba");
    std::os::unix::fs::symlink(&image.0, &link).unwrap();
    let by_link = Image::of(&link).unwrap();
    assert_eq!(by_link.0, image.0);
    with(&folder, |new| by_link.put(new)).unwrap();
    assert!(link.is_symlink());
    assert!(fs::read_to_string(&link).unwrap().contains("0.3.0"));
}

#[test]
fn one_that_doesnt_start_or_cant_come_leaves_the_old_one() {
    let (folder, image) = desk("0.2.0");
    let wrong = with(&folder, |new| image.unpack(new)).unwrap_err();
    assert_eq!(wrong.to_string(), "it says that it is \"zoba 0.2.0\"");
    fs::write(
        folder.path().join("new"),
        "#!/bin/sh\necho 'no FUSE here' >&2\nexit 127\n",
    )
    .unwrap();
    let wrong = with(&folder, |new| image.unpack(new)).unwrap_err();
    assert_eq!(wrong.to_string(), "new says: no FUSE here");
    fs::remove_file(folder.path().join("new")).unwrap();
    with(&folder, |new| image.put(new)).unwrap_err();
    assert!(fs::read_to_string(image.app()).unwrap().contains("0.2.0"));
    let apps = image.app().parent().unwrap().to_owned();
    assert_eq!(fs::read_dir(&apps).unwrap().count(), 1);
    fs::set_permissions(&apps, fs::Permissions::from_mode(0o555)).unwrap();
    let wrong = Image::of(&image.0).unwrap_err();
    fs::set_permissions(&apps, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(wrong, Stuck::NotAllowed(apps));
}
