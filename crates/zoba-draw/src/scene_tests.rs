//
//  Zoba
//  scene_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for drawing layers, by looking at the pixels.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use proptest::prelude::*;
use serde_json::{Value as Json, json};
use zoba_file::AssetData;

use super::*;
use crate::{
    Shot,
    testing::{develop, photo, photo_with, stage},
};

fn rect(x: f64, y: f64, w: f64, h: f64, fill: &str) -> Json {
    json!({"type": "rect", "x": x, "y": y, "w": w, "h": h, "fill": fill})
}

fn with(mut layer: Json, key: &str, value: Json) -> Json {
    layer[key] = value;
    layer
}

#[test]
fn layers_cover_the_ones_before_them() {
    let photo = photo(&[
        rect(10.0, 10.0, 50.0, 50.0, "#FF0000"),
        rect(40.0, 40.0, 50.0, 50.0, "#0000FF"),
    ]);
    assert!(photo.is((20, 20), "#FF0000"));
    assert!(photo.is((50, 50), "#0000FF"));
    assert!(photo.is((95, 5), "#FFFFFF"));
}

#[test]
fn children_are_drawn_inside_their_parent() {
    let photo = photo(&[json!({
        "type": "frame", "x": 20, "y": 20, "w": 60, "h": 60, "fill": "#00FF00",
        "children": [rect(10.0, 10.0, 80.0, 10.0, "#FF0000")],
    })]);
    assert!(photo.is((35, 35), "#FF0000"));
    assert!(photo.is((95, 35), "#FF0000"), "it may stick out");
    assert!(photo.is((25, 25), "#00FF00"));
}

#[test]
fn a_frame_that_clips_cuts_off_what_sticks_out() {
    let photo = photo(&[json!({
        "type": "frame", "x": 20, "y": 20, "w": 60, "h": 60, "clip": true, "radius": 30,
        "children": [rect(-10.0, -10.0, 100.0, 100.0, "#FF0000")],
    })]);
    assert!(photo.is((50, 50), "#FF0000"));
    assert!(photo.is((95, 50), "#FFFFFF"));
    assert!(photo.is((22, 22), "#FFFFFF"), "corners are cut too");
}

#[test]
fn opacity_is_for_the_layer_as_a_whole() {
    let faded = |layer| photo(&[with(layer, "opacity", json!(0.5))]);
    let one = faded(rect(0.0, 0.0, 50.0, 50.0, "#000000"));
    assert!(one.is((25, 25), "#808080"));
    // Two that overlap inside a faded frame don't show through each other.
    let both = faded(json!({
        "type": "frame", "w": 100, "h": 100,
        "children": [
            rect(0.0, 0.0, 60.0, 60.0, "#000000"),
            rect(30.0, 30.0, 60.0, 60.0, "#000000"),
        ],
    }));
    assert!(both.is((10, 10), "#808080") && both.is((45, 45), "#808080"));
    let gone = photo(&[with(
        rect(0.0, 0.0, 50.0, 50.0, "#000000"),
        "opacity",
        json!(0),
    )]);
    assert!(gone.is((25, 25), "#FFFFFF"));
}

#[test]
fn layers_turn_clockwise_about_their_middle() {
    let bar = rect(20.0, 45.0, 60.0, 10.0, "#FF0000");
    let quarter = photo(&[with(bar.clone(), "rotate", json!(90))]);
    assert!(quarter.is((50, 25), "#FF0000") && quarter.is((50, 75), "#FF0000"));
    assert!(quarter.is((25, 50), "#FFFFFF"));
    let slanted = photo(&[with(bar, "rotate", json!(45))]);
    assert!(slanted.is((65, 65), "#FF0000"), "down to the right");
    assert!(slanted.is((65, 35), "#FFFFFF"));
}

#[test]
fn layers_can_be_mirrored() {
    let sided = |flip: &str| {
        photo(&[json!({
            "type": "frame", "x": 20, "y": 20, "w": 60, "h": 60, "flip": flip,
            "children": [rect(0.0, 0.0, 20.0, 20.0, "#FF0000")],
        })])
    };
    assert!(sided("x").is((75, 25), "#FF0000"));
    assert!(sided("y").is((25, 75), "#FF0000"));
    assert!(sided("xy").is((75, 75), "#FF0000"));
}

#[test]
fn a_solid_mask_cuts_along_its_edge() {
    let photo = photo(&[json!({
        "type": "frame", "w": 100, "h": 100, "children": [
            rect(0.0, 90.0, 100.0, 10.0, "#0000FF"),
            {"type": "ellipse", "mask": true, "x": 20, "y": 20, "w": 60, "h": 60, "fill": "#00FF00"},
            rect(0.0, 0.0, 100.0, 100.0, "#FF0000"),
        ],
    })]);
    assert!(photo.is((50, 50), "#FF0000"));
    assert!(photo.is((10, 10), "#FFFFFF"), "outside the mask");
    assert!(photo.is((50, 95), "#0000FF"), "before the mask");
}

#[test]
fn a_mask_has_its_borders() {
    let masked = |mask: Json| {
        photo(&[json!({"type": "frame", "w": 100, "h": 100, "children": [
            mask, rect(0.0, 0.0, 100.0, 100.0, "#FF0000"),
        ]})])
    };
    let round = |fill: Json| {
        json!({"type": "ellipse", "mask": true, "x": 20, "y": 20, "w": 60, "h": 60, "fill": fill,
            "stroke": {"paint": "#000000", "width": 10, "align": "outside"}})
    };
    let whole = masked(round(json!("#FFFFFF")));
    assert!(whole.is((50, 50), "#FF0000") && whole.is((15, 50), "#FF0000"));
    assert!(whole.is((5, 50), "#FFFFFF"));
    let ring = masked(round(json!([])));
    assert!(ring.is((50, 50), "#FFFFFF") && ring.is((15, 50), "#FF0000"));
}

#[test]
fn a_faded_mask_lets_part_of_it_through() {
    let fade = json!({"paint": "linear", "from": [0, 0], "to": [1, 0],
        "stops": [["#000000", 0], ["#00000000", 1]]});
    let photo = photo(&[json!({
        "type": "frame", "w": 100, "h": 100, "children": [
            {"type": "rect", "mask": true, "w": 100, "h": 100, "fill": fade},
            rect(0.0, 0.0, 100.0, 100.0, "#000000"),
        ],
    })]);
    let line = [5, 35, 65, 95].map(|x| photo.dark(x, 50));
    assert!(
        line.windows(2).all(|pair| pair[0] > pair[1] + 40),
        "{line:?}"
    );
}

#[test]
fn masks_inside_masks_leave_what_both_cover() {
    let photo = photo(&[json!({
        "type": "frame", "w": 100, "h": 100, "children": [
            {"type": "rect", "mask": true, "w": 60, "h": 100},
            {"type": "rect", "mask": true, "x": 40, "w": 60, "h": 100, "opacity": 0.5, "fill": "#000000"},
            rect(0.0, 0.0, 100.0, 100.0, "#000000"),
        ],
    })]);
    assert!(photo.is((20, 50), "#FFFFFF") && photo.is((80, 50), "#FFFFFF"));
    assert!(photo.is((50, 50), "#808080"));
}

#[test]
fn a_group_can_join_its_shapes() {
    let joined = |how: &str| {
        photo(&[json!({
            "type": "group", "combine": how, "fill": "#FF0000", "children": [
                {"type": "rect", "x": 10, "y": 10, "w": 50, "h": 50},
                {"type": "rect", "x": 40, "y": 40, "w": 50, "h": 50},
            ],
        })])
    };
    let places = [(20, 20), (50, 50), (80, 80)];
    for (how, wanted) in [
        ("union", [true, true, true]),
        ("subtract", [true, false, false]),
        ("intersect", [false, true, false]),
        ("exclude", [true, false, true]),
    ] {
        let photo = joined(how);
        let red = places.map(|place| photo.is(place, "#FF0000"));
        assert_eq!(red, wanted, "{how}");
    }
}

#[test]
fn joined_shapes_can_be_groups_and_turned() {
    let photo = photo(&[json!({
        "type": "group", "combine": "union", "fill": "#FF0000", "children": [
            {"type": "group", "children": [
                {"type": "rect", "x": 10, "y": 10, "w": 20, "h": 20},
                {"type": "rect", "x": 70, "y": 10, "w": 20, "h": 20},
            ]},
            {"type": "rect", "x": 10, "y": 65, "w": 80, "h": 10, "rotate": 90},
            {"type": "group", "combine": "union"},
        ],
    })]);
    assert!(photo.is((20, 20), "#FF0000") && photo.is((80, 20), "#FF0000"));
    assert!(photo.is((50, 40), "#FF0000") && photo.is((20, 70), "#FFFFFF"));
}

#[test]
fn boxes_are_sharp_wherever_they_are() {
    let photo = photo(&[rect(10.3, 10.4, 50.3, 50.4, "#000000")]);
    assert_eq!(photo.across(30).len(), 3, "white, black, white");
    let soft = Look {
        snap: false,
        ..Look::default()
    };
    let soft = photo_with(&[rect(10.3, 10.4, 50.3, 50.4, "#000000")], 1.0, &soft);
    assert_eq!(soft.across(30).len(), 5, "with grey between them");
}

#[test]
fn a_box_thinner_than_a_pixel_does_not_vanish() {
    for x in 0..10 {
        let x = 50.0 + f64::from(x) / 10.0;
        let photo = photo(&[rect(x, 0.0, 0.4, 100.0, "#000000")]);
        let dark: u32 = (0..100).map(|x| u32::from(photo.dark(x, 50))).sum();
        assert!((90..115).contains(&dark), "{dark} at {x}");
    }
}

#[test]
fn text_is_drawn_in_its_fills() {
    let photo = photo(&[json!({
        "type": "text", "text": "\u{2588}\u{2588}\u{2588}\u{2588}", "size": 40, "font": "Menlo",
        "fill": ["#FF0000", {"paint": "solid", "color": "#0000FF", "opacity": 0.5}],
    })]);
    assert!(photo.is((40, 25), "#800080") || photo.is((40, 25), "#7F0080"));
}

#[test]
fn a_note_has_paper_and_words() {
    let note = json!({"type": "note", "w": 100, "h": 100, "text": "Hi"});
    let plain = photo(std::slice::from_ref(&note));
    assert!(plain.is((90, 90), "#FEE79A"));
    let words = (16..40).any(|x| plain.dark(x, 26) > 150);
    assert!(words, "with its words on it");
    let blue = photo(&[with(note, "fill", json!("#CCE5FF"))]);
    assert!(blue.is((90, 90), "#CCE5FF"));
}

#[test]
fn a_blur_softens_the_whole_layer() {
    let blurred = with(
        rect(30.0, 30.0, 40.0, 40.0, "#000000"),
        "effects",
        json!([{"effect": "blur", "radius": 4}]),
    );
    let photo = photo(&[blurred]);
    assert!(photo.dark(50, 50) > 250);
    let edge = photo.dark(30, 50);
    assert!((100..156).contains(&edge), "half way at the edge: {edge}");
    assert!(photo.dark(26, 50) > 10 && photo.dark(10, 50) == 0);
}

#[test]
fn a_backdrop_blur_softens_only_what_is_behind_it() {
    let photo = photo(&[
        rect(0.0, 0.0, 50.0, 100.0, "#000000"),
        json!({"type": "rect", "x": 20, "y": 20, "w": 60, "h": 60,
            "effects": [{"effect": "backdrop-blur", "radius": 5}]}),
    ]);
    assert_eq!(photo.across(10).len(), 2, "sharp where it isn't covered");
    let edge = photo.dark(50, 50);
    assert!((90..166).contains(&edge), "{edge}");
    assert!(photo.dark(22, 50) > 250 && photo.dark(78, 50) < 5);
}

#[test]
fn a_backdrop_blur_takes_the_place_of_what_it_blurs() {
    let nodes = stage(&[
        rect(0.0, 0.0, 50.0, 100.0, "#000000"),
        json!({"type": "rect", "x": 20, "y": 20, "w": 60, "h": 60,
            "effects": [{"effect": "backdrop-blur", "radius": 5}]}),
    ]);
    // Without a background, what is sharp would show through.
    let shot = Shot {
        area: Rect::new(0.0, 0.0, 100.0, 100.0),
        scale: 1.0,
        background: None,
    };
    let nodes: Vec<&Node> = nodes.iter().collect();
    let mut artist = Artist::new(&Stock::default());
    let photo = develop(&artist.picture(&nodes, &shot, &Look::default()).unwrap());
    let solid = |x: usize| photo.at(x, 50)[3];
    assert!((90..166).contains(&solid(50)), "{}", solid(50));
    assert!((150..250).contains(&solid(46)), "{}", solid(46));
    assert_eq!((solid(10), solid(90)), (255, 0));
}

/// What two solid colours make, worked out from the definitions CSS uses.
fn mixed(blend: Blend, top: [f64; 3], under: [f64; 3]) -> [f64; 3] {
    let light = |[r, g, b]: [f64; 3]| 0.3 * r + 0.59 * g + 0.11 * b;
    let fit = |color: [f64; 3]| {
        let l = light(color);
        let (least, most) = (
            color.into_iter().fold(f64::MAX, f64::min),
            color.into_iter().fold(f64::MIN, f64::max),
        );
        color.map(|part| {
            let part = if least < 0.0 {
                l + (part - l) * l / (l - least)
            } else {
                part
            };
            if most > 1.0 {
                l + (part - l) * (1.0 - l) / (most - l)
            } else {
                part
            }
        })
    };
    let lit = |color: [f64; 3], l: f64| fit(color.map(|part| part + l - light(color)));
    let strength = |[r, g, b]: [f64; 3]| r.max(g).max(b) - r.min(g).min(b);
    let strong = |color: [f64; 3], by: f64| {
        let least = color.into_iter().fold(f64::MAX, f64::min);
        let whole = strength(color);
        color.map(|part| {
            if whole > 0.0 {
                (part - least) / whole * by
            } else {
                0.0
            }
        })
    };
    match blend {
        Blend::Hue => return lit(strong(top, strength(under)), light(under)),
        Blend::Saturation => return lit(strong(under, strength(top)), light(under)),
        Blend::Color => return lit(top, light(under)),
        Blend::Luminosity => return lit(under, light(top)),
        _ => {}
    }
    let screen = |a: f64, b: f64| a + b - a * b;
    let hard = |s: f64, d: f64| {
        if s <= 0.5 {
            2.0 * s * d
        } else {
            screen(2.0 * s - 1.0, d)
        }
    };
    std::array::from_fn(|at| {
        let (s, d) = (top[at], under[at]);
        match blend {
            Blend::Darken => s.min(d),
            Blend::Multiply => s * d,
            Blend::LinearBurn => (s + d - 1.0).max(0.0),
            Blend::ColorBurn if d >= 1.0 => 1.0,
            Blend::ColorBurn if s <= 0.0 => 0.0,
            Blend::ColorBurn => 1.0 - ((1.0 - d) / s).min(1.0),
            Blend::Lighten => s.max(d),
            Blend::Screen => screen(s, d),
            Blend::LinearDodge => (s + d).min(1.0),
            Blend::ColorDodge if d <= 0.0 => 0.0,
            Blend::ColorDodge if s >= 1.0 => 1.0,
            Blend::ColorDodge => (d / (1.0 - s)).min(1.0),
            Blend::Overlay => hard(d, s),
            Blend::HardLight => hard(s, d),
            Blend::SoftLight if s <= 0.5 => d - (1.0 - 2.0 * s) * d * (1.0 - d),
            Blend::SoftLight => {
                let curve = if d <= 0.25 {
                    ((16.0 * d - 12.0) * d + 4.0) * d
                } else {
                    d.sqrt()
                };
                d + (2.0 * s - 1.0) * (curve - d)
            }
            Blend::Difference => (s - d).abs(),
            Blend::Exclusion => s + d - 2.0 * s * d,
            _ => s,
        }
    })
}

proptest! {
    #![proptest_config(zoba_file::testing::config(24))]

    #[test]
    fn every_blend_mode_mixes_as_css_says(top in any::<[u8; 3]>(), under in any::<[u8; 3]>()) {
        let hex = |[r, g, b]: [u8; 3]| format!("#{r:02X}{g:02X}{b:02X}");
        let part = |color: [u8; 3]| color.map(|part| f64::from(part) / 255.0);
        // All of them in one picture, because each takes a while to set up.
        let layers: Vec<_> = Blend::ALL
            .iter()
            .zip(0_u8..)
            .map(|(blend, at)| {
                let layer = rect(f64::from(at) * 5.0, 0.0, 5.0, 100.0, &hex(top));
                with(layer, "blend", json!(blend.word()))
            })
            .collect();
        let mut all = vec![rect(0.0, 0.0, 100.0, 100.0, &hex(under))];
        all.extend(layers);
        let photo = photo(&all);
        for (at, blend) in Blend::ALL.iter().enumerate() {
            let [r, g, b, _] = photo.at(at * 5 + 2, 50);
            let wanted = mixed(*blend, part(top), part(under)).map(|part| part * 255.0);
            for (got, wanted) in [r, g, b].into_iter().zip(wanted) {
                prop_assert!(
                    (f64::from(got) - wanted).abs() < 3.5,
                    "{} of {} on {}: {:?} instead of {wanted:?}",
                    blend.word(), hex(top), hex(under), [r, g, b]
                );
            }
        }
    }
}

#[test]
fn a_blend_reaches_through_groups_that_do_nothing() {
    let photo = photo(&[
        rect(0.0, 0.0, 100.0, 100.0, "#FF0000"),
        json!({"type": "frame", "w": 100, "h": 100, "children": [
            with(rect(0.0, 0.0, 50.0, 100.0, "#00FF00"), "blend", json!("multiply")),
        ]}),
        json!({"type": "frame", "x": 50, "w": 50, "h": 100, "opacity": 0.999, "children": [
            with(rect(0.0, 0.0, 50.0, 100.0, "#00FF00"), "blend", json!("multiply")),
        ]}),
    ]);
    assert!(photo.is((25, 50), "#000000"));
    assert!(photo.is((75, 50), "#00FF00"), "a faded group is on its own");
}

#[test]
fn how_far_a_layer_reaches_counts_everything_it_draws() {
    let nodes = stage(&[json!({
        "type": "frame", "x": 50, "y": 50, "w": 100, "h": 100, "children": [
            {"type": "rect", "x": 90, "y": 10, "w": 40, "h": 20, "fill": "#000000",
             "effects": [{"effect": "shadow", "x": 10, "y": 0, "blur": 20, "spread": 5, "color": "#000000"}]},
        ],
    })]);
    let mut artist = Artist::new(&Stock::default());
    let reach = artist.reach(&nodes[0]);
    assert!(
        (reach.x - 50.0).abs() < 0.01 && (reach.y - 25.0).abs() < 0.01,
        "{reach:?}"
    );
    assert!((reach.right() - 225.0).abs() < 0.01, "{reach:?}");
    assert!((reach.bottom() - 150.0).abs() < 0.01, "{reach:?}");
}

#[test]
fn a_curve_reaches_as_far_as_it_goes() {
    // The points that bend it are at 20.
    let curve = json!({"type": "path", "d": "M0 0 C10 20 30 20 40 0", "x": 10, "fill": "#000000"});
    let nodes = stage(&[curve]);
    let reach = Artist::new(&Stock::default()).reach(&nodes[0]);
    assert!((reach.h - 15.0).abs() < 0.01, "{reach:?}");
    assert!((reach.x - 10.0).abs() < 0.01 && (reach.w - 40.0).abs() < 0.01);
}

#[test]
fn only_pictures_can_be_shown() {
    let drawing = "<svg xmlns='http://www.w3.org/2000/svg' width='10' height='5'/>";
    let picture = Asset::text("a.svg", "image/svg+xml", drawing);
    let words = Asset::text("notes", "image/png", "Not a picture");
    let gone = Asset {
        data: AssetData::File("nowhere.png".into()),
        ..Asset::text("b.svg", "image/svg+xml", "")
    };
    let mut artist = Artist::new(&Stock::default());
    let can = [picture, words, gone].map(|asset| artist.can_show(&asset, &Look::default()));
    assert_eq!(can, [true, false, false]);
}

#[test]
fn text_that_leans_out_of_its_box_counts_too() {
    let nodes = stage(&[
        json!({"type": "text", "text": "fj", "italic": true, "size": 80,
        "lineHeight": 0.5}),
    ]);
    let mut artist = Artist::new(&Stock::default());
    let reach = artist.reach(&nodes[0]);
    let own = nodes[0].rect;
    assert!(reach.h > own.h + 5.0, "{reach:?} in {own:?}");
}

#[test]
fn a_layer_out_of_sight_changes_nothing() {
    let layers = [
        rect(-500.0, 0.0, 100.0, 100.0, "#FF0000"),
        json!({"type": "frame", "x": 400, "w": 50, "h": 50, "clip": true, "fill": "#FF0000",
            "children": [rect(-390.0, 0.0, 100.0, 100.0, "#FF0000")]}),
    ];
    let photo = photo(&layers);
    assert!(photo.is((50, 50), "#FFFFFF"));
}
