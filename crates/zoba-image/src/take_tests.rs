//
//  Zoba
//  take_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use super::*;

/// A bitmap of one colour, which is simple enough to write by hand.
fn bitmap(w: u32, h: u32) -> Vec<u8> {
    let row = (w * 3).div_ceil(4) * 4;
    let size = 54 + row * h;
    let mut bytes = b"BM".to_vec();
    let words = [size, 0, 54, 40, w, h];
    bytes.extend(words.iter().flat_map(|word| word.to_le_bytes()));
    bytes.extend([1, 0, 24, 0]);
    bytes.extend([0; 24]);
    bytes.resize(usize::try_from(size).unwrap(), 0x80);
    bytes
}

/// The same as another kind of picture.
fn as_a(kind: &str, w: u32, h: u32) -> Vec<u8> {
    let kept = tempfile::tempdir().unwrap();
    let (from, to) = (kept.path().join("in.bmp"), kept.path().join("out"));
    fs::write(&from, bitmap(w, h)).unwrap();
    let done = Command::new(SIPS)
        .args(["-s", "format", kind])
        .arg(&from)
        .arg("--out")
        .arg(&to)
        .output()
        .unwrap();
    assert!(done.status.success());
    fs::read(to).unwrap()
}

fn sides(bytes: &[u8]) -> (usize, usize) {
    let size = imagesize::blob_size(bytes).unwrap();
    (size.width, size.height)
}

#[test]
fn what_can_be_drawn_stays_as_it_is() {
    let svg = b"<?xml version=\"1.0\"?><svg xmlns=\"\"/>".to_vec();
    assert_eq!(take_in(svg.clone()).unwrap(), svg);
    for kind in ["png", "jpeg"] {
        let own = as_a(kind, 40, 20);
        assert_eq!(take_in(own.clone()).unwrap(), own, "{kind}");
    }
    let own = bitmap(10, 10);
    assert_eq!(take_in(own.clone()).unwrap(), own);
}

#[test]
fn other_kinds_become_png() {
    for kind in ["tiff", "heic"] {
        let own = take_in(as_a(kind, 64, 32)).unwrap();
        assert_eq!(imagesize::image_type(&own).unwrap(), ImageType::Png);
        assert_eq!(sides(&own), (64, 32), "{kind}");
    }
}

#[test]
fn what_is_far_too_large_gets_smaller() {
    let own = take_in(as_a("jpeg", 5_000, 100)).unwrap();
    assert_eq!(imagesize::image_type(&own).unwrap(), ImageType::Jpeg);
    assert_eq!(sides(&own).0, MOST);
}

#[test]
fn what_is_no_picture_is_refused() {
    for bytes in [&b"nothing like it"[..], b"", b"\x89PNG\r\n\x1a\nbroken"] {
        let refused = take_in(bytes.to_vec());
        assert!(matches!(refused, Err(CantTake::Unknown)), "{refused:?}");
    }
}
