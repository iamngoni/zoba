//
//  Zoba
//  png_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for writing PNG.

use proptest::prelude::*;
use skia_safe::{Codec, Data, images};

use super::*;

/// A picture of these pixels, each red, green, blue and how solid.
fn picture(w: i32, pixels: &[u8]) -> Image {
    let row = usize::try_from(w).unwrap() * 4;
    let h = i32::try_from(pixels.len() / row).unwrap();
    let info = ImageInfo::new(
        (w, h),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        ColorSpace::new_srgb(),
    );
    images::raster_from_data(&info, Data::new_copy(pixels), row).unwrap()
}

/// The pixels in a file. Skia is told to leave see-through ones as they are,
/// or it would round them.
fn read(file: &[u8]) -> Vec<u8> {
    let mut codec = Codec::from_data(Data::new_copy(file)).unwrap();
    let info = ImageInfo::new(
        codec.dimensions(),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        ColorSpace::new_srgb(),
    );
    let image = codec.get_image(info.clone(), None).unwrap();
    let mut pixels = vec![0; info.compute_min_byte_size()];
    let row = info.min_row_bytes();
    assert!(image.read_pixels(&info, &mut pixels, row, (0, 0), CachingHint::Disallow));
    pixels
}

/// Whether a file says how solid each pixel is.
fn has_clear(file: &[u8]) -> bool {
    match file[25] {
        2 => false,
        6 => true,
        other => panic!("{other}"),
    }
}

/// Something with flat parts, edges and noise in it, as designs and photos
/// have.
fn scene(w: usize, h: usize, seed: u64, clear: bool) -> Vec<u8> {
    let mut noise = seed | 1;
    (0..w * h)
        .flat_map(|at| {
            let (x, y) = (at % w, at / w);
            noise = noise
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            let grain = (noise >> 56) as u8;
            let solid = if clear && x > w / 2 { grain | 1 } else { 0xFF };
            match (x / 40 + y / 30) % 3 {
                0 => [0x17, 0x23, 0x1F, solid],
                1 => [x.to_le_bytes()[0], y.to_le_bytes()[0], 0x80, solid],
                _ => [grain, grain, grain, solid],
            }
        })
        .collect()
}

#[test]
fn a_picture_of_many_stretches_comes_back_exactly() {
    for clear in [false, true] {
        let pixels = scene(1_201, 900, 7, clear);
        let file = write(&picture(1_201, &pixels)).unwrap();
        assert!(read(&file) == pixels, "every pixel is the same");
        assert_eq!(has_clear(&file), clear);
        let count = file.windows(4).filter(|part| part == b"IDAT").count();
        assert!(count > 4, "{count}");
    }
}

#[test]
fn flat_colour_takes_hardly_any_room() {
    let pixels = [0x17, 0x23, 0x1F, 0xFF].repeat(2_000 * 1_000);
    let file = write(&picture(2_000, &pixels)).unwrap();
    assert!(file.len() < 60_000, "{}", file.len());
    assert!(read(&file) == pixels);
}

#[test]
fn checksums_of_parts_make_the_checksum_of_all() {
    let bytes = scene(100, 100, 3, true);
    let whole = sum(&bytes);
    for cut in [0, 1, 5_000, bytes.len()] {
        let (first, second) = bytes.split_at(cut);
        assert_eq!(joined(sum(first), sum(second), second.len() as u64), whole);
    }
    assert_eq!(sum(b"Wikipedia"), (0x0398, 0x11E6));
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0x20C4),
        ..ProptestConfig::default()
    })]

    /// Any picture comes back as it was, whatever its size.
    #[test]
    fn any_picture_comes_back(
        w in 1_usize..700,
        h in 1_usize..400,
        seed in any::<u64>(),
        clear in any::<bool>(),
    ) {
        let pixels = scene(w, h, seed, clear);
        let file = write(&picture(i32::try_from(w).unwrap(), &pixels)).unwrap();
        prop_assert!(read(&file) == pixels);
    }
}
