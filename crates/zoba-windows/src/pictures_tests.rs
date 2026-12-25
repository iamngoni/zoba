//
//  Zoba
//  pictures_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for reading pictures with what Windows has.

use proptest::prelude::*;

use super::*;

/// A TIFF without any packing, of three bytes for each pixel.
fn tiff(width: u16, height: u16, turned: u16, at: impl Fn(u16, u16) -> [u8; 3]) -> Vec<u8> {
    let pixels: Vec<u8> = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .flat_map(|(x, y)| at(x, y))
        .collect();
    let long = u32::try_from(pixels.len()).unwrap();
    let short = |tag: u16, value: u16| (tag, 3_u16, 1_u32, u32::from(value));
    // Three numbers don't fit in an entry, so they come first.
    let entries = [
        short(256, width),
        short(257, height),
        (258, 3, 3, 8),
        short(259, 1),
        short(262, 2),
        (273, 4, 1, 14),
        short(274, turned),
        short(277, 3),
        (278, 4, 1, height.into()),
        (279, 4, 1, long),
    ];
    let mut file = b"II*\0".to_vec();
    file.extend((14 + long + long % 2).to_le_bytes());
    for _ in 0..3 {
        file.extend(8_u16.to_le_bytes());
    }
    file.extend(&pixels);
    file.resize(file.len() + pixels.len() % 2, 0);
    file.extend(u16::try_from(entries.len()).unwrap().to_le_bytes());
    for (tag, kind, count, value) in entries {
        file.extend(tag.to_le_bytes());
        file.extend(kind.to_le_bytes());
        file.extend(count.to_le_bytes());
        file.extend(value.to_le_bytes());
    }
    file.extend(0_u32.to_le_bytes());
    file
}

/// Red on the left, blue on the right.
fn halves(x: u16, _: u16) -> [u8; 3] {
    if x < 20 { [255, 0, 0] } else { [0, 0, 255] }
}

fn at(picture: &Picture, x: u32, y: u32) -> [u8; 4] {
    let start = ((y * picture.width + x) * 4) as usize;
    picture.data[start..start + 4].try_into().unwrap()
}

#[test]
fn a_tiff_is_read() {
    let picture = read(&tiff(40, 30, 1, halves), 4_096).unwrap();
    assert_eq!([picture.width, picture.height], [40, 30]);
    assert_eq!(at(&picture, 0, 0), [255, 0, 0, 255]);
    assert_eq!(at(&picture, 39, 29), [0, 0, 255, 255]);
}

#[test]
fn a_picture_on_its_side_is_put_upright() {
    // This says that it has to be turned to the right.
    let picture = read(&tiff(40, 30, 6, halves), 4_096).unwrap();
    assert_eq!([picture.width, picture.height], [30, 40]);
    assert_eq!(at(&picture, 15, 2), [255, 0, 0, 255]);
    assert_eq!(at(&picture, 15, 37), [0, 0, 255, 255]);
    let picture = read(&tiff(40, 30, 6, halves), 20).unwrap();
    assert_eq!([picture.width, picture.height], [15, 20]);
    assert_eq!(at(&picture, 7, 1), [255, 0, 0, 255]);
}

#[test]
fn what_is_no_picture_is_not_read() {
    for own in [&b""[..], b"hello", &[0; 5_000]] {
        assert_eq!(read(own, 100), Err(CantRead::Unknown));
    }
    let mut half = tiff(40, 30, 1, halves);
    half.truncate(400);
    let error = read(&half, 100).unwrap_err();
    assert!(!error.to_string().is_empty());
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(3),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// It fits, nothing vanishes, and the proportions stay.
    #[test]
    fn a_large_picture_is_made_to_fit(w in 1_u32..100_000, h in 1_u32..100_000, most in 1_u32..9_000) {
        let [new_w, new_h] = within([w, h], most);
        prop_assert!(new_w >= 1 && new_h >= 1);
        prop_assert!(new_w.max(new_h) == most.min(w.max(h)));
        let scale = f64::from(new_w.max(new_h)) / f64::from(w.max(h));
        prop_assert!((f64::from(new_w) - f64::from(w) * scale).abs() <= 1.0);
        prop_assert!((f64::from(new_h) - f64::from(h) * scale).abs() <= 1.0);
    }
}
