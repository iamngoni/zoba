//
//  Zoba
//  edges_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for borders and outlines.

use proptest::prelude::*;
use zoba_file::testing::config;

use super::*;
use crate::testing::{gallery, kids, studio, styles};

#[test]
fn light_falls_on_borders_from_the_top_left() {
    // What Chrome paints for them.
    for (own, light, dark) in [
        ("#999999", [238; 3], [69; 3]),
        ("#8888cc", [170, 170, 255], [80, 80, 120]),
        ("#2d6bff", [45, 107, 255], [30, 71, 171]),
        ("#ffffff", [255; 3], [171; 3]),
        ("#212121", [117; 3], [0; 3]),
        // Those that are nearly black have nothing below them.
        ("#202020", [200; 3], [116; 3]),
        ("#00002a", [0, 0, 210], [0, 0, 126]),
        ("#111111", [185; 3], [101; 3]),
        ("#000000", [168; 3], [84; 3]),
    ] {
        let color: Color = own.parse().unwrap();
        for (is_light, wanted) in [(true, light), (false, dark)] {
            let is = shaded(color, is_light);
            let all = [is.r, is.g, is.b].into_iter().zip(wanted);
            let is_near = all.into_iter().all(|(is, wanted)| is.abs_diff(wanted) <= 1);
            assert!(is_near, "{own} in the light: {is_light}, is {is}");
        }
    }
    let half = Color::rgb(153, 153, 153).with_alpha(128);
    assert_eq!(shaded(half, true).a, 128);
}

#[test]
fn some_borders_are_two_lines() {
    let along = |kind: &str, width: &str| {
        let own = styles(&[
            ("border-top-width", width),
            ("border-top-style", kind),
            ("border-top-color", "rgb(153, 153, 153)"),
        ]);
        lines(&own, 0)
    };
    let widths = |kind, width| along(kind, width).map(|own| (own.start, own.width));
    assert_eq!(widths("solid", "6px"), [(0.0, 6.0), (6.0, 0.0)]);
    assert_eq!(widths("double", "9px"), [(0.0, 3.0), (6.0, 3.0)]);
    assert_eq!(widths("groove", "6px"), [(0.0, 3.0), (3.0, 3.0)]);
    assert_eq!(widths("inset", "6px"), [(0.0, 6.0), (6.0, 0.0)]);
    // Too thin for two.
    assert_eq!(widths("double", "2px"), [(0.0, 2.0), (2.0, 0.0)]);
    assert_eq!(widths("ridge", "1px"), [(0.0, 1.0), (1.0, 0.0)]);
    let colors = |kind| along(kind, "6px").map(|own| own.color);
    let [dark, light] = colors("groove");
    assert_eq!(colors("ridge"), [light, dark]);
    assert_eq!(colors("inset")[0], dark);
    assert_eq!(colors("outset")[0], light);
    assert_eq!(along("dashed", "2px")[0].kind, Kind::Dashed);
    assert_eq!(along("dotted", "2px")[0].kind, Kind::Dotted);
}

#[test]
fn sides_that_look_the_same_are_one_stroke() {
    let side = |width: f64, color: Color, kind: Kind| Side {
        width,
        color,
        kind,
        start: 0.0,
    };
    let (red, blue) = (Color::rgb(255, 0, 0), Color::rgb(0, 0, 255));
    let thin = side(1.0, red, Kind::Solid);
    let ring = [thin, Side::default(), thin, side(4.0, blue, Kind::Dashed)];
    assert_eq!(
        json!(strokes(&ring, 2.0)),
        json!([
            {"paint": "#FF0000", "width": [2, 0, 2, 0]},
            {"paint": "#0000FF", "width": [0, 0, 0, 8], "dash": [16, 8]},
        ])
    );
    let dots = strokes(&[side(2.0, blue, Kind::Dotted); 4], 1.0);
    assert_eq!(
        json!(dots),
        json!([{"paint": "#0000FF", "width": 2, "dash": [0.1, 4], "cap": "round"}])
    );
    let dashes = strokes(&[side(1.0, blue, Kind::Dashed); 4], 1.0);
    assert_eq!(dashes[0]["dash"], json!([3, 2]), "longer where it is thin");
}

#[test]
fn borders_become_what_frames_can_have() {
    gallery("edges", |own| {
        let strokes = |name: &str| {
            let all = kids(own.at(name)).iter();
            all.map(|own| (&own["type"], &own["stroke"]["paint"], &own["fill"]))
                .map(|(kind, stroke, fill)| {
                    let paint = if stroke.is_null() { fill } else { stroke };
                    (kind.as_str().unwrap(), paint.as_str().unwrap_or_default())
                })
                .collect::<Vec<_>>()
        };
        // Something that turns: one side of the ring, and the rest of it.
        assert_eq!(
            strokes("Spinner"),
            [("path", "#2D6BFF"), ("path", "#DDDDDD")]
        );
        let pressed = [("path", "#AAAAFF"), ("path", "#505078")];
        let (raised, sunk) = (strokes("Ridge"), strokes("Groove"));
        assert_eq!((raised.len(), sunk.len()), (4, 4));
        assert!(pressed.iter().all(|own| raised.contains(own)));
        assert_eq!(raised[..2], sunk[2..], "the other way round inside");
        assert_eq!(
            strokes("Outset"),
            [("path", "#545454"), ("path", "#A8A8A8")]
        );
        // A box without any room makes a triangle.
        let arrow = own.at("Arrow");
        assert_eq!(
            (&arrow["type"], &arrow["w"], &arrow["h"]),
            (&json!("path"), &json!(40), &json!(20))
        );
        // An outline takes no room, and follows the corners of its box.
        let outline = &kids(own.at("Dashes"))[0];
        assert_eq!(
            (&outline["x"], &outline["w"], &outline["radius"]),
            (&json!(-4), &json!(104), &json!(14))
        );
        assert_eq!(outline["stroke"]["align"], "outside");
        assert_eq!(own.at("Dots")["stroke"]["cap"], "round");
        assert_eq!(own.at("Clear")["stroke"], Json::Null);
        assert_eq!(own.at("Gradient")["stroke"]["paint"]["paint"], "linear");
        assert_eq!(own.at("Framed")["fill"]["paint"], "image");
        assert_eq!(own.at("Double")["stroke"]["width"], 3);
        // What hides what sticks out of it has its outline beside it.
        let names = own.names();
        let at = names.iter().position(|own| own == "Over").unwrap();
        assert_eq!(names[at..], ["Over", "Box", "Outline"]);
    });
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn every_side_is_drawn_once(colors in [0..4_u8, 0..4_u8, 0..4_u8, 0..4_u8], w in 20.0..200.0, h in 20.0..200.0) {
        let ring = colors.map(|own| Side {
            width: 6.0,
            color: if own == 0 { Color::CLEAR } else { Color::rgb(own * 60, 0, 0) },
            ..Side::default()
        });
        prop_assume!(is_cut(&ring));
        let rect = Rect::new(0.0, 0.0, w, h);
        let mut count = [0; 4];
        for (first, sides) in groups(&ring) {
            for nth in 0..sides {
                let at = (first + nth) % 4;
                count[at] += 1;
                prop_assert!(ring[at].is_like(&ring[first]));
            }
            // Each stays in the box, and reaches from corner to corner.
            let own = studio().outline(&slanted(&rect, &ring, first, sides)).unwrap();
            let is_in = own.x >= -0.01 && own.y >= -0.01 && own.right() <= w + 0.01 && own.bottom() <= h + 0.01;
            prop_assert!(is_in, "{own:?}");
            let long = if first % 2 == 0 { own.w - w } else { own.h - h };
            prop_assert!(long.abs() < 0.01, "{own:?}");
        }
        prop_assert_eq!(count, ring.map(|own| i32::from(own.is_seen())));
    }
}
