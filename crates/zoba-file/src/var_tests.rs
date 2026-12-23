//
//  Zoba
//  var_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for variables and axes.

use serde_json::json;

use super::*;

fn var(json: &Json) -> Result<Var, Expected> {
    Var::from_json(json.as_object().unwrap())
}

#[test]
fn picks_the_last_value_that_applies() {
    let json = json!({"var": "surface", "type": "color", "value": "#FFFFFF", "when": [
        {"mode": "dark", "value": "#17231F"}, {"mode": "dark", "contrast": "high", "value": "#000000"}
    ], "about": "Behind cards", "group": "Colours"});
    let surface = var(&json).unwrap();
    assert_eq!(Json::Object(surface.to_json()), json);
    let theme = |json| Theme::from_json(&json).unwrap();
    assert_eq!(
        surface.value_in(&Theme::default()).to_json(),
        json!("#FFFFFF")
    );
    assert_eq!(
        surface.value_in(&theme(json!({"mode": "dark"}))).to_json(),
        json!("#17231F")
    );
    assert_eq!(
        surface
            .value_in(&theme(json!({"mode": "dark", "contrast": "high"})))
            .to_json(),
        json!("#000000")
    );
    assert_eq!(
        surface.value_in(&theme(json!({"mode": "light"}))).to_json(),
        json!("#FFFFFF")
    );
}

#[test]
fn reads_every_type() {
    for (kind, value, follows) in [
        ("color", json!("#2F9E80"), None),
        ("color", json!("$brand"), Some("brand")),
        ("number", json!(16), None),
        ("number", json!("$space"), Some("space")),
        ("text", json!("Inter"), None),
        ("text", json!("$450"), None),
        ("text", json!({"var": "font"}), Some("font")),
        ("toggle", json!(true), None),
        ("toggle", json!("$on"), Some("on")),
    ] {
        let read = VarValue::read(kind, &value).unwrap();
        assert_eq!(
            (
                read.type_name(),
                read.to_json(),
                read.follows().map(|name| &**name)
            ),
            (kind, value, follows)
        );
        assert!(VarValue::TYPES.contains(&kind));
    }
    assert!(
        VarValue::read("string", &json!("Inter")).is_ok()
            && VarValue::read("boolean", &json!(true)).is_ok()
    );
}

#[test]
fn explains_what_is_wrong() {
    for (json, says) in [
        (json!({"var": ""}), "`var`: expected a name"),
        (
            json!({"var": "a"}),
            "`type`: expected color, number, text or toggle, got nothing",
        ),
        (json!({"var": "a", "type": 4}), "`type`: expected color"),
        (
            json!({"var": "a", "type": "gradient", "value": 1}),
            "`value.type`: expected color",
        ),
        (
            json!({"var": "a", "type": "color"}),
            "`value`: expected a value, got nothing",
        ),
        (
            json!({"var": "a", "type": "color", "value": 5}),
            "`value`: expected a colour",
        ),
        (
            json!({"var": "a", "type": "color", "value": "#FFF", "when": 4}),
            "`when`: expected a list",
        ),
        (
            json!({"var": "a", "type": "color", "value": "#FFF", "when": [{"mode": "dark"}]}),
            "`when[0].value`",
        ),
        (
            json!({"var": "a", "type": "color", "value": "#FFF", "when": [{"mode": 1, "value": "#FFF"}]}),
            "`when[0].mode`",
        ),
    ] {
        let error = var(&json).unwrap_err().to_string();
        assert!(error.contains(says), "{json} said: {error}");
    }
    assert_eq!(
        &*var(&json!({"var": "$ink", "type": "color", "value": "#FFF"}))
            .unwrap()
            .name,
        "ink"
    );
}

#[test]
fn reads_axes() {
    let json = json!({"axis": "mode", "values": ["light", "dark"], "icon": "sun"});
    let axis = Axis::from_json(json.as_object().unwrap()).unwrap();
    assert_eq!(Json::Object(axis.to_json()), json);
    for bad in [
        json!({"axis": "mode"}),
        json!({"axis": "mode", "values": []}),
        json!({"axis": 1, "values": ["a"]}),
        json!({"axis": "m", "values": [1]}),
    ] {
        assert!(Axis::from_json(bad.as_object().unwrap()).is_err(), "{bad}");
    }
    assert_eq!(
        Var::new("ink", VarValue::Color(Color::BLACK.into())).to_json()["var"],
        json!("ink")
    );
}
