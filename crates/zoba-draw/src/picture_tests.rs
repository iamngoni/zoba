//
//  Zoba
//  picture_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for reading pictures.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use std::{thread, time::Duration};

use skia_safe::surfaces;

use super::*;
use crate::{Format, encode};

/// A picture of one colour.
fn plain(w: i32, h: i32) -> Image {
    let mut surface = surfaces::raster_n32_premul((w, h)).unwrap();
    surface.canvas().clear(skia_safe::Color::RED);
    surface.image_snapshot()
}

fn asset(bytes: &[u8]) -> Asset {
    Asset::picture("a.png", "image/png", (1, 1), bytes)
}

fn linked_to(file: &str) -> Asset {
    Asset {
        data: AssetData::File(file.into()),
        ..asset(file.as_bytes())
    }
}

fn size(picture: &Picture) -> (i32, i32) {
    match picture {
        Picture::Ready(image) => (image.width(), image.height()),
        other => panic!("{other:?}"),
    }
}

#[test]
fn pictures_of_every_kind_can_be_read() {
    let image = plain(30, 20);
    for format in [Format::Png, Format::Jpeg(80), Format::Webp(80)] {
        let bytes = encode(&image, format).unwrap();
        let picture = Pictures::default().get(&asset(&bytes), None, true);
        assert_eq!(size(&picture), (30, 20), "{format:?}");
    }
    let gif = b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff,\x00\x00\x00\x00\x01\
        \x00\x01\x00\x00\x02\x02D\x01\x00;";
    let picture = Pictures::default().get(&asset(gif), None, true);
    assert_eq!(size(&picture), (1, 1));
}

#[test]
fn an_svg_is_drawn_large() {
    let svg =
        "<?xml version='1.0'?>\n<svg xmlns='http://www.w3.org/2000/svg' width='10' height='5'/>";
    let text = Asset::text("a.svg", "image/svg+xml", svg);
    assert_eq!(
        size(&Pictures::default().get(&text, None, true)),
        (2048, 1024)
    );
    let picture = Pictures::default().get(&asset(svg.as_bytes()), None, true);
    assert_eq!(size(&picture), (2048, 1024));
}

#[test]
fn an_svg_can_not_read_files() {
    let folder = tempfile::tempdir().unwrap();
    let secret = folder.path().join("secret.png");
    fs::write(&secret, encode(&plain(10, 10), Format::Png).unwrap()).unwrap();
    let svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='10' height='10'>\
        <image href='{}' width='10' height='10'/></svg>",
        secret.display()
    );
    let Picture::Ready(image) = Pictures::default().get(&asset(svg.as_bytes()), None, true) else {
        panic!("not drawn");
    };
    let photo = crate::testing::develop(&image);
    assert_eq!(photo.at(1000, 1000), [0, 0, 0, 0]);
}

#[test]
fn what_is_not_a_picture_is_broken() {
    let pictures = Pictures::default();
    for bytes in [&b""[..], b"hello", b"<svg", b"\x89PNG\r\n\x1a\n"] {
        assert!(matches!(
            pictures.get(&asset(bytes), None, true),
            Picture::Broken
        ));
    }
}

#[test]
fn a_huge_picture_is_made_smaller() {
    let bytes = encode(&plain(5000, 20), Format::Png).unwrap();
    let picture = Pictures::default().get(&asset(&bytes), None, true);
    assert_eq!(size(&picture), (4096, 16));
}

#[test]
fn a_picture_that_claims_to_be_enormous_is_refused() {
    // A real header for 100,000 by 100,000 pixels, with hardly any of them.
    let mut bytes = encode(&plain(1, 1), Format::Png).unwrap();
    bytes[16..24].copy_from_slice(&[0, 1, 0x86, 0xA0, 0, 1, 0x86, 0xA0]);
    let crc = crc(&bytes[12..29]).to_be_bytes();
    bytes[29..33].copy_from_slice(&crc);
    let picture = Pictures::default().get(&asset(&bytes), None, true);
    assert!(matches!(picture, Picture::Broken));
}

/// The check PNG has on each part.
fn crc(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
            (crc >> 1) ^ (0xEDB8_8320 & (!(crc & 1)).wrapping_add(1))
        })
    })
}

/// A camera's note that says how a photo has to be turned.
fn way_up(way: u8) -> Vec<u8> {
    let mut note = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
    note.extend([way, 0, 0, 0, 0, 0, 0, 0]);
    note
}

#[test]
fn a_photo_on_its_side_is_drawn_upright() {
    let image = plain(30, 20);
    let (upright, turned) = (way_up(1), way_up(6));
    for note in [&upright, &turned] {
        let long = |length: usize| u32::try_from(length).unwrap();
        let photo = encode(&image, Format::Jpeg(80)).unwrap();
        let mut jpeg = photo[..2].to_vec();
        jpeg.extend(b"\xff\xe1");
        jpeg.extend(u16::try_from(note.len() + 8).unwrap().to_be_bytes());
        jpeg.extend(b"Exif\0\0");
        jpeg.extend(note);
        jpeg.extend(&photo[2..]);

        // A PNG has it after its first chunk.
        let photo = encode(&image, Format::Png).unwrap();
        let mut png = photo[..33].to_vec();
        let mut chunk = b"eXIf".to_vec();
        chunk.extend(note);
        png.extend(long(note.len()).to_be_bytes());
        png.extend(&chunk);
        png.extend(crc(&chunk).to_be_bytes());
        png.extend(&photo[33..]);

        // A WebP needs a chunk of its own to say that there are notes.
        let photo = encode(&image, Format::Webp(80)).unwrap();
        let mut webp = b"WEBPVP8X\x0a\0\0\0\x08\0\0\0\x1d\0\0\x13\0\0".to_vec();
        webp.extend(&photo[12..]);
        webp.extend(b"EXIF");
        webp.extend(long(note.len()).to_le_bytes());
        webp.extend(note);
        let head = [b"RIFF".to_vec(), long(webp.len()).to_le_bytes().to_vec()].concat();
        let webp = [head, webp].concat();

        for (kind, file) in [("jpeg", jpeg), ("png", png), ("webp", webp)] {
            let asset = Asset::from_picture("photo", file).unwrap();
            let (w, h) = asset.size.unwrap();
            let drawn = size(&Pictures::default().get(&asset, None, true));
            assert_eq!(
                drawn,
                (i32::try_from(w).unwrap(), i32::try_from(h).unwrap()),
                "{kind}"
            );
            // A PNG is drawn as it is, whatever its notes say.
            let is_turned = std::ptr::eq(note, &raw const turned) && kind != "png";
            assert_eq!(drawn, if is_turned { (20, 30) } else { (30, 20) }, "{kind}");
        }
    }
}

#[test]
fn links_stay_near_the_design() {
    let folder = tempfile::tempdir().unwrap();
    let designs = folder.path().join("designs");
    fs::create_dir_all(&designs).unwrap();
    let bytes = encode(&plain(4, 4), Format::Png).unwrap();
    fs::write(folder.path().join("beside.png"), &bytes).unwrap();
    fs::write(designs.join("own.png"), &bytes).unwrap();
    let get = |file: &str, folder| Pictures::default().get(&linked_to(file), folder, true);
    let designs = Some(designs.as_path());
    assert_eq!(size(&get("own.png", designs)), (4, 4));
    assert_eq!(size(&get("../beside.png", designs)), (4, 4));
    let full = folder.path().join("beside.png");
    let broken = [
        ("own.png", None),
        ("nothing.png", designs),
        ("..", designs),
        ("../../../../beside.png", designs),
        (full.to_str().unwrap(), designs),
    ];
    for (file, folder) in broken {
        assert!(matches!(get(file, folder), Picture::Broken), "{file}");
    }
}

#[test]
fn a_picture_comes_while_other_things_are_drawn() {
    let pictures = Pictures::default();
    let asset = asset(&encode(&plain(30, 20), Format::Png).unwrap());
    let before = pictures.version();
    assert!(matches!(pictures.get(&asset, None, false), Picture::Coming));
    for _ in 0..1000 {
        if pictures.version() > before {
            break;
        }
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(size(&pictures.get(&asset, None, false)), (30, 20));
    // Asking for one that is on its way, and waiting, gives the picture.
    let other = self::asset(&encode(&plain(31, 20), Format::Png).unwrap());
    pictures.shelf(|shelf| shelf.put(other.id.clone(), Picture::Coming, BUDGET));
    assert_eq!(size(&pictures.get(&other, None, true)), (31, 20));
}

#[test]
fn pictures_unused_for_longest_go_first() {
    let mut shelf = Shelf::default();
    let ids: Vec<_> = (0..4_u8).map(|at| asset(&[at]).id).collect();
    let one = bytes(&plain(10, 10));
    for id in &ids[..3] {
        shelf.put(id.clone(), Picture::Ready(plain(10, 10)), one * 3);
    }
    assert!(shelf.get(&ids[0]).is_some(), "used just now");
    shelf.put(ids[3].clone(), Picture::Ready(plain(10, 10)), one * 3);
    let left: Vec<_> = ids.iter().map(|id| shelf.get(id).is_some()).collect();
    assert_eq!(left, [true, false, true, true]);
    shelf.put(ids[1].clone(), Picture::Ready(plain(10, 10)), 1);
    let left: Vec<_> = ids.iter().map(|id| shelf.get(id).is_some()).collect();
    assert_eq!(left, [false, true, false, false], "the newest always stays");
}
