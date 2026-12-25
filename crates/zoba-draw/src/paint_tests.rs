//
//  Zoba
//  paint_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for fills.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use serde_json::{Value as Json, json};
use zoba_file::Asset;

use crate::testing::{Photo, photo, photo_of};

/// A 100 by 100 box with a fill.
fn filled(fill: &Json) -> Photo {
    photo(&[json!({"type": "rect", "w": 100, "h": 100, "fill": fill})])
}

/// A picture of four squares: red and green, then blue and nothing.
fn squares() -> Asset {
    let svg = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 20 20'>\
        <path fill='#f00' d='M0 0h10v10H0z'/><path fill='#0f0' d='M10 0h10v10H10z'/>\
        <path fill='#00f' d='M0 10h10v10H0z'/></svg>";
    Asset::text("squares.svg", "image/svg+xml", svg)
}

/// The top of a page, filled with a picture.
fn pictured(asset: &Asset, h: i32, more: &Json) -> Photo {
    let mut fill = json!({"paint": "image", "asset": asset.id.as_str()});
    for (key, value) in more.as_object().unwrap() {
        fill[key] = value.clone();
    }
    let layer = json!({"type": "rect", "w": 100, "h": h, "fill": fill});
    photo_of(std::slice::from_ref(asset), &[layer])
}

#[test]
fn a_straight_gradient_goes_from_one_colour_to_the_next() {
    let photo = filled(&json!("linear-gradient(90deg, #FF0000, #0000FF)"));
    assert!(photo.is((0, 50), "#FE0001") && photo.is((99, 50), "#0100FE"));
    assert!(photo.is((50, 10), "#7F0080") && photo.is((50, 90), "#7F0080"));
    let photo = filled(&json!("linear-gradient(#FF0000 20%, #0000FF 20%)"));
    assert!(photo.is((50, 19), "#FF0000") && photo.is((50, 20), "#0000FF"));
}

#[test]
fn a_colour_that_fades_away_does_not_go_grey() {
    let photo = filled(&json!("linear-gradient(90deg, #FF0000, #00000000)"));
    let [r, g, b, _] = photo.at(50, 50);
    assert!(r > 250 && g.abs_diff(b) < 3, "still red: {r} {g} {b}");
}

#[test]
fn a_round_gradient_starts_in_the_middle() {
    let photo = filled(&json!(
        "radial-gradient(circle at 50% 50%, #FF0000, #0000FF 100%)"
    ));
    assert!(photo.is((50, 50), "#FD0002"));
    // As in CSS, it ends at the farthest corner.
    assert!(photo.is((0, 0), "#0200FD"), "{:?}", photo.at(0, 0));
    let sides = [(25, 50), (75, 50), (50, 25), (50, 75)].map(|(x, y)| photo.at(x, y)[0]);
    assert!(
        sides.iter().all(|red| red.abs_diff(sides[0]) < 5),
        "{sides:?}"
    );
}

#[test]
fn an_angular_gradient_starts_at_the_top_and_goes_clockwise() {
    let photo = filled(&json!(
        "conic-gradient(#FF0000 25%, #00FF00 25% 50%, #0000FF 50% 75%, #000000 75%)"
    ));
    assert!(photo.is((75, 25), "#FF0000") && photo.is((75, 75), "#00FF00"));
    assert!(photo.is((25, 75), "#0000FF") && photo.is((25, 25), "#000000"));
}

/// A box four times as wide as it is tall, with a fill.
fn wide(fill: &Json) -> Photo {
    photo(&[json!({"type": "rect", "w": 100, "h": 25, "fill": fill})])
}

#[test]
fn a_gradient_can_stretch_with_its_box() {
    let line = |stretch: bool| {
        json!({"paint": "linear", "from": [0, 1], "to": [1, 0], "stretch": stretch,
            "stops": [["#FF0000", 0.5], ["#0000FF", 0.5]]})
    };
    // How far the red reaches along the top and the bottom.
    let reach =
        |photo: &Photo| [1, 23].map(|y| (0..100).filter(|x| photo.at(*x, y)[0] > 127).count());
    // Worked out on a square, the middle runs from one corner to the other.
    let [top, bottom] = reach(&wide(&line(true)));
    assert!(
        (3..9).contains(&top) && (91..97).contains(&bottom),
        "{top} {bottom}"
    );
    // Otherwise it is square to the line between the ends.
    let [top, bottom] = reach(&wide(&line(false)));
    assert!(
        (45..50).contains(&top) && (51..56).contains(&bottom),
        "{top} {bottom}"
    );
    // A line has no height to stretch over, and is still drawn.
    let rule = photo(&[
        json!({"type": "path", "y": 50, "w": 100, "h": 0, "d": "M0 0H100",
        "stroke": {"paint": line(true), "width": 10, "align": "center"}}),
    ]);
    assert!(!rule.is((50, 50), "#FFFFFF"));
}

#[test]
fn rings_can_stretch_with_their_box_too() {
    let reach = |stretch: bool| {
        let photo = wide(
            &json!({"paint": "radial", "at": [0.5, 0.5], "size": [1, 0.5], "angle": 90, "stretch": stretch,
                "stops": [["#FF0000", 0.99], ["#0000FF", 1]]}),
        );
        let across = (50..100).filter(|x| photo.at(*x, 12)[0] > 127).count();
        let down = (13..25).filter(|y| photo.at(50, *y)[0] > 127).count();
        (across, down)
    };
    // A quarter turn swaps the ring's width and height before it is stretched.
    let (across, down) = reach(true);
    assert!(across.abs_diff(25) < 2 && down >= 11, "{across} {down}");
    // Or turns the ring as it is.
    let (across, down) = reach(false);
    assert!(across.abs_diff(6) < 2 && down == 12, "{across} {down}");
}

#[test]
fn an_angular_gradient_can_go_round_an_oval() {
    let fill = |more: Json| {
        let mut fill = json!({"paint": "angular", "at": [0.5, 0.5],
            "stops": [["#FF0000", 0.125], ["#0000FF", 0.125]]});
        for (key, value) in more.as_object().unwrap() {
            fill[key] = value.clone();
        }
        wide(&fill)
    };
    // An eighth of a circle is halfway between up and right.
    let circle = fill(json!({}));
    assert!(circle.is((56, 3), "#FF0000") && circle.is((63, 3), "#0000FF"));
    // An eighth of an oval as wide as the box points at its corner.
    for more in [json!({"size": [1, 1]}), json!({"stretch": true})] {
        let oval = fill(more);
        assert!(oval.is((80, 3), "#FF0000") && oval.is((93, 3), "#0000FF"));
    }
}

#[test]
fn a_gradient_without_room_is_its_last_colour() {
    let flat = json!({"paint": "linear", "from": [0.5, 0.5], "to": [0.5, 0.5],
        "stops": [["#FF0000", 0], ["#0000FF", 1]]});
    assert!(filled(&flat).is((50, 50), "#0000FF"));
    let point = json!({"paint": "radial", "at": [0.5, 0.5], "size": [0, 0],
        "stops": [["#FF0000", 0], ["#0000FF", 1]]});
    assert!(filled(&point).is((50, 50), "#0000FF"));
}

#[test]
fn fills_lie_on_top_of_each_other() {
    let photo = filled(&json!(["#FF0000", {"paint": "solid", "color": "#0000FF", "opacity": 0.5}]));
    assert!(photo.is((50, 50), "#7F0080"));
    let photo = filled(&json!(["#FF0000", {"paint": "solid", "color": "#0000FF", "opacity": 0}]));
    assert!(photo.is((50, 50), "#FF0000"));
}

#[test]
fn a_picture_covers_its_box_or_fits_inside_it() {
    let wide = |fit: &str| pictured(&squares(), 50, &json!({"fit": fit}));
    let cover = wide("cover");
    assert!(cover.is((20, 15), "#FF0000") && cover.is((80, 15), "#00FF00"));
    assert!(cover.is((20, 35), "#0000FF") && cover.is((80, 35), "#FFFFFF"));
    let contain = wide("contain");
    assert!(contain.is((10, 15), "#FFFFFF"), "nothing at the sides");
    assert!(contain.is((35, 10), "#FF0000") && contain.is((65, 10), "#00FF00"));
    let stretch = wide("stretch");
    assert!(stretch.is((2, 2), "#FF0000") && stretch.is((97, 2), "#00FF00"));
}

#[test]
fn a_picture_can_repeat() {
    let svg = "<svg xmlns='http://www.w3.org/2000/svg' width='2048' height='2048'>\
        <path fill='red' d='M0 0h1024v2048H0z'/></svg>";
    let svg = Asset::text("half.svg", "image/svg+xml", svg);
    let photo = pictured(&svg, 100, &json!({"fit": "tile"}));
    assert!(
        photo.is((50, 50), "#FF0000"),
        "tiles are as large as the picture"
    );
    // A small one stays small, and its lines are sharp.
    let lines = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 20'>\
        <path fill='red' d='M0 0h1v20H0z'/></svg>";
    let lines = Asset::text("lines.svg", "image/svg+xml", lines);
    let photo = pictured(&lines, 100, &json!({"fit": "tile"}));
    for at in 0..10 {
        assert!(photo.is((at * 10, 7), "#FF0000"), "{at}");
        assert!(photo.is((at * 10 + 1, 7), "#FFFFFF"), "{at}");
        assert!(photo.is((at * 10 + 9, 53), "#FFFFFF"), "{at}");
    }
    let half = json!({"fit": "tile", "crop": [0, 0, 0.5, 1]});
    let photo = pictured(&lines, 100, &half);
    assert!(photo.is((5, 7), "#FF0000") && photo.is((95, 7), "#FF0000"));
}

#[test]
fn a_part_of_a_picture_can_be_used() {
    for fit in ["cover", "contain", "stretch"] {
        let part = json!({"fit": fit, "crop": [0.5, 0, 1, 0.5]});
        let photo = pictured(&squares(), 100, &part);
        for at in [(3, 3), (50, 50), (96, 96)] {
            assert!(photo.is(at, "#00FF00"), "{fit} {at:?}");
        }
    }
}

#[test]
fn a_picture_that_is_broken_shows_a_quiet_pattern() {
    let broken = Asset::picture("broken.png", "image/png", (1, 1), *b"hello");
    let photo = pictured(&broken, 100, &json!({}));
    assert!(photo.across(50).len() > 4);
    assert!((0..100).all(|x| photo.dark(x, 50) < 50));
}

#[test]
fn a_shadow_under_a_picture_follows_its_holes() {
    let picture = squares();
    let shaded = |fill: &Json| {
        photo_of(
            std::slice::from_ref(&picture),
            &[
                json!({"type": "rect", "x": 10, "y": 10, "w": 40, "h": 40, "fill": fill,
            "effects": [{"effect": "shadow", "x": 40, "y": 40, "blur": 0, "color": "#000000"}]}),
            ],
        )
    };
    let photo = shaded(&json!({"paint": "image", "asset": picture.id.as_str()}));
    assert!(photo.dark(55, 55) == 255 && photo.dark(85, 85) == 0);
    let photo = shaded(&json!("linear-gradient(#FF0000, #0000FF)"));
    assert!(photo.dark(55, 55) == 255 && photo.dark(85, 85) == 255);
    let photo = shaded(&json!("conic-gradient(#FF0000, #0000FF)"));
    assert!(photo.dark(85, 85) == 255);
}
