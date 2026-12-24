//
//  Zoba
//  png.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Writes pictures as PNG, on every core.
//!
//! What a PNG holds is packed as one stream, from the first row to the last.
//! Skia does that on one thread, which takes longer than drawing most
//! screens. Here the rows are split into stretches, which are packed side by
//! side. Each ends on a whole byte, so together they are one stream again.

use flate2::{Compress, Compression, Crc, FlushCompress};
use rayon::iter::{IntoParallelIterator, ParallelIterator};
use skia_safe::{AlphaType, ColorSpace, ColorType, Image, ImageInfo, image::CachingHint};

/// How hard to try. Measured on 82 screens: 2 makes files 3% bigger than 6
/// does, in nearly the same time.
const LEVEL: u32 = 6;

/// How much one stretch holds before it is packed, in bytes. A screenshot
/// has about as many as there are cores then. Smaller ones pack a little
/// worse, because each starts knowing nothing.
const STRETCH: usize = 768 << 10;

/// The largest number below 65536 that is prime, which checksums go round.
const ROUND: u64 = 65_521;

/// Some rows, packed.
struct Stretch {
    packed: Vec<u8>,
    /// The checksum of what was packed, and how much that was.
    sum: (u64, u64),
    size: u64,
}

/// Writes a picture as PNG. `None` when its pixels can't be read.
pub(crate) fn write(image: &Image) -> Option<Vec<u8>> {
    let (w, h) = (usize::try_from(image.width()).ok()?, image.height());
    let (wide, high) = (u32::try_from(w).ok()?, u32::try_from(h).ok()?);
    let rows = i32::try_from(STRETCH / (w * 4 + 1)).ok()?.max(1);
    let starts: Vec<i32> = (0..h).step_by(usize::try_from(rows).ok()?).collect();
    let read = |start: i32| Rows::read(image, start, rows.min(h - start));
    // A picture that nothing shines through needs a quarter less.
    let is_solid = image.is_opaque()
        || starts
            .clone()
            .into_par_iter()
            .all(|start| read(start).is_some_and(|rows| rows.is_solid()));
    let bytes = if is_solid { 3 } else { 4 };
    let stretches: Option<Vec<Stretch>> = starts
        .into_par_iter()
        .map(|start| {
            let rows = Rows::read(image, start, rows.min(h - start))?;
            let filtered = rows.filtered(bytes);
            Some(Stretch {
                packed: pack(&filtered, start + rows.count == h)?,
                sum: sum(&filtered),
                size: filtered.len() as u64,
            })
        })
        .collect();
    let mut stretches = stretches?;
    // What tells a reader how the stream is packed goes before all of it.
    stretches.first_mut()?.packed.splice(0..0, [0x78, 0x01]);

    let mut file = b"\x89PNG\r\n\x1a\n".to_vec();
    let kind = if is_solid { 2 } else { 6 };
    let mut about = Vec::with_capacity(13);
    about.extend(wide.to_be_bytes());
    about.extend(high.to_be_bytes());
    about.extend([8, kind, 0, 0, 0]);
    chunk(&mut file, *b"IHDR", &about);
    chunk(&mut file, *b"sRGB", &[0]);
    let mut whole = (1, 0);
    for stretch in &stretches {
        chunk(&mut file, *b"IDAT", &stretch.packed);
        whole = joined(whole, stretch.sum, stretch.size);
    }
    let check = u32::try_from(whole.1 << 16 | whole.0).ok()?;
    chunk(&mut file, *b"IDAT", &check.to_be_bytes());
    chunk(&mut file, *b"IEND", &[]);
    Some(file)
}

/// How much of what is behind a picture it hides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hides {
    /// Nothing. There is nothing in it.
    Nothing,
    Some,
    Everything,
}

/// How much of what is behind it a picture hides. One that can't be read is
/// taken to hide some.
pub(crate) fn hides(image: &Image) -> Hides {
    if image.is_opaque() {
        return Hides::Everything;
    }
    let Some(rows) = Rows::read(image, 0, image.height()) else {
        return Hides::Some;
    };
    if rows.is_solid() {
        return Hides::Everything;
    }
    let is_clear = rows
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .all(|pixel| pixel[3] == 0);
    if is_clear {
        Hides::Nothing
    } else {
        Hides::Some
    }
}

/// Some rows of a picture, and the one before them.
struct Rows {
    /// Red, green, blue and how solid, for every pixel.
    pixels: Vec<u8>,
    /// How many bytes a row has.
    row: usize,
    /// How many rows there are, not counting the one before them.
    count: i32,
    has_before: bool,
}

impl Rows {
    fn read(image: &Image, start: i32, count: i32) -> Option<Self> {
        let has_before = start > 0;
        let above = i32::from(has_before);
        let size = (image.width(), count + above);
        let info = ImageInfo::new(
            size,
            ColorType::RGBA8888,
            AlphaType::Unpremul,
            ColorSpace::new_srgb(),
        );
        let row = info.min_row_bytes();
        let mut pixels = vec![0; row * usize::try_from(size.1).ok()?];
        let hint = CachingHint::Disallow;
        image
            .read_pixels(&info, &mut pixels, row, (0, start - above), hint)
            .then_some(Self {
                pixels,
                row,
                count,
                has_before,
            })
    }

    fn is_solid(&self) -> bool {
        self.pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| pixel[3] == 0xFF)
    }

    /// The rows as a PNG has them: each says how it was changed to pack
    /// better, and then what is left of it.
    fn filtered(&self, bytes: usize) -> Vec<u8> {
        let narrow = |row: &[u8], into: &mut Vec<u8>| {
            into.clear();
            if bytes == 4 {
                into.extend_from_slice(row);
            } else {
                into.extend(
                    row.as_chunks::<4>()
                        .0
                        .iter()
                        .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]]),
                );
            }
        };
        let width = self.row / 4 * bytes;
        let (mut before, mut own) = (vec![0; width], Vec::with_capacity(width));
        let mut rows = self.pixels.chunks_exact(self.row);
        if self.has_before
            && let Some(row) = rows.next()
        {
            narrow(row, &mut before);
        }
        let mut out = Vec::with_capacity((width + 1) * rows.len());
        for row in rows {
            narrow(row, &mut own);
            // Either what changed since the pixel on the left, or since the
            // one above. Whichever leaves less to say.
            let left = own.iter().zip(own.get(bytes..).unwrap_or_default());
            let first: u64 = own.iter().take(bytes).map(|own| far(*own, 0)).sum();
            let across = first + left.map(|(left, own)| far(*own, *left)).sum::<u64>();
            let down: u64 = own
                .iter()
                .zip(&before)
                .map(|(own, above)| far(*own, *above))
                .sum();
            if down <= across {
                out.push(2);
                out.extend(
                    own.iter()
                        .zip(&before)
                        .map(|(own, above)| own.wrapping_sub(*above)),
                );
            } else {
                out.push(1);
                out.extend_from_slice(&own[..bytes.min(own.len())]);
                let left = own.iter().zip(own.get(bytes..).unwrap_or_default());
                out.extend(left.map(|(left, own)| own.wrapping_sub(*left)));
            }
            std::mem::swap(&mut before, &mut own);
        }
        out
    }
}

/// How much is left to say of a byte once another is taken from it.
fn far(own: u8, other: u8) -> u64 {
    u64::from(own.wrapping_sub(other).cast_signed().unsigned_abs())
}

/// Packs one stretch. All but the last end on a whole byte, and leave the
/// stream open.
fn pack(bytes: &[u8], is_last: bool) -> Option<Vec<u8>> {
    let mut packer = Compress::new(Compression::new(LEVEL), false);
    let mut out = Vec::with_capacity(bytes.len() / 8 + 1_024);
    let flush = if is_last {
        FlushCompress::Finish
    } else {
        FlushCompress::Sync
    };
    loop {
        let done = usize::try_from(packer.total_in()).ok()?;
        packer.compress_vec(&bytes[done..], &mut out, flush).ok()?;
        let has_all = packer.total_in() == bytes.len() as u64;
        // It stopped before the end only for want of room.
        if has_all && out.len() < out.capacity() {
            return Some(out);
        }
        out.reserve(out.len().max(1_024));
    }
}

/// The checksum of what a PNG packs.
fn sum(bytes: &[u8]) -> (u64, u64) {
    let (mut a, mut b) = (1_u64, 0_u64);
    // The numbers stay small enough for this many without going round.
    for part in bytes.chunks(1 << 16) {
        for byte in part {
            a += u64::from(*byte);
            b += a;
        }
        a %= ROUND;
        b %= ROUND;
    }
    (a, b)
}

/// The checksum of two stretches in a row, the second this long.
fn joined(first: (u64, u64), second: (u64, u64), size: u64) -> (u64, u64) {
    let before = (first.0 + ROUND - 1) % ROUND;
    (
        (before + second.0) % ROUND,
        (first.1 + second.1 + size % ROUND * before) % ROUND,
    )
}

fn chunk(file: &mut Vec<u8>, name: [u8; 4], data: &[u8]) {
    let length = u32::try_from(data.len()).unwrap_or(u32::MAX);
    file.extend(length.to_be_bytes());
    file.extend(name);
    file.extend_from_slice(data);
    let mut check = Crc::new();
    check.update(&name);
    check.update(data);
    file.extend(check.sum().to_be_bytes());
}

#[cfg(test)]
#[path = "png_tests.rs"]
mod tests;
