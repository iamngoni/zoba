//
//  Zoba
//  size_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for how big pictures are.

use proptest::prelude::*;

use super::*;
use crate::testing::config;

#[test]
fn a_drawing_says_how_big_it_is() {
    for (text, size) in [
        ("<svg width=\"24\" height=\"16\"/>", Some((24, 16))),
        ("<svg width='24px' height = '16px'>", Some((24, 16))),
        ("<svg width=\"1in\" height=\"2.54cm\"/>", Some((96, 96))),
        ("<svg width=\"12pt\" height=\"1pc\"/>", Some((16, 16))),
        ("<svg width=\"25.4mm\" height=\"2em\"/>", Some((96, 32))),
        ("<svg width=\"3rem\" height=\"1\"/>", Some((48, 1))),
        ("<svg viewBox=\"0 0 120 30\"/>", Some((120, 30))),
        (
            "<svg viewBox='-5,-5, 120,30' fill=\"none\"/>",
            Some((120, 30)),
        ),
        // One side and the shape give the other.
        ("<svg width=\"60\" viewBox=\"0 0 120 30\"/>", Some((60, 15))),
        (
            "<svg height=\"60\" viewBox=\"0 0 120 30\"/>",
            Some((240, 60)),
        ),
        // Shares say nothing by themselves.
        (
            "<svg width=\"100%\" height=\"100%\" viewBox=\"0 0 9 8\"/>",
            Some((9, 8)),
        ),
        ("<svg width=\"100%\" height=\"100%\"/>", None),
        ("<svg width=\"24\"/>", None),
        ("<svg/>", None),
        ("<svg width=\"0\" height=\"5\"/>", None),
        ("<svg width=\"-4\" height=\"5\"/>", None),
        ("<svg width=\"1e99\" height=\"5\"/>", Some((100_000, 5))),
        ("<svg width=\"NaN\" height=\"5\"/>", None),
        ("<svg viewBox=\"0 0 5\"/>", None),
        // What is in the drawing has sizes of its own.
        ("<svg><rect width=\"5\" height=\"5\"/></svg>", None),
        ("<svg width=24 height=16>", None),
        (
            "<?xml version=\"1.0\"?><!-- <svg width=\"1\" height=\"1\"/> -->\n<svg width=\"7\" height=\"8\"/>",
            Some((7, 8)),
        ),
        ("<!-- <svg width=\"1\" height=\"1\"/>", None),
        ("no drawing", None),
    ] {
        assert_eq!(of_svg(text), size, "{text}");
    }
}

/// A camera's notes with one thing in them, or several.
fn note(is_little: bool, entries: &[(u16, u16)]) -> Vec<u8> {
    let short = |number: u16| {
        if is_little {
            number.to_le_bytes()
        } else {
            number.to_be_bytes()
        }
    };
    let long = |number: u32| {
        if is_little {
            number.to_le_bytes()
        } else {
            number.to_be_bytes()
        }
    };
    let mut note = if is_little { *b"II*\0" } else { *b"MM\0*" }.to_vec();
    note.extend(long(8));
    note.extend(short(u16::try_from(entries.len()).unwrap()));
    for (tag, value) in entries {
        note.extend(short(*tag));
        note.extend(short(3));
        note.extend(long(1));
        note.extend(short(*value));
        note.extend([0, 0]);
    }
    note.extend(long(0));
    note
}

fn jpeg(note: &[u8]) -> Vec<u8> {
    // Something else first, as most cameras have.
    let mut file = b"\xff\xd8\xff\xe0\x00\x04ab\xff\xe1".to_vec();
    file.extend(u16::try_from(note.len() + 8).unwrap().to_be_bytes());
    file.extend(b"Exif\0\0");
    file.extend(note);
    file.extend(b"\xff\xda\x00\x02");
    file
}

fn webp(note: &[u8], start: &[u8]) -> Vec<u8> {
    let mut file = b"RIFF\0\0\0\0WEBPVP8X\x03\0\0\0abc\0EXIF".to_vec();
    let size = u32::try_from(note.len() + start.len()).unwrap();
    file.extend(size.to_le_bytes());
    file.extend(start);
    file.extend(note);
    file
}

#[test]
fn a_photo_may_be_on_its_side() {
    for is_little in [true, false] {
        for way in 1..=8 {
            let note = note(is_little, &[(0x010f, 6), (0x0112, way)]);
            for file in [jpeg(&note), webp(&note, b""), webp(&note, b"Exif\0\0")] {
                assert_eq!(is_on_its_side(&file), way >= 5, "{way} {is_little}");
            }
        }
    }
}

#[test]
fn a_photo_without_notes_is_as_it_is() {
    let odd = note(true, &[(0x0112, 9)]);
    let none = note(true, &[(0x010f, 6)]);
    for file in [
        jpeg(&odd),
        jpeg(&none),
        jpeg(b"not notes"),
        b"\xff\xd8\xff\xda\x00\x02\xff\xe1".to_vec(),
        b"\xff\xd8\x00\x00".to_vec(),
        b"\xff\xd8".to_vec(),
        b"GIF89a".to_vec(),
        Vec::new(),
    ] {
        assert!(!is_on_its_side(&file));
    }
}

proptest! {
    #![proptest_config(config(400))]

    #[test]
    fn a_broken_photo_is_no_trouble(
        way in 1_u16..=8,
        is_jpeg: bool,
        changes in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 0..12),
        cut in any::<prop::sample::Index>(),
    ) {
        let note = note(way % 2 == 0, &[(0x010f, 6), (0x0112, way)]);
        let mut file = if is_jpeg { jpeg(&note) } else { webp(&note, b"") };
        for (at, byte) in changes {
            let at = at.index(file.len());
            file[at] = byte;
        }
        file.truncate(cut.index(file.len() + 1));
        is_on_its_side(&file);
    }

    #[test]
    fn a_drawing_with_a_size_has_that_size(
        (w, h) in (1_u32..5000, 1_u32..5000),
        before in "[ a-z<!\\-\"'=>]{0,20}",
    ) {
        let text = format!("{before}\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\"></svg>");
        // Whatever comes first may hide it, but never makes it another size.
        prop_assert!([None, Some((w, h))].contains(&of_svg(&text)), "{text}");
        let view = format!("<svg viewBox=\"0 0 {w} {h}\"></svg>");
        prop_assert_eq!(of_svg(&view), Some((w, h)));
    }
}
