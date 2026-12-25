//
//  Zoba
//  sheet_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use zoba_view::Studio;

use super::*;
use crate::testing::{Pixels, STUDIO, drawn};

fn studio() -> &'static Studio {
    &STUDIO
}

#[test]
fn every_picture_has_its_place_and_its_number() {
    let colors = [
        "#C08040", "#4080C0", "#40C080", "#8040C0", "#C04080", "#80C040", "#208080",
    ];
    let files: Vec<_> = colors
        .iter()
        .enumerate()
        .map(|(at, color)| drawn(if at == 1 { (100, 300) } else { (480, 340) }, color, &[]))
        .collect();
    let files: Vec<&[u8]> = files.iter().map(Vec::as_slice).collect();
    let (file, size) = sheet(studio(), &files).unwrap();
    // Two rows, because there are six in one.
    assert_eq!(size, (6 * 240 + 70, 2 * 170 + 30));
    let seen = Pixels::of(&file);
    let near = |(x, y): (usize, usize), color: &str| {
        let parts = |text: &str| {
            let own: zoba_file::Color = text.parse().unwrap();
            [own.r, own.g, own.b]
        };
        let own = parts(&seen.at(x, y));
        let apart = own
            .iter()
            .zip(parts(color))
            .map(|(a, b)| a.abs_diff(b))
            .max();
        assert!(apart < Some(12), "{own:?} at {x},{y} isn't {color}");
    };
    let middle = |at: usize| (10 + 250 * (at % 6) + 120, 10 + 180 * (at / 6) + 85);
    for (at, color) in colors.iter().enumerate() {
        near(middle(at), color);
    }
    // The high one doesn't fill its place, and is seen whole.
    near((10 + 250 + 20, 10 + 85), "#DCE0E6");
    near((10 + 250 + 120, 12), "#4080C0");
    // Each has a dark corner with a light number.
    for at in 0..7 {
        let (x, y) = (10 + 250 * (at % 6) + 6, 10 + 180 * (at / 6) + 6);
        let corner = (0..20).flat_map(|dy| (0..20).map(move |dx| (x + dx, y + dy)));
        let light: Vec<u8> = corner
            .map(|(x, y)| seen.at(x, y).parse::<zoba_file::Color>().unwrap().g)
            .collect();
        assert!(
            light.iter().any(|own| *own < 50) && light.iter().any(|own| *own > 220),
            "{at}"
        );
    }
}

#[test]
fn a_few_pictures_take_little_room() {
    let one = drawn((300, 200), "#C08040", &[]);
    let (_, size) = sheet(studio(), &[&one]).unwrap();
    assert_eq!(size, (260, 190));
    // The same one twice is still two.
    let (_, size) = sheet(studio(), &[&one, &one]).unwrap();
    assert_eq!(size, (510, 190));
    assert!(sheet(studio(), &[b"nothing"]).is_err());
}
