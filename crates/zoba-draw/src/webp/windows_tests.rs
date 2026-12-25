//
//  Zoba
//  windows_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for WebP files on Windows.

use proptest::prelude::*;

use super::*;

/// Six pixels that are all different, by their number.
fn numbered(numbers: &[u8]) -> Vec<u8> {
    numbers.iter().flat_map(|own| [*own, 0, 0, 255]).collect()
}

fn picture(pixels: &[u8], w: i32, h: i32) -> Image {
    let info = ImageInfo::new(
        (w, h),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        ColorSpace::new_srgb(),
    );
    let row = usize::try_from(w).unwrap() * 4;
    images::raster_from_data(&info, Data::new_copy(pixels), row).unwrap()
}

fn pixels(image: &Image) -> Vec<u8> {
    let info = image.image_info().with_alpha_type(AlphaType::Unpremul);
    let row = usize::try_from(image.width()).unwrap() * 4;
    let mut own = vec![0; row * usize::try_from(image.height()).unwrap()];
    assert!(image.read_pixels(&info, &mut own, row, (0, 0), CachingHint::Disallow));
    own
}

#[test]
fn a_photo_is_turned_the_way_it_was_taken() {
    // 1 2 3
    // 4 5 6
    let own = numbered(&[1, 2, 3, 4, 5, 6]);
    for (way, wanted, size) in [
        (0, [1, 2, 3, 4, 5, 6], (3, 2)),
        (1, [1, 2, 3, 4, 5, 6], (3, 2)),
        (2, [3, 2, 1, 6, 5, 4], (3, 2)),
        (3, [6, 5, 4, 3, 2, 1], (3, 2)),
        (4, [4, 5, 6, 1, 2, 3], (3, 2)),
        (5, [1, 4, 2, 5, 3, 6], (2, 3)),
        (6, [4, 1, 5, 2, 6, 3], (2, 3)),
        (7, [6, 3, 5, 2, 4, 1], (2, 3)),
        (8, [3, 6, 2, 5, 1, 4], (2, 3)),
        (9, [1, 2, 3, 4, 5, 6], (3, 2)),
    ] {
        let made = turned(own.clone(), (3, 2), way);
        assert_eq!(made, (numbered(&wanted), size), "{way}");
    }
}

#[test]
fn what_is_broken_is_no_picture() {
    let file = write(&picture(&numbered(&[9; 64]), 8, 8), 80).unwrap();
    assert!(opened(&file).is_some());
    assert!(opened(&file[..file.len() / 2]).is_none());
    assert!(opened(b"RIFF\0\0\0\0WEBPVP8 ").is_none());
    assert!(opened(b"nothing like it").is_none());
}

#[test]
fn one_that_is_solid_stays_so() {
    let solid = picture(&numbered(&[9; 64]), 8, 8);
    let solid = solid
        .make_scaled(
            &solid.image_info().with_alpha_type(AlphaType::Opaque),
            skia_safe::SamplingOptions::default(),
        )
        .unwrap();
    assert!(solid.is_opaque());
    let read = opened(&write(&solid, 90).unwrap()).unwrap();
    assert!(read.is_opaque());
    assert_eq!((read.width(), read.height()), (8, 8));
}

proptest! {
    #![proptest_config(zoba_file::testing::config(48))]

    /// At its best nothing is lost, not even colours that can't be seen.
    #[test]
    fn at_its_best_it_is_exact(
        (w, h, own) in (1_i32..12, 1_i32..12).prop_flat_map(|(w, h)| {
            let count = usize::try_from(w * h * 4).unwrap();
            (Just(w), Just(h), proptest::collection::vec(any::<u8>(), count))
        }),
    ) {
        let file = write(&picture(&own, w, h), 100).unwrap();
        prop_assert_eq!(pixels(&opened(&file).unwrap()), own);
    }
}
