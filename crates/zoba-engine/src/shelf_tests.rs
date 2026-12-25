//
//  Zoba
//  shelf_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for keeping pictures and versions.

use serde_json::json;
use tempfile::tempdir;
use zoba_doc::testing::design_with;

use super::*;

fn picture(content: &[u8]) -> Asset {
    Asset::picture("photo.jpg", "image/jpeg", (3, 2), content.to_vec())
}

#[test]
fn a_picture_is_kept_once() {
    let folder = tempdir().unwrap();
    let shelf = Shelf::in_folder(folder.path());
    let kept = shelf.keep(&picture(b"light"));
    assert_eq!(kept.id, picture(b"light").id);
    let AssetData::Stored(name) = &kept.data else {
        panic!("{kept:?} should be on the shelf");
    };
    assert!(name.ends_with(".jpg"), "{name}");
    assert_eq!(shelf.keep(&picture(b"light")), kept);
    shelf.keep(&picture(b"dark"));
    assert_eq!(shelf.names().len(), 2);
    assert_eq!(shelf.restore(kept.clone()), picture(b"light"));

    // Text stays where it is, because it packs well.
    let script = Asset::text("dots.js", "text/javascript", "// dots");
    assert_eq!(shelf.keep(&script), script);
    assert_eq!(shelf.restore(script.clone()), script);

    shelf.discard(name).unwrap();
    assert_eq!(shelf.names().len(), 1);
    assert_eq!(shelf.restore(kept.clone()), kept);
}

#[test]
fn a_half_written_picture_is_written_again() {
    let folder = tempdir().unwrap();
    let shelf = Shelf::in_folder(folder.path());
    let AssetData::Stored(name) = shelf.keep(&picture(b"light")).data else {
        panic!("it should be on the shelf");
    };
    let path = folder.path().join("Pictures").join(&*name);
    fs::write(&path, b"li").unwrap();
    let kept = shelf.keep(&picture(b"light"));
    assert_eq!(shelf.restore(kept), picture(b"light"));
}

#[test]
fn a_picture_that_cannot_be_kept_is_written_down_whole() {
    let folder = tempdir().unwrap();
    fs::write(folder.path().join("Pictures"), b"in the way").unwrap();
    let shelf = Shelf::in_folder(folder.path());
    assert_eq!(shelf.keep(&picture(b"light")), picture(b"light"));
    assert_eq!(shelf.names(), Vec::<String>::new());
}

#[test]
fn a_name_never_leads_to_another_file() {
    let folder = tempdir().unwrap();
    fs::write(folder.path().join("secret"), b"mine").unwrap();
    let shelf = Shelf::in_folder(folder.path());
    let digest = "a".repeat(64);
    for name in [
        "../secret",
        "/etc/hosts",
        "",
        ".",
        &format!("{digest}.."),
        &format!("{digest}./x"),
        &format!("{digest}."),
        &digest,
    ] {
        let asset = Asset {
            data: AssetData::Stored(name.into()),
            ..picture(b"light")
        };
        assert_eq!(shelf.restore(asset.clone()), asset, "{name}");
    }
}

#[test]
fn versions_come_back_the_same() {
    let folder = tempdir().unwrap();
    let shelf = Shelf::in_folder(folder.path());
    let photo = picture(&[7; 5_000]);
    let doc = design_with(
        std::slice::from_ref(&photo),
        &[
            json!({"type": "rect", "w": 30, "h": 20, "fill": {"paint": "image", "asset": photo.id.as_str()}}),
        ],
    );
    let path = folder.path().join("one.zob.gz");
    let pictures = shelf.write_version(&path, &doc).unwrap();
    assert_eq!(pictures, shelf.names());
    assert_eq!(shelf.read_version(&path).unwrap(), doc);
    assert!(fs::metadata(&path).unwrap().len() < 1_000);
    let text = unpack(File::open(&path).unwrap()).unwrap();
    assert_eq!(pictures_in(&text).collect::<Vec<_>>(), shelf.names());
    // Only the version and the pictures are left behind.
    let files = fs::read_dir(folder.path()).unwrap().count();
    assert_eq!(files, 2);
}

#[test]
fn a_version_that_is_damaged_says_so() {
    let folder = tempdir().unwrap();
    let shelf = Shelf::in_folder(folder.path());
    let path = folder.path().join("one.zob.gz");
    let error = |shelf: &Shelf| shelf.read_version(&path).unwrap_err().to_string();
    let gone = if cfg!(windows) {
        "cannot find the file"
    } else {
        "No such file"
    };
    assert!(error(&shelf).contains(gone));
    fs::write(&path, b"not packed").unwrap();
    assert!(error(&shelf).contains("gzip"), "{}", error(&shelf));
    fs::write(&path, pack(b"{}").unwrap()).unwrap();
    assert!(error(&shelf).contains("Zoba design"), "{}", error(&shelf));
}

#[test]
fn kinds_have_endings() {
    for (mime, expected) in [
        ("image/png", "png"),
        ("image/jpeg", "jpg"),
        ("image/svg+xml", "svg"),
        ("image/webp", "webp"),
        ("image/x-very/../strange", "strange"),
        ("image/x-icon", "bin"),
        ("", "bin"),
    ] {
        assert_eq!(ending(mime), expected, "{mime}");
    }
}

#[test]
fn damaged_letters_do_not_lose_the_rest() {
    assert_eq!(text(b"fine".to_vec()), "fine");
    assert_eq!(text(b"a\xffb".to_vec()), "a\u{fffd}b");
}

#[test]
fn a_file_is_written_whole_or_not_at_all() {
    let folder = tempdir().unwrap();
    let path = folder.path().join("there");
    fs::create_dir(&path).unwrap();
    assert!(write_whole(&path, b"new").is_err());
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
}
