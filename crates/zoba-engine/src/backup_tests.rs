//
//  Zoba
//  backup_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for copies in iCloud Drive.

use std::path::PathBuf;

use serde_json::json;
use tempfile::{TempDir, tempdir};
use zoba_doc::testing::design_with;
use zoba_file::Asset;

use super::*;

/// Noon, so that a few hours either way stay on the day.
const NOW: i64 = 1_798_026_000_000;
const A_DAY: i64 = 86_400_000;

/// A design with one picture, which is another one in every version.
fn at(revision: u64) -> Moment {
    let number = u8::try_from(revision % 250).unwrap();
    let photo = Asset::picture("photo.png", "image/png", (1, 1), vec![number; 64]);
    let fill = json!({"paint": "image", "asset": photo.id.as_str()});
    let doc = design_with(
        &[photo],
        &[json!({"id": "card0001", "type": "rect", "fill": fill})],
    );
    Moment { revision, doc }
}

struct Mac {
    _folder: TempDir,
    root: PathBuf,
    room: PathBuf,
}

fn mac() -> Mac {
    let folder = tempdir().unwrap();
    let cloud = folder.path().join("iCloud");
    fs::create_dir(&cloud).unwrap();
    Mac {
        root: cloud.join("Zoba Backups"),
        room: folder.path().join("room"),
        _folder: folder,
    }
}

/// The names in a folder, in order.
fn names(folder: &Path) -> Vec<String> {
    let mut all: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    all.sort();
    all
}

#[test]
fn a_copy_can_be_opened_again() {
    let mac = mac();
    let mut backups = Backups::of(&mac.room);
    assert_eq!(backups, Backups::default());
    assert!(
        backups
            .add(&mac.root, &mac.room, "Dueo", &at(3), NOW)
            .unwrap()
    );
    assert_eq!(backups.revision, Some(3));
    let folder = mac.root.join("Dueo");
    let files = names(&folder);
    assert_eq!(files.len(), 2);
    assert_eq!(files[1], "Pictures");
    assert!(files[0].starts_with("2026-12-23 "), "{}", files[0]);
    let shelf = Shelf::in_folder(&folder);
    assert_eq!(
        shelf.read_version(&folder.join(&files[0])).unwrap(),
        at(3).doc
    );
    assert_eq!(Backups::of(&mac.room), backups);
}

#[test]
fn nothing_is_copied_without_icloud() {
    let mac = mac();
    let mut backups = Backups::of(&mac.room);
    fs::remove_dir(mac.root.parent().unwrap()).unwrap();
    assert!(
        !backups
            .add(&mac.root, &mac.room, "Dueo", &at(3), NOW)
            .unwrap()
    );
    assert_eq!(backups, Backups::default());
    assert!(!mac.room.exists());
}

#[test]
fn designs_with_one_name_have_two_folders() {
    let mac = mac();
    let other = mac.room.with_file_name("other");
    for (room, x) in [(&mac.room, 1), (&other, 2), (&mac.room, 3)] {
        let added = Backups::of(room).add(&mac.root, room, "Dueo", &at(x), NOW + x.cast_signed());
        assert!(added.unwrap());
    }
    assert_eq!(names(&mac.root), ["Dueo", "Dueo 2"]);
    // Two within one second have two names as well.
    assert_eq!(names(&mac.root.join("Dueo")).len(), 3);
    assert_eq!(names(&mac.root.join("Dueo 2")).len(), 2);
}

#[test]
fn enough_copies_stay_and_their_pictures_with_them() {
    let mac = mac();
    let mut backups = Backups::of(&mac.room);
    let mut revision = 0;
    let mut add = |backups: &mut Backups, at_time: i64| {
        revision += 1;
        let added = backups.add(&mac.root, &mac.room, "Dueo", &at(revision), at_time);
        assert!(added.unwrap());
    };
    // Two copies a day for 100 days, and then 40 on the last.
    for days in (1..=100).rev() {
        add(&mut backups, NOW - days * A_DAY);
        add(&mut backups, NOW - days * A_DAY + 3_600_000);
    }
    for minutes in 0..40 {
        add(&mut backups, NOW + minutes * 60_000);
    }
    let folder = mac.root.join("Dueo");
    let mut copies = names(&folder);
    assert_eq!(copies.pop().as_deref(), Some("Pictures"));
    // The last 30, and one for each of the 90 days before this one.
    assert_eq!(copies.len(), 30 + 90);
    let days: HashSet<&str> = copies.iter().map(|name| &name[..10]).collect();
    assert_eq!(days.len(), 91);
    assert_eq!(names(&folder.join("Pictures")).len(), copies.len());
    let shelf = Shelf::in_folder(&folder);
    for copy in &copies {
        let doc = shelf.read_version(&folder.join(copy)).unwrap();
        for asset in doc.assets() {
            assert!(matches!(asset.data, zoba_file::AssetData::Bytes(_)));
        }
    }
    // Of a day long ago the last one stays. Where clocks are changed in between,
    // that isn't the same hour on every day.
    let late = (1..=100).map(|days| {
        let time = moment(NOW - days * A_DAY + 3_600_000);
        let time = time.to_zoned_datetime(TimeZone::system());
        time.strftime("%Y-%m-%d %H.%M.%S.zob.gz").to_string()
    });
    let late: HashSet<String> = late.collect();
    assert!(copies[..60].iter().all(|name| late.contains(name)));
}

#[test]
fn a_copy_that_was_removed_by_hand_is_no_trouble() {
    let mac = mac();
    let mut backups = Backups::of(&mac.room);
    for minute in 0..=30 {
        if minute == 30 {
            fs::remove_dir_all(mac.root.join("Dueo")).unwrap();
        }
        let now = NOW + minute * 60_000;
        assert!(
            backups
                .add(&mac.root, &mac.room, "Dueo", &at(1), now)
                .unwrap()
        );
    }
    assert_eq!(names(&mac.root.join("Dueo")).len(), 2);
}
