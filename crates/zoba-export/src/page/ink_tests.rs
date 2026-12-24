//
//  Zoba
//  ink_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for paint as a style sheet has it.

use proptest::prelude::*;
use serde_json::{Value as Json, json};

use super::*;
use crate::{
    Kind,
    testing::{Site, home, it, look_at, red, themed},
};

const PLACE: &str = "position: absolute; top: 0; left: 0; width: 80px; height: 40px";

/// What is said about a box with these fills, without its size and place.
fn filled(fill: &Json) -> String {
    let said = it(&json!({}), &json!({"fill": fill}));
    let said = said.strip_prefix(PLACE).unwrap();
    said.trim_start_matches("; ").to_owned()
}

fn gradient(from: [f32; 2], to: [f32; 2]) -> Json {
    json!({"paint": "linear", "from": from, "to": to, "stops": [["#FF0000", 0], ["#0000FF", 1]]})
}

/// Layers that need the red picture, in a frame.
fn pictured(layers: &[Json]) -> Site {
    Site::with(&[red()], &[home(&json!({}), layers)])
}

#[test]
fn colours_lie_over_each_other() {
    let half = json!({"paint": "solid", "color": "#00FF00", "opacity": 0.5});
    let fills = [
        (json!("#FF000080"), "background: #FF000080"),
        (json!([half]), "background: #00FF0080"),
        (
            json!(["#FF0000", half]),
            "background: linear-gradient(#00FF0080, #00FF0080), #FF0000",
        ),
        // Nobody sees what is under something solid.
        (json!([half, "#FF0000"]), "background: #FF0000"),
        (json!("#FF000000"), ""),
        (
            json!([{"paint": "solid", "color": "#FF0000", "opacity": 0}]),
            "",
        ),
        (
            json!(["#FF0000", {"paint": "solid", "color": "#00FF00", "hidden": true}]),
            "background: #FF0000",
        ),
    ];
    for (fill, said) in fills {
        assert_eq!(filled(&fill), said);
    }
}

#[test]
fn gradients_go_where_they_go() {
    let stops = "#FF0000, #0000FF";
    let ways = [
        (gradient([0.5, 0.0], [0.5, 1.0]), format!("180deg, {stops}")),
        (gradient([0.0, 0.5], [1.0, 0.5]), format!("90deg, {stops}")),
        (gradient([0.5, 1.0], [0.5, 0.0]), format!("0deg, {stops}")),
        (
            gradient([0.0, 0.0], [1.0, 1.0]),
            format!("116.565deg, {stops}"),
        ),
        // One that is stretched has the corners in the same colour.
        (
            json!({"stretch": true, "paint": "linear", "from": [0, 0], "to": [1, 1],
            "stops": [["#FF0000", 0], ["#0000FF", 1]]}),
            format!("153.435deg, {stops}"),
        ),
        (
            json!({"paint": "linear", "from": [0, 0.5], "to": [0.5, 0.5],
            "stops": [["#0000FF", 1], ["#FF0000", 0], ["#00FF00", 0.25]]}),
            "90deg, #FF0000 0%, #00FF00 12.5%, #0000FF 50%".to_owned(),
        ),
    ];
    for (fill, said) in ways {
        assert_eq!(
            filled(&fill),
            format!("background: linear-gradient({said})")
        );
    }
    // One that goes nowhere is its last colour.
    assert_eq!(
        filled(&gradient([0.5, 0.5], [0.5, 0.5])),
        "background: #0000FF"
    );
    let one = json!({"paint": "linear", "from": [0, 0], "to": [1, 1], "stops": [["#FF0000", 0]]});
    assert_eq!(filled(&one), "background: #FF0000");
}

#[test]
fn rings_are_ovals_that_stand_straight() {
    let ring = |keys: Json| {
        let mut ring = json!({"paint": "radial", "at": [0.25, 0.5], "size": [1, 0.5],
            "stops": [["#FF0000", 0], ["#0000FF", 1]]});
        for (key, value) in keys.as_object().unwrap() {
            ring[key] = value.clone();
        }
        filled(&ring)
    };
    let said =
        |size: &str| format!("background: radial-gradient({size} at 25% 50%, #FF0000, #0000FF)");
    assert_eq!(ring(json!({})), said("50% 25%"));
    assert_eq!(ring(json!({"angle": 180})), said("50% 25%"));
    assert_eq!(ring(json!({"angle": 90})), said("10px 40px"));
    assert_eq!(ring(json!({"angle": 90, "stretch": true})), said("25% 50%"));
    // A circle is the same whichever way it is turned.
    assert_eq!(
        ring(json!({"size": [0.5, 1], "angle": 30})),
        said("25% 50%")
    );
    assert_eq!(ring(json!({"size": [0, 1]})), "background: #0000FF");
}

#[test]
fn colours_can_go_round() {
    let round = |keys: Json| {
        let mut round = json!({"paint": "angular", "at": [0.5, 0.5],
            "stops": [["#FF0000", 0], ["#0000FF", 0.5]]});
        for (key, value) in keys.as_object().unwrap() {
            round[key] = value.clone();
        }
        filled(&round)
    };
    let stops = "#FF0000 0%, #0000FF 50%";
    let plain = format!("background: conic-gradient(at 50% 50%, {stops})");
    assert_eq!(round(json!({})), plain);
    // In a box of 80 by 40 this is a circle.
    assert_eq!(round(json!({"size": [0.5, 1]})), plain);
    let turned = format!("background: conic-gradient(from 45deg at 50% 50%, {stops})");
    assert_eq!(round(json!({"angle": 45})), turned);
    let one = json!({"stops": [["#FF0000", 0]]});
    assert_eq!(round(one), "background: #FF0000");
}

#[test]
fn what_has_no_words_becomes_a_picture() {
    let turned = json!({"paint": "radial", "at": [0.5, 0.5], "size": [1, 0.5], "angle": 30,
        "stops": [["#FF0000", 0], ["#0000FF", 1]]});
    let oval = json!({"paint": "angular", "at": [0.5, 0.5], "size": [1, 1],
        "stops": [["#FF0000", 0], ["#0000FF", 1]]});
    let mesh = json!({"paint": "mesh", "columns": 2, "rows": 2,
        "colors": ["#FF0000", "#00FF00", "#0000FF", "#FFFF00"]});
    for fill in [turned, oval, mesh.clone()] {
        let layer = json!({"type": "rect", "name": "Sky", "w": 80, "h": 40, "fill": fill});
        let page = Site::of(&[home(&json!({}), &[layer])]);
        let own = "background: url(\"assets/sky.png\") center / 100% 100% no-repeat";
        assert_eq!(page.rule(".sky"), format!("{PLACE}; {own}"));
        let [picture] = &page.pictures[..] else {
            panic!("{:?}", page.pictures);
        };
        assert_eq!(picture.file, "sky.png");
        let size = Asset::from_picture("sky.png", picture.data.clone())
            .unwrap()
            .size;
        assert_eq!(size, Some((160, 80)));
    }
    // One that is huge doesn't get more pixels than anybody needs.
    let wide = json!({"type": "rect", "w": 9000, "h": 90, "fill": mesh});
    let page = Site::of(&[home(&json!({}), &[wide])]);
    let picture = page.pictures[0].clone();
    assert_eq!(picture.file, "picture.png");
    let size = Asset::from_picture("a.png", picture.data).unwrap().size;
    assert_eq!(size, Some((4096, 41)));
}

#[test]
fn coats_can_mix() {
    let mixed = |blend: &str| {
        let mut fill = gradient([0.5, 0.0], [0.5, 1.0]);
        fill["blend"] = json!(blend);
        fill
    };
    let down = "linear-gradient(180deg, #FF0000, #0000FF)";
    assert_eq!(
        filled(&json!(["#FFFFFF", mixed("multiply")])),
        format!("background: {down}, #FFFFFF; background-blend-mode: multiply")
    );
    let two = json!([gradient([0.5, 0.0], [0.5, 1.0]), mixed("soft-light")]);
    let said = format!("background: {down}, {down}; background-blend-mode: soft-light, normal");
    assert_eq!(filled(&two), said);
    assert_eq!(layered(Vec::new()), (String::new(), None));
}

#[test]
fn colours_can_follow_variables() {
    let said = |fill: Json| {
        let layers = [home(
            &json!({}),
            &[json!({"type": "rect", "name": "It", "w": 80, "h": 40,
            "fill": fill})],
        )];
        let vars = json!({"ink": "#17231F", "is-off": true});
        let page = Site::new(&look_at(&themed(&json!({}), &vars, &layers)), Kind::Html);
        page.rule(".it")
            .strip_prefix(PLACE)
            .unwrap()
            .trim_start_matches("; ")
            .to_owned()
    };
    assert_eq!(said(json!("$ink")), "background: var(--ink)");
    let faded = json!([{"paint": "solid", "color": "$ink", "opacity": 0.35}]);
    let mixed = "color-mix(in srgb, var(--ink) 35%, transparent)";
    assert_eq!(said(faded), format!("background: {mixed}"));
    let mut down = gradient([0.5, 0.0], [0.5, 1.0]);
    down["stops"] = json!([["$ink", 0], ["#FFFFFF", 1]]);
    let own = "background: linear-gradient(180deg, var(--ink), #FFFFFF)";
    assert_eq!(said(down.clone()), own);
    down["opacity"] = json!(0.35);
    let own = format!("background: linear-gradient(180deg, {mixed}, #FFFFFF59)");
    assert_eq!(said(down), own);
    // With a paint that may be hidden nobody knows which one is which.
    let off = json!(["$ink", {"paint": "solid", "color": "#FF0000", "hidden": "$is-off"}]);
    assert_eq!(said(off), "background: #17231F");
}

#[test]
fn a_photo_lies_in_its_box() {
    let name = red().id.to_string();
    let fits = [
        ("cover", "center / cover no-repeat"),
        ("contain", "center / contain no-repeat"),
        ("stretch", "center / 100% 100% no-repeat"),
        ("tile", ""),
    ];
    for (fit, place) in fits {
        let layer = json!({"type": "frame", "name": "It", "w": 80, "h": 40,
            "children": [{"type": "rect", "w": 5, "h": 5}],
            "fill": {"paint": "image", "asset": name, "fit": fit}});
        let page = pictured(&[layer]);
        let url = format!("background: url(\"assets/{name}.png\") {place}");
        assert_eq!(page.rule(".it"), format!("{PLACE}; {}", url.trim_end()));
        assert_eq!(page.pictures[0].file, format!("{name}.png"));
    }
}

#[test]
fn a_part_of_a_photo_is_a_file_of_its_own() {
    let name = red().id.to_string();
    let part = |crop: [f32; 4]| {
        json!({"type": "rect", "name": "It", "w": 80, "h": 40,
            "fill": {"paint": "image", "asset": name, "fit": "cover", "crop": crop}})
    };
    let half = part([0.0, 0.0, 0.5, 1.0]);
    let page = pictured(&[
        half.clone(),
        half,
        part([0.0, 0.0, 1.0, 0.5]),
        part([0.0, 0.0, 0.001, 1.0]),
    ]);
    let files = page.pictures.iter().map(|picture| picture.file.clone());
    let numbers = ["", "-2", "-3"].map(|number| format!("{name}-part{number}.png"));
    assert_eq!(files.collect::<Vec<_>>(), numbers);
    let sizes = page.pictures.iter().map(|picture| {
        let picture = Asset::from_picture("a.png", picture.data.clone());
        picture.unwrap().size.unwrap()
    });
    // However little is left of it, there is a picture.
    assert_eq!(sizes.collect::<Vec<_>>(), [(20, 20), (40, 10), (1, 20)]);
}

#[test]
fn pictures_that_are_not_there_are_squares() {
    let squares =
        "background: repeating-conic-gradient(#F5F5F2 0 25%, #DEDED9 0 50%) 0 0 / 16px 16px";
    let fill = json!({"paint": "image", "asset": "hero-9f2c41"});
    let layer = json!({"type": "rect", "name": "It", "w": 80, "h": 40, "fill": fill});
    let page = Site::of(&[home(&json!({}), &[layer])]);
    assert_eq!(page.rule(".it"), format!("{PLACE}; {squares}"));
    assert_eq!(
        page.notes,
        ["The picture `hero-9f2c41` isn't in the design, so there are only squares in its place"]
    );
    // A file that isn't a picture is never copied, whatever it says it is.
    let mut secret = Asset::text("Secret.txt", "image/png", "my password");
    secret.size = Some((40, 20));
    let name = secret.id.to_string();
    let child = json!({"type": "rect", "w": 5, "h": 5});
    for (children, crop) in [
        (json!([]), json!([0, 0, 1, 1])),
        (json!([]), json!([0, 0, 0.5, 1])),
        (json!([child]), json!([0, 0, 1, 1])),
    ] {
        let layer = json!({"type": "frame", "name": "It", "w": 80, "h": 40, "children": children,
            "fill": {"paint": "image", "asset": name, "crop": crop}});
        let page = Site::with(std::slice::from_ref(&secret), &[home(&json!({}), &[layer])]);
        assert_eq!(page.rule(".it"), format!("{PLACE}; {squares}"));
        assert_eq!(page.pictures, []);
        let note =
            format!("The picture `{name}` can't be read, so there are only squares in its place");
        assert_eq!(page.notes, [note]);
    }
}

#[test]
fn files_end_in_a_word() {
    let endings = [
        ("image/png", "png"),
        ("image/jpeg", "jpg"),
        ("image/webp", "webp"),
        ("image/svg+xml", "svg"),
        ("image/x-icon", "ico"),
        ("image/../../evil", "png"),
        ("image/", "png"),
        ("text/plain", "png"),
    ];
    for (mime, end) in endings {
        assert_eq!(ending(mime), end, "{mime}");
    }
}

/// How far along a gradient is at a point of a box, by a style sheet.
fn along(way: &Way, (w, h): (f64, f64), (x, y): (f64, f64)) -> f64 {
    let (sin, cos) = way.angle.to_radians().sin_cos();
    let length = (w * sin).abs() + (h * cos).abs();
    let place = (x - w / 2.0).mul_add(sin, -(y - h / 2.0) * cos) / length + 0.5;
    (place - way.from) / (way.to - way.from)
}

proptest! {
    #![proptest_config(zoba_file::testing::config(256))]

    /// Every point of a box has the colour in a browser that it has here.
    #[test]
    fn gradients_are_the_same_everywhere(
        ends in proptest::array::uniform4(-1.0..2.0f32),
        size in (1.0..500.0f64, 1.0..500.0f64),
        at in (0.0..1.0f64, 0.0..1.0f64),
        stretch in any::<bool>(),
    ) {
        let [x, y, right, bottom] = ends;
        prop_assume!((right - x).hypot(bottom - y) > 0.05);
        let way = linear([[x, y], [right, bottom]], stretch, size).unwrap();
        // Across the box as it is, or as it was before it was stretched.
        let (w, h) = if stretch { (1.0, 1.0) } else { size };
        let [x, y, right, bottom] = ends.map(f64::from);
        let (across, down) = ((right - x) * w, (bottom - y) * h);
        let own = ((at.0 - x) * w).mul_add(across, (at.1 - y) * h * down)
            / across.mul_add(across, down * down);
        let there = along(&way, size, (at.0 * size.0, at.1 * size.1));
        prop_assert!((own - there).abs() < 1e-6, "{own} here and {there} there");
    }

    /// Places that are left out are the ones a browser fills in.
    #[test]
    fn even_colours_need_no_places(count in 1..9_usize) {
        #[expect(clippy::cast_precision_loss, reason = "there are only a few")]
        let place = |at: usize| at as f64 / (count - 1).max(1) as f64;
        let stops: Vec<_> = (0..count).map(|at| (format!("#{at}"), place(at))).collect();
        let names: Vec<_> = stops.iter().map(|(name, _)| name.clone()).collect();
        prop_assert_eq!(listed(stops.clone(), percent), names.join(", "));
        let mut moved = stops;
        moved[count - 1].1 = 0.9;
        prop_assert!(listed(moved, percent).ends_with(" 90%"));
    }
}
