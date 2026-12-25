//
//  Zoba
//  size.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! How big a picture is when it is looked at.
//!
//! Two kinds need more than their first few bytes. An SVG says it in words,
//! and a photo may be stored on its side with a note that it has to be turned.

/// The sides of a drawing longer than this are a mistake.
const LONGEST: f64 = 100_000.0;

/// How many pixels there are in each unit an SVG may use.
const UNITS: [(&str, f64); 8] = [
    ("px", 1.0),
    ("pt", 96.0 / 72.0),
    ("pc", 16.0),
    ("in", 96.0),
    ("cm", 96.0 / 2.54),
    ("mm", 96.0 / 25.4),
    ("rem", 16.0),
    ("em", 16.0),
];

/// How big an SVG says it is, in pixels.
pub(crate) fn of_svg(text: &str) -> Option<(u32, u32)> {
    let tag = svg_tag(text)?;
    let (mut across, mut down, mut view) = (None, None, None);
    for (name, value) in attributes(tag) {
        match name {
            "width" => across = length(value),
            "height" => down = length(value),
            "viewBox" => view = view_box(value),
            _ => {}
        }
    }
    let (w, h) = match (across, down, view) {
        (Some(w), Some(h), _) => (w, h),
        (Some(w), None, Some((wide, high))) => (w, w * high / wide),
        (None, Some(h), Some((wide, high))) => (h * wide / high, h),
        (None, None, Some(view)) => view,
        _ => return None,
    };
    let side = |own: f64| {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "from 1 to the longest"
        )]
        let side = own.round().clamp(1.0, LONGEST) as u32;
        side
    };
    Some((side(w), side(h)))
}

/// What comes after `<svg`, wherever that starts outside a comment.
pub(crate) fn svg_tag(mut text: &str) -> Option<&str> {
    loop {
        let start = text.find("<svg")?;
        match text.find("<!--").filter(|comment| *comment < start) {
            None => return Some(&text[start + 4..]),
            Some(comment) => {
                let inside = &text[comment + 4..];
                text = &inside[inside.find("-->")? + 3..];
            }
        }
    }
}

/// The attributes of a tag, from right after its name.
pub(crate) fn attributes(mut rest: &str) -> impl Iterator<Item = (&str, &str)> {
    std::iter::from_fn(move || {
        let (name, after) = rest.split_once('=')?;
        let name = name.trim();
        if name.contains(['<', '>']) {
            return None;
        }
        let after = after.trim_start();
        let quote = after
            .chars()
            .next()
            .filter(|own| ['"', '\''].contains(own))?;
        let (value, left) = after[1..].split_once(quote)?;
        rest = left;
        Some((name, value))
    })
}

fn number(words: &str) -> Option<f64> {
    let number: f64 = words.trim().parse().ok()?;
    (number.is_finite() && number > 0.0).then_some(number)
}

/// A length such as `24`, `24px` or `2cm`. Shares such as `100%` depend on
/// where the drawing ends up.
fn length(words: &str) -> Option<f64> {
    let words = words.trim();
    let unit = UNITS
        .iter()
        .find_map(|(unit, pixels)| Some((words.strip_suffix(unit)?, pixels)));
    match unit {
        Some((words, pixels)) => Some(number(words)? * pixels),
        None => number(words),
    }
}

/// How wide and high a `viewBox` is.
fn view_box(words: &str) -> Option<(f64, f64)> {
    let mut sides = words
        .split(|own: char| own == ',' || own.is_whitespace())
        .filter(|side| !side.is_empty())
        .skip(2);
    Some((number(sides.next()?)?, number(sides.next()?)?))
}

/// Whether a photo is stored on its side, so that its width is its height. A
/// PNG may say so too, but nothing that draws them listens.
pub(crate) fn is_on_its_side(file: &[u8]) -> bool {
    way_up(file) >= 5
}

/// Which way up a photo was taken, from 1 to 8 as cameras count it. From 5 on
/// it is on its side, and 1 is one that says nothing.
#[must_use]
pub fn way_up(file: &[u8]) -> u16 {
    let note = jpeg_note(file).or_else(|| webp_note(file));
    note.and_then(way_in).unwrap_or(1)
}

/// Some bytes of a file, if it is that long.
fn part(file: &[u8], at: usize, long: usize) -> Option<&[u8]> {
    file.get(at..at.checked_add(long)?)
}

fn short(file: &[u8], at: usize, is_little: bool) -> Option<u16> {
    let bytes = part(file, at, 2)?.try_into().ok()?;
    Some(if is_little {
        u16::from_le_bytes(bytes)
    } else {
        u16::from_be_bytes(bytes)
    })
}

fn long(file: &[u8], at: usize, is_little: bool) -> Option<usize> {
    let bytes = part(file, at, 4)?.try_into().ok()?;
    let number = if is_little {
        u32::from_le_bytes(bytes)
    } else {
        u32::from_be_bytes(bytes)
    };
    usize::try_from(number).ok()
}

/// The camera's notes in a JPEG.
fn jpeg_note(file: &[u8]) -> Option<&[u8]> {
    let mut at = file.starts_with(b"\xff\xd8").then_some(2)?;
    loop {
        let [0xff, kind] = *part(file, at, 2)? else {
            return None;
        };
        // The picture itself starts here, and notes come before it.
        if kind == 0xda {
            return None;
        }
        let size = usize::from(short(file, at + 2, false)?).max(2);
        let inside = part(file, at + 4, size - 2)?;
        if kind == 0xe1
            && let Some(note) = inside.strip_prefix(b"Exif\0\0")
        {
            return Some(note);
        }
        at += 2 + size;
    }
}

/// The camera's notes in a WebP picture.
fn webp_note(file: &[u8]) -> Option<&[u8]> {
    let is_webp = file.starts_with(b"RIFF") && part(file, 8, 4)? == b"WEBP";
    let mut at = is_webp.then_some(12)?;
    loop {
        let size = long(file, at + 4, true)?;
        if part(file, at, 4)? == b"EXIF" {
            let note = part(file, at + 8, size)?;
            return Some(note.strip_prefix(b"Exif\0\0").unwrap_or(note));
        }
        at = at.checked_add(size.next_multiple_of(2))?.checked_add(8)?;
    }
}

/// The same, from the notes.
fn way_in(note: &[u8]) -> Option<u16> {
    let is_little = match note.get(..4)? {
        b"II*\0" => true,
        b"MM\0*" => false,
        _ => return None,
    };
    let start = long(note, 4, is_little)?;
    let count = usize::from(short(note, start, is_little)?);
    let entries = (0..count).map(|entry| start.saturating_add(2 + entry * 12));
    let mut ways = entries
        .filter(|at| short(note, *at, is_little) == Some(0x0112))
        .filter_map(|at| short(note, at.checked_add(8)?, is_little));
    ways.next().filter(|way| (1..=8).contains(way))
}

#[cfg(test)]
#[path = "size_tests.rs"]
mod tests;
