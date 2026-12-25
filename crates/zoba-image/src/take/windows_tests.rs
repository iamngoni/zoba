//
//  Zoba
//  windows_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the pictures that Windows reads for Zoba.

use super::*;
use crate::take_in;

/// A TIFF without any packing: red on the left, and blue on the right.
fn tiff(w: u16, h: u16) -> Vec<u8> {
    let row = (0..w).flat_map(|x| if x < w / 2 { [255, 0, 0] } else { [0, 0, 255] });
    let row: Vec<u8> = row.collect();
    let pixels = row.repeat(usize::from(h));
    let start = u32::try_from(pixels.len()).unwrap() + 8;
    let long = u32::try_from(pixels.len()).unwrap();
    // How many bits each colour has comes after the list.
    let entries: [(u16, u16, u32, u32); 9] = [
        (256, 3, 1, u32::from(w)),
        (257, 3, 1, u32::from(h)),
        (258, 3, 3, start + 2 + 9 * 12 + 4),
        (259, 3, 1, 1),
        (262, 3, 1, 2),
        (273, 4, 1, 8),
        (277, 3, 1, 3),
        (278, 3, 1, u32::from(h)),
        (279, 4, 1, long),
    ];
    let mut file = b"II*\0".to_vec();
    file.extend(start.to_le_bytes());
    file.extend(pixels);
    file.extend(9_u16.to_le_bytes());
    for (tag, kind, count, value) in entries {
        file.extend(tag.to_le_bytes());
        file.extend(kind.to_le_bytes());
        file.extend(count.to_le_bytes());
        file.extend(value.to_le_bytes());
    }
    file.extend([0; 4]);
    file.extend([8, 0, 8, 0, 8, 0]);
    file
}

#[test]
fn what_windows_can_read_becomes_a_png() {
    let own = take_in(tiff(64, 32)).unwrap();
    assert!(own.starts_with(b"\x89PNG"));
    let pixels = Pixels::read(&own).unwrap();
    assert_eq!((pixels.width, pixels.height), (64, 32));
    assert_eq!(pixels.at(3, 3), [255, 0, 0, 255]);
    assert_eq!(pixels.at(60, 30), [0, 0, 255, 255]);
}

#[test]
fn it_is_no_larger_than_anybody_will_see() {
    let own = Pixels::read(&take_in(tiff(5_000, 10)).unwrap()).unwrap();
    assert_eq!(own.width, MOST);
}

#[test]
fn what_is_broken_is_refused() {
    let mut own = tiff(64, 32);
    own.truncate(40);
    assert!(take_in(own).is_err());
}
