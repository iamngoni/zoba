//
//  Zoba
//  paint_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for fills, borders and effects.

use proptest::prelude::*;
use serde_json::json;

use super::*;
use crate::testing::{config, paint};

fn error<T: std::fmt::Debug>(result: Result<T, Expected>) -> String {
    result.unwrap_err().to_string()
}

#[test]
fn reads_every_paint_in_the_contract() {
    for paint in [
        json!("#2F9E80"),
        json!("$accent"),
        json!({"paint": "linear", "from": [0, 0], "to": [0, 1], "stops": [["#2F9E80", 0], ["$ink", 1]]}),
        json!({"paint": "radial", "at": [0.5, 0.5], "size": [1, 1], "stops": [["#FFFFFF", 0], ["#FFFFFF00", 1]]}),
        json!({"paint": "radial", "at": [0.5, 0.5], "size": [1, 2], "angle": 30, "stops": [["#FFFFFF", 0]]}),
        json!({"paint": "angular", "at": [0.5, 0.5], "angle": 0, "stops": [["#2F9E80", 0], ["#D3B04A", 1]]}),
        json!({"paint": "mesh", "columns": 2, "rows": 2, "colors": ["#2F9E80", "#DFF2EC", "#17231F", "#D3B04A"]}),
        json!({"paint": "mesh", "columns": 2, "rows": 2, "colors": ["#2F9E80", "#DFF2EC", "#17231F", "#D3B04A"], "points": [[0, 0], {"at": [1, 0], "left": [-0.2, 0.1]}, [0, 1], [1, 1]]}),
        json!({"paint": "image", "asset": "hero-9f2c41", "fit": "contain", "crop": [0, 0, 1, 0.5]}),
        json!({"paint": "shader", "asset": "grain-71bc02", "inputs": {"size": 4}}),
        json!({"paint": "solid", "color": "#2F9E80", "opacity": 0.5, "blend": "multiply", "hidden": true}),
    ] {
        assert_eq!(Paint::from_json(&paint).unwrap().to_json(), paint);
    }
}

#[test]
fn leaves_out_what_goes_without_saying() {
    let long = json!({"paint": "solid", "color": "#2f9e80", "opacity": 1, "blend": "normal", "hidden": false});
    assert_eq!(Paint::from_json(&long).unwrap().to_json(), json!("#2F9E80"));
    let image = json!({"paint": "image", "asset": "a", "fit": "cover", "crop": [0, 0, 1, 1]});
    assert_eq!(
        Paint::from_json(&image).unwrap().to_json(),
        json!({"paint": "image", "asset": "a"})
    );
    assert_eq!(
        Paints::from_json(&json!(["#FFFFFF"])).unwrap().to_json(),
        json!("#FFFFFF")
    );
    assert_eq!(Paints::from_json(&json!([])).unwrap().to_json(), json!([]));
    let bare = json!({"paint": "linear", "stops": [["#FFFFFF", 0]]});
    assert_eq!(
        Paint::from_json(&bare).unwrap().to_json(),
        json!({"paint": "linear", "from": [0, 0], "to": [0, 1], "stops": [["#FFFFFF", 0]]})
    );
}

#[test]
fn explains_what_is_wrong_with_a_paint() {
    for (paint, says) in [
        (json!(3), "expected a colour"),
        (json!({}), "`paint`: solid, linear"),
        (json!({"paint": "plaid"}), "`paint`: expected solid, linear"),
        (json!({"paint": "solid"}), "`color`: expected a colour"),
        (
            json!({"paint": "solid", "colour": "#FFF"}),
            "only paint, color",
        ),
        (json!({"paint": "linear"}), "`stops`: expected a list"),
        (
            json!({"paint": "linear", "stops": []}),
            "`stops`: expected a list",
        ),
        (
            json!({"paint": "linear", "stops": [["#FFF"]]}),
            "`stops[0]`: expected a colour and a place",
        ),
        (
            json!({"paint": "linear", "stops": [["#FFF", "far"]]}),
            "`stops[0][1]`",
        ),
        (
            json!({"paint": "linear", "from": [0], "stops": [["#FFF", 0]]}),
            "`from`: expected two numbers",
        ),
        (
            json!({"paint": "image"}),
            "`asset`: expected a picture's asset ID",
        ),
        (
            json!({"paint": "image", "asset": "a", "crop": [0.5, 0, 0.5, 1]}),
            "`crop`: expected left, top",
        ),
        (
            json!({"paint": "shader"}),
            "`asset`: expected a shader's asset ID",
        ),
        (
            json!({"paint": "shader", "asset": "a b"}),
            "`asset`: expected an asset's ID",
        ),
        (
            json!({"paint": "shader", "asset": "a", "inputs": {"x": null}}),
            "`inputs.x`: expected a number",
        ),
        (
            json!({"paint": "mesh", "colors": ["#FFF"]}),
            "`colors`: expected 4 colours",
        ),
        (
            json!({"paint": "mesh", "columns": 40, "colors": []}),
            "`columns`: expected a whole number from 2 to 16",
        ),
        (
            json!({"paint": "mesh", "colors": ["#FFF", "#FFF", "#FFF", "#FFF"], "points": [[0, 0]]}),
            "`points`: expected 4 points",
        ),
        (
            json!({"paint": "mesh", "colors": ["#FFF", "#FFF", "#FFF", "#FFF"], "points": [{"left": [0, 0]}]}),
            "`points[0].at`",
        ),
    ] {
        let said = error(Paint::from_json(&paint));
        assert!(said.contains(says), "{paint} said: {said}");
    }
}

#[test]
fn keeps_every_kind_of_input() {
    let inputs = json!({"count": 4, "on": true, "tone": "#2F9E80", "at": [0.5, 1], "ink": "$ink", "word": {"text": "$five"}, "price": "$1,840", "step": {"var": "4"}});
    let read = inputs_from_json(&inputs).unwrap();
    assert_eq!(read["price"], Input::Text("$1,840".into()));
    assert_eq!(read["word"], Input::Text("$five".into()));
    assert_eq!(read["ink"], Input::Var("ink".into()));
    assert_eq!(read["step"], Input::Var("4".into()));
    let mut written = inputs_to_json(&read);
    let mut wanted = inputs;
    written.sort_all_objects();
    wanted.sort_all_objects();
    assert_eq!(written, wanted);
    assert!(inputs_from_json(&json!({"a": {"text": "x", "y": 1}})).is_err());
}

#[test]
fn reads_borders() {
    let full = json!({"paint": "$line", "width": [1, 0, 0, 0], "align": "outside", "cap": "round", "join": "bevel", "dash": [4, 4]});
    assert_eq!(Stroke::from_json(&full).unwrap().to_json(), full);
    assert_eq!(
        Stroke::from_json(&json!("#17231F")).unwrap().to_json(),
        json!({"paint": "#17231F", "width": 1})
    );
    assert_eq!(
        Stroke::from_json(&json!({"paint": "#17231F", "dash": [0, 0]}))
            .unwrap()
            .dash,
        Vec::new()
    );
    assert!(error(Stroke::from_json(&json!({"width": 1}))).contains("a border such as"));
    assert!(error(Stroke::from_json(&json!(5))).contains("a border such as"));
    assert!(
        error(Stroke::from_json(&json!({"paint": "#FFF", "dash": [-1]}))).contains("`dash[0]`")
    );
    let two = json!([{"paint": "#17231F", "width": 1}, {"paint": "#FFFFFF", "width": 2}]);
    assert_eq!(
        Stroke::list_to_json(&Stroke::list_from_json(&two).unwrap()),
        two
    );
}

#[test]
fn reads_effects() {
    for effect in [
        json!({"effect": "shadow", "y": 4, "blur": 16, "color": "#0000001F"}),
        json!({"effect": "shadow", "x": 1, "y": 2, "blur": 3, "spread": -4, "color": "$shade", "inner": true, "blend": "multiply", "hidden": true}),
        json!({"effect": "blur", "radius": 4}),
        json!({"effect": "backdrop-blur", "radius": "$frost"}),
        json!({"effect": "glass", "refraction": 60, "depth": 20, "blur": 2.4, "tint": "#FFFFFF40"}),
        json!({"effect": "glass"}),
        json!({"effect": "shader", "asset": "ripple-00ff12", "inputs": {"size": 2}}),
        json!({"effect": "shader", "asset": "ripple-00ff12"}),
    ] {
        assert_eq!(Effect::from_json(&effect).unwrap().to_json(), effect);
    }
    assert!(error(Effect::from_json(&json!({"effect": "sparkle"}))).contains("shadow, blur"));
    assert!(error(Effect::from_json(&json!({"y": 4}))).contains("`effect`"));
    assert!(
        error(Effect::from_json(&json!({"effect": "blur", "blur": 4})))
            .contains("only effect, radius")
    );
    assert!(error(Effect::from_json(&json!({"effect": "shader"}))).contains("`asset`"));
    assert!(
        error(Effect::from_json(
            &json!({"effect": "shadow", "inner": "yes"})
        ))
        .contains("`inner`")
    );
    assert_eq!(
        Effect::list_from_json(&json!({"effect": "blur", "radius": 1}))
            .unwrap()
            .len(),
        1
    );
}

proptest! {
    #![proptest_config(config(512))]

    #[test]
    fn any_paint_reads_back_the_same(json in paint()) {
        let read = Paint::from_json(&json).unwrap();
        let written = read.to_json();
        prop_assert_eq!(&Paint::from_json(&written).unwrap(), &read);
        prop_assert_eq!(Paint::from_json(&written).unwrap().to_json(), written);
    }
}
