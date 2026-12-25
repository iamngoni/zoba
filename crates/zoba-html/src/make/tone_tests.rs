//
//  Zoba
//  tone_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for filters that change colours.

use proptest::prelude::*;
use serde_json::json;
use zoba_file::testing::config;

use super::*;
use crate::testing::{gallery, kids};

/// What a filter makes of a colour.
fn through(filter: &str, own: &str) -> String {
    let own: Color = own.parse().unwrap();
    Tone::read(filter)
        .map_or(own, |tone| tone.color(own))
        .to_string()
}

#[test]
fn colours_change_as_in_browsers() {
    // What Chrome shows for them.
    for (filter, own, wanted) in [
        ("grayscale(1)", "#2D6BFF", "#696969"),
        ("invert(1)", "#2D6BFF", "#D29400"),
        ("invert(0.5)", "#2D6BFF", "#808080"),
        ("sepia(1)", "#2D6BFF", "#948467"),
        ("sepia(0.5)", "#2D6BFF", "#6177B3"),
        ("brightness(0)", "#2D6BFF", "#000000"),
        ("brightness(200%)", "#203040", "#406080"),
        ("contrast(0)", "#2D6BFF", "#808080"),
        ("contrast(150%)", "#6D6B8F", "#646197"),
        ("saturate(0)", "#2D6BFF", "#686868"),
        ("saturate(200%)", "#2D6B8F", "#0076BE"),
        ("hue-rotate(360deg)", "#2D6BFF", "#2D6BFF"),
        ("hue-rotate(90deg)", "#2D6BFF", "#FF36A4"),
        ("brightness(0) invert(1)", "#2D6BFF80", "#FFFFFF80"),
    ] {
        let is = through(filter, own);
        let (is, wanted): (Color, Color) = (is.parse().unwrap(), wanted.parse().unwrap());
        let apart = [(is.r, wanted.r), (is.g, wanted.g), (is.b, wanted.b)];
        let is_near = apart.iter().all(|(a, b)| a.abs_diff(*b) <= 1);
        assert!(
            is_near && is.a == wanted.a,
            "{filter}: {own} is {is}, not {wanted}"
        );
    }
}

#[test]
fn some_filters_change_nothing() {
    for own in [
        "none",
        "",
        "blur(4px)",
        "opacity(0.5)",
        "grayscale(0)",
        "brightness(1) contrast(100%)",
        "hue-rotate(0deg)",
        "saturate(1)",
    ] {
        assert_eq!(Tone::read(own), None, "{own}");
    }
}

#[test]
fn every_colour_of_a_layer_goes_through() {
    let mut keys = json!({
        "type": "frame",
        "fill": [
            "#FF0000",
            {"paint": "linear", "stops": [["#FF0000", 0], ["#FF000080", 1]]},
            {"paint": "image", "asset": "photo-1"},
        ],
        "stroke": [{"paint": "#FF0000", "width": 2}, "#FF0000", {"paint": {"paint": "solid", "color": "#FF0000"}, "width": 1}],
        "effects": [{"effect": "shadow", "color": "#FF0000"}, {"effect": "blur", "radius": 2}],
        "runs": [{"text": "red", "fill": "#FF0000"}],
        "children": [{"type": "rect", "stroke": "#FF0000"}],
        "opacity": 0.5,
    });
    let own = keys.as_object_mut().unwrap();
    let mut asked = Vec::new();
    recolor(
        own,
        &mut |own| Color::rgb(0, 0, 255).with_alpha(own.a),
        &mut |asset| {
            asked.push(asset.to_owned());
            Some("other-1".to_owned())
        },
    );
    assert_eq!(asked, ["photo-1"]);
    let text = keys.to_string();
    assert!(!text.contains("FF0000"), "{text}");
    assert_eq!(text.matches("#0000FF").count(), 9);
    assert_eq!(
        keys["fill"][1]["stops"][1][0], "#0000FF80",
        "as solid as before"
    );
    assert_eq!(keys["fill"][2]["asset"], "other-1");
}

#[test]
fn pictures_are_made_anew() {
    gallery("filters", |own| {
        let pictures = own.all(&|own| own["fill"].to_string().contains("asset"));
        let asset = |at: usize| {
            let fill = &pictures[at]["fill"];
            let id = fill["asset"].as_str().or_else(|| fill[1]["asset"].as_str());
            own.layers
                .assets
                .iter()
                .find(|own| Some(own.id.as_str()) == id)
                .unwrap()
        };
        let AssetData::Bytes(grey) = &asset(0).data else {
            panic!("a photo stays one");
        };
        let grey = Pixels::read(grey).unwrap();
        let is_grey = |own: &[u8; 4]| own[0].abs_diff(own[1]) <= 2 && own[1].abs_diff(own[2]) <= 2;
        assert!(grey.data.as_chunks::<4>().0.iter().all(is_grey));
        let AssetData::Text(black) = &asset(2).data else {
            panic!("an SVG stays one");
        };
        assert_eq!(black.matches("feColorMatrix").count(), 1);
        assert_eq!(asset(2).size, Some((40, 30)));
        // The ground of an image goes through as well.
        assert_eq!(pictures[3]["fill"][0], "#FFFFFF");
        assert!(own.layers.notes.is_empty());
        let boxes = kids(&own.layers.layer);
        assert_eq!(boxes[1]["effects"][0]["color"], "#807F8566");
        assert_eq!(boxes[7]["opacity"], 0.4);
        assert_eq!(boxes[7]["stroke"]["paint"], "#2D6BFF");
    });
}

#[test]
fn an_svg_is_seen_through_another() {
    let tone = Tone::read("invert(1)").unwrap();
    let own = |svg: &str| tone.drawing(svg, (40, 30)).unwrap();
    let sized = own("<svg width=\"40\" height=\"30\" viewBox=\"0 0 4 3\"><g/></svg>");
    assert!(sized.contains("width=\"40\" height=\"30\" viewBox=\"0 0 40 30\""));
    assert!(sized.contains("preserveAspectRatio=\"xMidYMid meet\""));
    // One that doesn't say how large it is still doesn't.
    let loose = own("<svg viewBox=\"0 0 4 3\" preserveAspectRatio=\"xMinYMax slice\"/>");
    assert!(loose.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" viewBox"));
    assert!(loose.contains("preserveAspectRatio=\"xMinYMax slice\"><defs>"));
    assert!(
        own("<svg width=\"40\" height=\"30\"/>").contains("preserveAspectRatio=\"none\"><defs>")
    );
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn grey_stays_grey(v in 0..=255_u8, amount in 0..200_u32, angle in 0..360_u32) {
        let own = Color::rgb(v, v, v);
        for filter in [
            format!("grayscale({amount}%)"),
            format!("saturate({amount}%)"),
            format!("hue-rotate({angle}deg)"),
        ] {
            let is = Tone::read(&filter).map_or(own, |tone| tone.color(own));
            for part in [is.r, is.g, is.b] {
                prop_assert!(part.abs_diff(v) <= 1, "{filter} makes {is} of {own}");
            }
        }
    }

    #[test]
    fn turned_twice_a_colour_is_itself(r: u8, g: u8, b: u8, a: u8) {
        let own = Color { r, g, b, a };
        let tone = Tone::read("invert(1) invert(100%)").unwrap();
        prop_assert_eq!(tone.color(own), own);
    }
}
