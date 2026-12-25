//
//  Zoba
//  glyphs_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for signs from fonts of icons.

use proptest::prelude::*;
use serde_json::{Value as Json, json};
use zoba_file::testing::config;

use super::*;
use crate::testing::{element, gallery, kids, styles, text};

/// A picture with squares of some colours beside each other.
fn squares(colors: &[[u8; 4]]) -> Pixels {
    let mut picture = Pixels::clear(20 * colors.len() + 20, 30);
    let width = picture.width;
    for (at, pixel) in picture.data.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (at % width, at / width);
        if (5..25).contains(&y) && x >= 10 && x < width - 10 {
            *pixel = colors[(x - 10) / 20];
        }
    }
    picture
}

fn svg_of(colors: &[[u8; 4]]) -> Option<String> {
    let traced = trace(&squares(colors), Care::default());
    drawn(&traced, &Rect::new(10.0, 5.0, 20.0, 20.0), (10.0, 10.0))
}

#[test]
fn signs_are_as_large_as_their_box() {
    let svg = svg_of(&[[200, 80, 40, 255]]).unwrap();
    let start = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10.00\" height=\"10.00\" \
                 viewBox=\"10.00 5.00 20.00 20.00\" fill=\"#C85028\"><path d=\"M";
    assert!(svg.starts_with(start), "{svg}");
    // Those of several colours have one for each part.
    let two = svg_of(&[[200, 80, 40, 255], [20, 80, 200, 128]]).unwrap();
    assert!(two.contains("<path fill=\"#C85028\"") && two.contains("<path fill=\"#1450C880\""));
}

#[test]
fn what_has_too_many_parts_is_no_sign() {
    assert_eq!(svg_of(&[]), None, "nothing is to be seen");
    let colors: Vec<[u8; 4]> = (0..14u8)
        .map(|own| [(own % 4) * 80, (own / 4) * 80, (own % 3) * 120, 255])
        .collect();
    assert_eq!(svg_of(&colors), None);
}

/// A sign in a box.
fn sign(words: &str, color: &str, x: f64) -> Element {
    let styles = [("font-family", "Signs"), ("color", color)];
    let mut own = element("i", [100.0, 50.0, 24.0, 24.0], &[]);
    own.kids = vec![text(words, [100.0 + x, 50.0, 20.0, 24.0], &styles)];
    own
}

proptest! {
    #![proptest_config(config(64))]

    #[test]
    fn only_the_same_signs_are_the_same(
        one in ("[\u{E001}-\u{E003}]", 0..2_u8, 0..3_i8), other in ("[\u{E001}-\u{E003}]", 0..2_u8, 0..3_i8),
        away in 1.0..500.0_f64,
    ) {
        let made = |(words, color, x): &(String, u8, i8)| {
            sign(words, ["#c33", "#333"][usize::from(*color)], f64::from(*x))
        };
        let (first, mut second) = (made(&one), made(&other));
        prop_assert_eq!(key(&first) == key(&second), one == other);
        // It says nothing about where on the page it is.
        let before = key(&second);
        second.rect = second.rect.moved(away, away);
        for kid in &mut second.kids {
            let Kid::Text(text) = kid else { continue };
            for slice in &mut text.slices {
                slice.rect = slice.rect.moved(away, away);
            }
        }
        prop_assert_eq!(key(&second), before);
    }
}

#[test]
fn letters_are_as_faint_as_what_they_are_in() {
    let mut own = sign("\u{E001}", "#333", 0.0);
    own.style = styles(&[("color", "rgba(200, 80, 40, 0.5)")]);
    let mut inner = element(
        "::before",
        [0.0; 4],
        &[("opacity", "0.5"), ("color", "#fff")],
    );
    inner.kids = vec![Kid::Element(element(
        "b",
        [0.0; 4],
        &[("opacity", "0.1"), ("color", "#000")],
    ))];
    own.kids.push(Kid::Element(inner));
    let is = [[200, 80, 40, 128], [255, 255, 255, 128], [0, 0, 0, 13]];
    assert_eq!(colors(&own, 1.0), is);
}

/// The fills of the shapes in a layer.
fn fills(own: &Json) -> Vec<&Json> {
    let mut all: Vec<&Json> = kids(own).iter().flat_map(fills).collect();
    all.extend((own["type"] == "path").then_some(&own["fill"]));
    all
}

#[test]
fn signs_of_a_page_are_shapes() {
    gallery("glyphs", |own| {
        let blue = json!("#2D6BFF");
        for name in ["Typed", "Added", "High"] {
            assert_eq!(fills(own.at(name)), [&blue], "{name}");
        }
        let two = own.at("Two");
        let two = fills(two);
        assert_eq!(two.len(), 2);
        assert!(two.contains(&&json!("#2D6BFF4D")), "one is faint: {two:?}");
        // What it stands on stays its own.
        let button = own.at("Button");
        assert_eq!(
            (&button["fill"], button["w"].as_f64()),
            (&json!("#E08A66"), Some(44.0))
        );
        assert_eq!(fills(button), [&json!("#FFFFFF")]);
        let turned = own.all(&|own| own["rotate"] == 30);
        assert_eq!(fills(turned[0]), [&blue]);
        // Its colour is whole, and the sign is faint.
        let faint = own.at("Faint");
        assert_eq!(
            (&faint["opacity"], fills(faint)),
            (&json!(0.5), vec![&json!("#CC3333")])
        );
        let known = own.at("Known");
        assert_eq!(
            (&known["icon"], &known["weight"]),
            (&json!("house"), &json!(700))
        );
        // A picture is all that shows colours that go over into each other.
        assert_eq!(own.at("Gradient")["fill"]["paint"], "image");
        assert_eq!(own.layers.assets.len(), 1);
        let ends = own.all(&|own| own["about"] == "::after" && own["place"] == "free");
        assert_eq!(ends.len(), 2);
        assert!(
            ends.iter()
                .all(|own| own["x"] == 206 && fills(own) == [&json!("#58BD92")])
        );
        assert_eq!(own.layers.notes, Vec::<String>::new());
    });
}
