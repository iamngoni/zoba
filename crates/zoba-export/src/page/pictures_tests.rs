//
//  Zoba
//  pictures_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the pictures beside a page.

use super::*;

#[test]
fn every_picture_is_there_once() {
    let mut pictures = Pictures::default();
    assert_eq!(pictures.get("sky"), None);
    let mut add = |key: &str, name: &str, ending: &str, data: &[u8]| {
        pictures.add(key.to_owned(), name, ending, data.to_vec())
    };
    assert_eq!(add("sky", "Sky", "png", b"1"), "assets/Sky.png");
    // On some disks these two would be the same file.
    assert_eq!(add("other", "sky", "png", b"2"), "assets/sky-2.png");
    assert_eq!(add("third", "sky", "jpg", b"3"), "assets/sky.jpg");
    // The same picture under another name is still the same.
    assert_eq!(add("again", "Blue", "png", b"1"), "assets/Sky.png");
    assert_eq!(pictures.get("again").as_deref(), Some("assets/Sky.png"));
    assert_eq!(pictures.get("other").as_deref(), Some("assets/sky-2.png"));
    let files: Vec<&str> = pictures.all.iter().map(|own| &*own.file).collect();
    assert_eq!(files, ["Sky.png", "sky-2.png", "sky.jpg"]);
}

#[test]
fn a_picture_is_called_like_its_layer() {
    assert_eq!(name_for("Hero photo"), "hero-photo");
    assert_eq!(name_for("rect"), "picture");
}
