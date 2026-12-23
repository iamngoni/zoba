//
//  Zoba
//  vars_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for variables.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use proptest::prelude::*;

use super::*;
use crate::testing::{Files, bring_with, design, layer, notes};

/// What becomes of some variables, and of nodes that follow them.
fn with(variables: Json, themes: Json, children: Json) -> crate::Import {
    let mut design = design(children);
    design["variables"] = variables;
    design["themes"] = themes;
    bring_with(&design, &Files::default())
}

fn vars(made: &crate::Import) -> Vec<Json> {
    let vars = made.file.vars.iter();
    vars.map(|var| Json::Object(var.to_json())).collect()
}

#[test]
fn values_change_with_the_theme() {
    let made = with(
        json!({
            "ink": {"type": "color", "value": [
                {"value": "#111"},
                {"value": "#EEE", "theme": {"mode": "dark"}},
            ]},
            "gap": {"type": "number", "value": 8},
            "name": {"type": "string", "value": "Rent"},
            "on": {"type": "boolean", "value": true},
            "line": {"type": "color", "value": "$ink"},
            "label": {"type": "string", "value": "$name"},
        }),
        json!({"mode": ["light", "dark"], "empty": []}),
        json!([]),
    );
    assert_eq!(
        vars(&made),
        [
            json!({"var": "ink", "type": "color", "value": "#111111", "when": [{"mode": "dark", "value": "#EEEEEE"}]}),
            json!({"var": "gap", "type": "number", "value": 8}),
            json!({"var": "name", "type": "text", "value": "Rent"}),
            json!({"var": "on", "type": "toggle", "value": true}),
            json!({"var": "line", "type": "color", "value": "$ink"}),
            json!({"var": "label", "type": "text", "value": {"var": "name"}}),
        ]
    );
    let axes: Vec<_> = made.file.axes.iter().map(|axis| &*axis.name).collect();
    assert_eq!(axes, ["mode"], "one without values is no axis");
    assert!(made.report.notes.is_empty());
}

#[test]
fn what_zoba_measures_differently_gets_a_variable_of_its_own() {
    let made = with(
        json!({
            "faint": {"type": "number", "value": [{"value": 40}, {"value": 60, "theme": {"mode": "dark"}}]},
            "faint/fraction": {"type": "number", "value": 3},
            "soft": {"type": "number", "value": 12},
            "shown": {"type": "boolean", "value": true},
            "heavy": {"type": "string", "value": "bold"},
            "slant": {"type": "string", "value": "italic"},
            "again": {"type": "number", "value": "$faint"},
        }),
        json!({"mode": ["light", "dark"]}),
        json!([
            {"type": "text", "id": "words", "content": "Rent", "opacity": "$faint", "enabled": "$shown",
                "fontWeight": "$heavy", "fontStyle": "$slant", "effect": {"type": "blur", "radius": "$soft"}},
            {"type": "rectangle", "id": "box", "opacity": "$again"},
        ]),
    );
    let words = layer(&made.file, "words");
    // The name it would have is taken, so it gets another.
    assert_eq!(words["opacity"], "$faint/fraction*");
    assert_eq!(words["hidden"], "$shown/off");
    assert_eq!(words["weight"], "$heavy/weight");
    assert_eq!(words["italic"], "$slant/italic");
    assert_eq!(words["effects"][0]["radius"], "$soft/half");
    assert_eq!(layer(&made.file, "box")["opacity"], "$again/fraction");
    let vars = vars(&made);
    let var = |name: &str| vars.iter().find(|var| var["var"] == name).unwrap();
    assert_eq!(
        *var("faint/fraction*"),
        json!({"var": "faint/fraction*", "type": "number", "value": 0.4, "when": [{"mode": "dark", "value": 0.6}]})
    );
    assert_eq!(var("again/fraction")["value"], "$faint/fraction*");
    assert_eq!(var("shown/off")["value"], false);
    assert_eq!(var("heavy/weight")["value"], 700);
    assert_eq!(var("slant/italic")["value"], true);
    assert_eq!(var("soft/half")["value"], 6);
    // Each is next to the one it comes from.
    let at = |name: &str| vars.iter().position(|var| var["var"] == name).unwrap();
    assert_eq!(at("faint/fraction*"), at("faint") + 1);
}

#[test]
fn a_value_that_does_not_fit_is_reported() {
    let made = with(
        json!({
            "warn": {"type": "color", "value": "#E65100 20"},
            "bad": {"type": "color", "value": "very red"},
            "wide": {"type": "number", "value": "wide"},
            "words": {"type": "string", "value": 4},
            "on": {"type": "boolean", "value": "yes"},
            "odd": {"type": "shape", "value": 1},
        }),
        json!({}),
        json!([{"type": "rectangle", "id": "a", "opacity": "$words"}]),
    );
    let values: Vec<_> = vars(&made).iter().map(|var| var["value"].clone()).collect();
    assert_eq!(values[0], "#E6510020", "a space inside a colour is a slip");
    assert_eq!(values[1..4], [json!("#000000"), json!(0), json!("")]);
    assert_eq!(
        notes(&made),
        [
            "A variable's value doesn't fit its kind (4 variables, such as bad, wide, words)",
            "A variable is of a kind Zoba doesn't know (odd)",
        ]
    );
}

#[test]
fn a_circle_of_variables_ends() {
    let made = with(
        json!({"a": {"type": "number", "value": "$b"}, "b": {"type": "number", "value": "$a"}}),
        json!({}),
        json!([{"type": "rectangle", "id": "box", "rotation": "$a", "width": 10, "height": 10}]),
    );
    assert_eq!(layer(&made.file, "box"), json!({"w": 10, "h": 10}));
}

#[test]
fn turns_values_into_what_zoba_uses() {
    assert_eq!(Turn::Fraction.turn(&json!(25)), Some(json!(0.25)));
    assert_eq!(Turn::Half.turn(&json!(5)), Some(json!(2.5)));
    assert_eq!(Turn::Not.turn(&json!(true)), Some(json!(false)));
    assert_eq!(Turn::Weight.turn(&json!("semibold")), Some(json!(600)));
    assert_eq!(Turn::Weight.turn(&json!("600")), Some(json!(600)));
    assert_eq!(Turn::Weight.turn(&json!("$x")), None);
    assert_eq!(Turn::Italic.turn(&json!("oblique")), Some(json!(true)));
    assert_eq!(Turn::Italic.turn(&json!("normal")), Some(json!(false)));
    for turn in [
        Turn::Fraction,
        Turn::Half,
        Turn::Not,
        Turn::Weight,
        Turn::Italic,
    ] {
        assert_eq!(turn.turn(&json!([])), None);
    }
}

/// Values for some states of a design with two axes. Now and then one names
/// an axis or a value the design doesn't have.
fn some_entries() -> impl Strategy<Value = Vec<Entry>> {
    let mode = prop_oneof![
        Just(None),
        Just(Some("light")),
        Just(Some("dark")),
        Just(Some("sepia"))
    ];
    let size = prop_oneof![
        Just(None),
        Just(Some("s")),
        Just(Some("m")),
        Just(Some("l"))
    ];
    let entry =
        (mode, size, prop::bool::weighted(0.05), 0..4).prop_map(|(mode, size, odd, value)| {
            let mut state = State::new();
            for (axis, value) in [
                ("mode", mode),
                ("size", size),
                ("ghost", odd.then_some("boo")),
            ] {
                state.extend(value.map(|value| (axis.to_owned(), value.to_owned())));
            }
            (state, json!(value))
        });
    proptest::collection::vec(entry, 0..7)
}

proptest! {
    #![proptest_config(zoba_file::testing::config(512))]

    #[test]
    fn the_simplest_values_are_the_same_values(entries in some_entries()) {
        let themes = json!({"mode": ["light", "dark"], "size": ["s", "m", "l"]});
        let themes = themes.as_object().unwrap();
        let nothing = json!(-1);
        let (usual, when) = simplest(entries.clone(), themes, nothing.clone());
        prop_assert!(when.len() <= entries.len());
        for mode in ["light", "dark"] {
            for size in ["s", "m", "l"] {
                let now = State::from([
                    ("mode".to_owned(), mode.to_owned()),
                    ("size".to_owned(), size.to_owned()),
                ]);
                prop_assert_eq!(picked(&when, &usual, &now), picked(&entries, &nothing, &now));
            }
        }
    }
}

#[test]
fn a_design_with_too_many_states_keeps_its_values_as_they_are() {
    let axes: Vec<String> = (0..12).map(|axis| format!("axis{axis}")).collect();
    let themes: JsonMap = axes
        .iter()
        .map(|axis| (axis.clone(), json!(["a", "b"])))
        .collect();
    let entries: Vec<Entry> = axes
        .iter()
        .map(|axis| (State::from([(axis.clone(), "b".to_owned())]), json!(1)))
        .collect();
    assert_eq!(
        simplest(entries.clone(), &themes, json!(0)),
        (json!(0), entries)
    );
}
