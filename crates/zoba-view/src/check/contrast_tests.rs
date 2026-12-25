//
//  Zoba
//  contrast_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for whether words stand out.

use proptest::prelude::*;
use serde_json::{Value as Json, json};
use zoba_doc::testing::design_with;
use zoba_file::{Asset, JsonMap};

use super::*;
use crate::{
    Views,
    testing::{studio, wrong},
};

fn on(fill: &Json, words: &Json) -> Vec<String> {
    let mut text = json!({"id": "aaaaaaa2", "type": "text", "name": "Label", "x": 10, "y": 10,
                          "text": "Due on Friday", "size": 14});
    text.as_object_mut()
        .unwrap()
        .extend(words.as_object().unwrap().clone());
    wrong(&[
        json!({"id": "aaaaaaa1", "type": "frame", "name": "Card", "w": 300, "h": 120,
                   "fill": fill, "children": [text]}),
    ])
}

#[test]
fn grey_on_white_is_found_with_a_colour_that_would_do() {
    let found = on(&json!("#FFFFFF"), &json!({"fill": "#AAAAAA"}));
    assert_eq!(
        found,
        [
            "\"Label\" (`aaaaaaa2`): its words are #AAAAAA on #FFFFFF, a contrast of 2.3. 4.5 is easy \
          to read, which #767676 has"
        ]
    );
    assert!(on(&json!("#FFFFFF"), &json!({"fill": "#666666"})).is_empty());
}

#[test]
fn big_letters_need_less() {
    let grey = |size: f64, weight: u32| {
        on(
            &json!("#FFFFFF"),
            &json!({"fill": "#8A8A8A", "size": size, "weight": weight}),
        )
    };
    assert_eq!(grey(18.0, 400).len(), 1);
    assert!(grey(24.0, 400).is_empty());
    assert!(grey(19.0, 700).is_empty());
    // Very big ones may be there for how they look, but not if they are lost.
    let faint = |color: &str| {
        let words = json!({"fill": color, "size": 70, "text": "Due"});
        on(&json!("#FFFFFF"), &words)
    };
    assert!(faint("#E8E8E8").is_empty());
    assert_eq!(faint("#FDFDFD").len(), 1);
}

#[test]
fn words_that_run_out_of_a_card_are_too_long_and_not_too_pale() {
    let found = |words: &str, ink: &str| {
        wrong(&[json!({
            "id": "aaaaaaa0", "type": "frame", "name": "Home", "w": 300, "h": 200,
            "fill": "#93B5A3", "clip": true, "children": [{
                "id": "aaaaaaa1", "type": "frame", "name": "Card", "x": 20, "y": 20, "w": 160,
                "layout": "row", "padding": 12, "fill": "#1E4B3C", "children": [{
                    "id": "aaaaaaa2", "type": "text", "name": "Total", "text": words, "size": 20,
                    "lines": 1, "w": "hug", "fill": ink,
                }],
            }],
        })])
    };
    let long = "A very long amount that does not fit";
    let all = found(long, "#FFFFFF");
    assert_eq!(all.len(), 1, "{all:?}");
    assert!(all[0].starts_with("\"Card\""), "{all:?}");
    assert!(all[0].ends_with("It sticks out on the right"), "{all:?}");
    // The part that is in the card can still be too pale.
    let pale = found(long, "#2E5D4D");
    assert_eq!(pale.len(), 2, "{pale:?}");
    assert!(
        pale.iter().any(|one| one.contains("#2E5D4D on #1E4B3C")),
        "{pale:?}"
    );
    assert!(found("R849", "#FFFFFF").is_empty());
}

#[test]
fn how_solid_the_layers_are_counts() {
    let half = on(
        &json!("#FFFFFF"),
        &json!({"fill": "#000000", "opacity": 0.4}),
    );
    assert_eq!(half.len(), 1, "{half:?}");
    assert!(half[0].contains("#999999"), "{half:?}");
}

#[test]
fn a_gradient_is_only_too_light_in_places() {
    let fade = json!({"paint": "linear", "angle": 90, "stops": [["#17231F", 0], ["#FFFFFF", 0.4]]});
    let found = on(
        &fade,
        &json!({"fill": "#FFFFFF", "text": "Due on Friday the second"}),
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("in places"), "{found:?}");
}

/// White words on a card, with a picture beside them and maybe under them.
fn over(picture: &Asset, keys: &Json) -> Vec<String> {
    let paint = json!({"paint": "image", "asset": picture.id.as_str(), "fit": "stretch"});
    let mut shot = json!({"id": "aaaaaaa2", "type": "rect", "y": 60, "w": 300, "h": 60});
    let own = shot.as_object_mut().unwrap();
    own.extend(keys.as_object().unwrap().clone());
    if let Some(stroke) = own.get_mut("stroke") {
        stroke["paint"] = paint;
    } else {
        own.insert("fill".to_owned(), paint);
    }
    let words = |id: &str, y: f64, ink: &str| json!({"id": id, "type": "text", "name": id, "x": 10, "y": y, "text": "Due", "fill": ink});
    let doc = design_with(
        std::slice::from_ref(picture),
        &[json!({
            "id": "aaaaaaa1", "type": "frame", "w": 300, "h": 120, "fill": "#F2F2F2",
            "children": [shot, words("above001", 10.0, "#EEEEEE"), words("over0001", 80.0, "#FFFFFF")],
        })],
    );
    let view = Views::new(&studio()).of(&doc);
    let tops = view
        .doc()
        .children(&zoba_doc::testing::path(zoba_doc::testing::PAGE));
    let found = view.check(tops, &Look::default());
    found.iter().map(ToString::to_string).collect()
}

#[test]
fn words_over_a_picture_that_is_still_to_come_arent_judged() {
    let svg = "<svg xmlns='http://www.w3.org/2000/svg' width='30' height='20'>\
               <path fill='#EFEFEF' d='M0 0h30v20H0z'/></svg>";
    let there = Asset::from_picture("bread.svg", svg.as_bytes().to_vec()).unwrap();
    let wish = JsonMap::from_iter([(Asset::WISH.to_owned(), json!({"photo": "bread"}))]);
    let to_come = Asset {
        extra: Some(wish.into()),
        ..there.clone()
    };
    let is_about = |found: &[String], name: &str| found.iter().any(|own| own.contains(name));
    let known = over(&there, &json!({}));
    assert!(
        is_about(&known, "over0001") && is_about(&known, "above001"),
        "{known:?}"
    );
    // What isn't over it is judged as ever.
    let unknown = over(&to_come, &json!({}));
    assert!(!is_about(&unknown, "over0001"), "{unknown:?}");
    assert!(is_about(&unknown, "above001"), "{unknown:?}");
    // It may be under something that hides it, or nearly.
    let faint = over(&to_come, &json!({"opacity": 0.01}));
    assert!(is_about(&faint, "over0001"), "{faint:?}");
    let thick = json!({"stroke": {"width": 60, "align": "inside"}});
    let border = over(&to_come, &thick);
    assert!(!is_about(&border, "over0001"), "{border:?}");
    assert!(is_about(&over(&there, &thick), "over0001"));
}

#[test]
fn what_is_changed_or_covered_is_not_judged() {
    let scrim = |fill: &str| {
        wrong(&[json!({
            "id": "aaaaaaa1", "type": "frame", "w": 300, "h": 120, "fill": "#FFFFFF", "children": [
                {"id": "aaaaaaa2", "type": "text", "x": 10, "y": 10, "text": "Due", "fill": "#AAAAAA"},
                {"id": "aaaaaaa3", "type": "frame", "w": 300, "h": 120, "fill": fill, "children": [
                    {"id": "aaaaaaa4", "type": "text", "x": 10, "y": 60, "text": "Pay it?",
                     "fill": "#FFFFFF"}]},
            ],
        })])
    };
    // Behind a dialog, and behind the shade around one.
    assert!(scrim("#17231F").is_empty());
    assert!(scrim("#000000C8").is_empty());
}

#[test]
fn colours_that_are_nearly_the_same_are_told_together() {
    let row = |id: &str, text: &str, y: f64, fill: &str| {
        json!({"id": id, "type": "frame", "y": y, "w": 300, "h": 40, "fill": fill, "children": [
            {"id": text, "type": "text", "name": "Label", "x": 10, "y": 10, "text": "Due",
             "fill": "#AAAAAA"}]})
    };
    let found = wrong(&[
        json!({"id": "aaaaaaa1", "type": "frame", "w": 300, "h": 120, "children": [
            row("aaaaaaa2", "aaaaaab2", 0.0, "#FFFFFF"),
            row("aaaaaaa3", "aaaaaab3", 40.0, "#F6F6F4"),
            row("aaaaaaa4", "aaaaaab4", 80.0, "#17231F"),
        ]}),
    ]);
    assert_eq!(found.len(), 1, "{found:?}");
    // The worst of them stands for all.
    assert!(
        found[0].contains("(`aaaaaab2`) and \"Label\" (`aaaaaab3`)"),
        "{found:?}"
    );
    assert!(found[0].contains("on #F6F6F4"), "{found:?}");
}

fn color() -> impl Strategy<Value = Color> {
    (any::<u8>(), any::<u8>(), any::<u8>()).prop_map(|(r, g, b)| Color::rgb(r, g, b))
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 256,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0x20C5),
        ..ProptestConfig::default()
    })]

    /// The colour that is offered always does, and one that does already is
    /// left as it is.
    #[test]
    fn a_better_colour_is_good_enough(ink in color(), ground in color(), big in any::<bool>()) {
        let needs = if big { BIG } else { SMALL };
        let better = better(ink, ground, needs);
        prop_assert!(better.contrast(ground) >= needs, "{better} on {ground}");
        if ink.contrast(ground) >= needs + 0.02 {
            prop_assert_eq!(better, ink);
        }
    }
}
