//
//  Zoba
//  tidy_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for keeping a design's folder small.

use serde_json::json;
use tempfile::{TempDir, tempdir};
use zoba_doc::{Delta, Document, testing::design_with};
use zoba_file::Asset;

use super::*;
use crate::{
    Author, Moment, Named, Note, Turn,
    log::{Mark, Marks},
    named::add,
    past::Lost,
    recorder::Recorder,
};

/// Noon, so that a few hours either way stay on the day.
const NOW: i64 = 1_798_026_000_000;

fn photo(number: u8) -> Asset {
    Asset::picture("photo.png", "image/png", (1, 1), vec![number; 64])
}

/// A design with one picture that is another one in every version.
fn at(version: u8) -> Document {
    let photo = photo(version);
    let fill = json!({"paint": "image", "asset": photo.id.as_str()});
    design_with(
        &[photo],
        &[json!({"id": "card0001", "type": "rect", "fill": fill})],
    )
}

fn recorder(folder: &TempDir) -> Recorder {
    Recorder::new(folder.path(), None, Marks::default())
}

/// Makes the change that leads to a version, some days ago.
fn change(recorder: &mut Recorder, version: u8, age: i64) {
    let note = Note {
        revision: version.into(),
        at: NOW - age * A_DAY + i64::from(version),
        by: Author::User,
        what: "Changed the picture".into(),
        turn: Turn::New,
    };
    let (before, after) = (at(version - 1), at(version));
    recorder.change(&before, &note, &Delta::between(&before, &after));
    for base in recorder.bases() {
        base.write().unwrap();
    }
}

/// A folder with a change at each of these ages, in days, and a part for
/// each.
fn changed(ages: &[i64]) -> TempDir {
    let folder = tempdir().unwrap();
    for (version, age) in (1..).zip(ages) {
        change(&mut recorder(&folder), version, *age);
    }
    folder
}

fn past(folder: &TempDir) -> Past {
    Past::of(folder.path()).unwrap()
}

/// The versions that can still be had.
fn left(folder: &TempDir, most: u8) -> Vec<u8> {
    let past = past(folder);
    (0..=most)
        .filter(|version| {
            let doc = past.version((*version).into());
            assert!(matches!(&doc, Ok(doc) if *doc == at(*version)) || doc.is_err());
            doc.is_ok()
        })
        .collect()
}

#[test]
fn recent_changes_are_only_packed() {
    let folder = changed(&[20, 10, 1, 0]);
    let before = left(&folder, 4);
    tidy(folder.path(), NOW).unwrap();
    assert_eq!(left(&folder, 4), before);
    let packed: Vec<bool> = past(&folder)
        .parts
        .iter()
        .map(|part| part.log.as_ref().unwrap().extension().unwrap() == "gz")
        .collect();
    // The last one may still be written to.
    assert_eq!(packed, [true, true, true, false]);
    assert_eq!(past(&folder).shelf.names().len(), 5);
    // Nothing is left to do.
    tidy(folder.path(), NOW).unwrap();
    assert_eq!(left(&folder, 4), before);
}

#[test]
fn old_days_keep_one_version_and_very_old_ones_none() {
    let folder = changed(&[400, 100, 100, 40, 2]);
    tidy(folder.path(), NOW).unwrap();
    // Version 0 is from 400 days ago, and 2 from the same day as 1.
    assert_eq!(left(&folder, 5), [1, 3, 4, 5]);
    let mut kept: Vec<String> = past(&folder).shelf.names();
    kept.sort();
    let mut expected: Vec<String> = [1, 3, 4, 5]
        .map(|version| format!("{}.png", crate::shelf::digest(&[version; 64])))
        .to_vec();
    expected.sort();
    assert_eq!(kept, expected);
}

#[test]
fn a_name_keeps_a_version_for_good() {
    let folder = changed(&[400, 390, 2]);
    let named = Named {
        revision: 1,
        at: NOW - 400 * A_DAY,
        name: "Launch".into(),
        by: Author::User,
    };
    add(folder.path(), &at(1), named).unwrap();
    tidy(folder.path(), NOW).unwrap();
    assert_eq!(left(&folder, 3), [1, 2, 3]);
}

#[test]
fn what_others_need_stays() {
    // The second part has nothing to start from but the first.
    let folder = changed(&[100, 90, 80]);
    let parts = past(&folder).parts;
    fs::remove_file(parts[1].base.as_ref().unwrap()).unwrap();
    tidy(folder.path(), NOW).unwrap();
    assert_eq!(left(&folder, 3), [0, 1, 2, 3]);
    // And without knowing what one needs, no picture goes.
    let folder = changed(&[100, 100, 80, 70]);
    let broken = past(&folder).parts[2].base.clone().unwrap();
    fs::write(broken, "damaged").unwrap();
    let count = past(&folder).shelf.names().len();
    assert!(tidy(folder.path(), NOW).is_err());
    assert_eq!(past(&folder).shelf.names().len(), count);
}

#[test]
fn what_the_file_was_given_last_stays() {
    // It couldn't be saved for months, for instance because it was locked.
    for (saved, expected) in [(2, vec![0, 1, 2, 3, 4]), (3, vec![0, 1, 3, 4])] {
        let folder = tempdir().unwrap();
        let mut recorder = recorder(&folder);
        for (version, age) in [(1, 100), (2, 90), (3, 90), (4, 70)] {
            change(&mut recorder, version, age);
        }
        assert_eq!(past(&folder).parts.len(), 3);
        let now = Moment {
            revision: 4,
            doc: at(4),
        };
        let mark = Mark {
            revision: saved,
            hash: "hash".into(),
        };
        recorder.saved(&now, mark, NOW);
        tidy(folder.path(), NOW).unwrap();
        assert_eq!(left(&folder, 4), expected);
    }
}

#[test]
fn leftovers_are_swept_up() {
    let folder = changed(&[0]);
    let files = || {
        let pictures = fs::read_dir(folder.path().join("Pictures")).unwrap();
        fs::read_dir(folder.path()).unwrap().chain(pictures).count()
    };
    let before = files();
    for left in [
        "00000000-1.zob.gz.0a1b2c3d.part",
        "00000001-9999999999999.jsonl",
        "Pictures/face.png.0a1b2c3d.part",
    ] {
        fs::write(folder.path().join(left), "").unwrap();
    }
    assert_eq!(files(), before + 3);
    tidy(folder.path(), NOW).unwrap();
    assert_eq!(files(), before);
    assert_eq!(past(&folder).version(9), Err(Lost::Gone(9)));
    assert!(tidy(&folder.path().join("none"), NOW).is_err());
}
