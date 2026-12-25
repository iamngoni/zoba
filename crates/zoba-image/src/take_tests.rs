//
//  Zoba
//  take_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use skia_safe::{Color, Rect};

use super::*;
use crate::testing::{drawn, paint};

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
#[cfg(target_os = "macos")]
fn as_a(kind: &str, w: u32, h: u32) -> Vec<u8> {
    let kept = tempfile::tempdir().unwrap();
    let (from, to) = (kept.path().join("in.bmp"), kept.path().join("out"));
    std::fs::write(&from, bitmap(w, h)).unwrap();
    let done = std::process::Command::new(system::SIPS)
        .args(["-s", "format", kind])
        .arg(&from)
        .arg("--out")
        .arg(&to)
        .output()
        .unwrap();
    assert!(done.status.success());
    std::fs::read(to).unwrap()
}

/// The same as another kind of picture.
#[cfg(not(target_os = "macos"))]
fn as_a(kind: &str, w: u32, h: u32) -> Vec<u8> {
    let format = match kind {
        "jpeg" => Format::Jpeg(90),
        "png" => Format::Png,
        "tiff" => {
            let own = Pixels::read(&bitmap(w, h)).unwrap();
            let own = image::RgbaImage::from_raw(w, h, own.data).unwrap();
            let mut file = std::io::Cursor::new(Vec::new());
            own.write_to(&mut file, image::ImageFormat::Tiff).unwrap();
            return file.into_inner();
        }
        // Grey pictures of 64 by 32.
        "heic" => return include_bytes!("../tests/grey.heic").to_vec(),
        "avif" => return include_bytes!("../tests/grey.avif").to_vec(),
        _ => unreachable!("Skia can't write {kind}"),
    };
    Pixels::read(&bitmap(w, h)).unwrap().file(format).unwrap()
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
    let kinds: &[&str] = if cfg!(target_os = "macos") {
        &["tiff", "heic"]
    } else {
        &["tiff", "heic", "avif"]
    };
    for kind in kinds {
        let own = take_in(as_a(kind, 64, 32)).unwrap();
        assert_eq!(imagesize::image_type(&own).unwrap(), ImageType::Png);
        assert_eq!(sides(&own), (64, 32), "{kind}");
        let own = Pixels::read(&own).unwrap();
        assert!(own.at(30, 15)[0].abs_diff(0x80) < 6, "{kind}");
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

/// A picture with so much in it that it takes a lot of room.
fn busy(w: usize, h: usize, solid: u8) -> Vec<u8> {
    let mut dice = fastrand::Rng::with_seed(7);
    let mut picture = Pixels::clear(w, h);
    for pixel in picture.data.as_chunks_mut::<4>().0 {
        *pixel = [dice.u8(..), dice.u8(..), dice.u8(..), solid];
    }
    picture.file(Format::Png).unwrap()
}

#[test]
fn a_picture_has_no_more_in_it_than_its_place_needs() {
    let own = busy(600, 400, 255);
    assert!(own.len() > HEAVY);
    let light = lighten(own.clone(), 600);
    assert!(light.len() < own.len() / 2);
    assert_eq!(sides(&light), (600, 400));
    assert_eq!(sides(&lighten(own.clone(), 300)), (300, 200));
    // A little too large is good enough.
    assert_eq!(sides(&lighten(own, 510)), (600, 400));
    let glass = lighten(busy(600, 400, 128), 600);
    assert_eq!(imagesize::image_type(&glass).unwrap(), ImageType::Webp);
    assert!(Pixels::read(&glass).unwrap().is_see_through());
}

#[test]
fn what_is_light_already_stays_as_it_is() {
    let picture = drawn((400, 300), Color::WHITE, |canvas| {
        canvas.draw_rect(Rect::from_wh(200.0, 100.0), &paint(Color::RED));
    });
    let own = picture.file(Format::Png).unwrap();
    assert_eq!(lighten(own.clone(), 400), own);
    let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_vec();
    assert_eq!(lighten(svg.clone(), 10), svg);
    // It starts like a JPEG, and that is all there is to it.
    let broken = [&[0xFF, 0xD8, 0xFF, 0xE0][..], &vec![0; 600_000]].concat();
    assert_eq!(lighten(broken.clone(), 4_000), broken);
}

#[test]
fn what_only_starts_like_a_photo_is_refused() {
    for start in [
        &b"\0\0\0\x18ftypheic"[..],
        b"\0\0\0\x18ftypavif",
        b"II*\0",
        b"MM\0*",
    ] {
        let refused = take_in([start, &[7; 90]].concat());
        assert!(matches!(refused, Err(CantTake::Unknown)), "{refused:?}");
    }
}
