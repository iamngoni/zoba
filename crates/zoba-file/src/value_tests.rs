//
//  Zoba
//  value_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the values keys hold.

use serde_json::json;

use super::*;

fn error<T: std::fmt::Debug>(result: Result<T, Expected>) -> String {
    result.unwrap_err().to_string()
}

#[test]
fn understands_words_from_other_tools() {
    assert_eq!(LayoutMode::from_word("vertical"), Some(LayoutMode::Column));
    assert_eq!(Justify::from_word("space-between"), Some(Justify::Between));
    assert_eq!(
        Pack::from_word("Material Symbols Rounded"),
        Some(Pack::MaterialRounded)
    );
    assert_eq!(
        error(Align::from_json(&json!("diagonal"))),
        "expected one of start center end stretch baseline, got \"diagonal\""
    );
    for mode in LayoutMode::ALL {
        assert_eq!(LayoutMode::from_word(mode.word()), Some(*mode));
    }
}

#[test]
fn reads_sizes() {
    assert_eq!(Size::from_json(&json!("fit_content")).unwrap(), Size::Hug);
    assert_eq!(
        Size::from_json(&json!("fill_container")).unwrap(),
        Size::Fill
    );
    assert_eq!(
        Size::from_json(&json!("$card")).unwrap(),
        Size::Is(Bind::Var("card".into()))
    );
    assert_eq!(
        error(Size::from_json(&json!("50%"))),
        "expected a number, \"hug\", \"fill\" or \"$variable\", got \"50%\""
    );
}

#[test]
fn writes_sides_as_short_as_it_can() {
    for (read, written) in [
        (json!(8), json!(8)),
        (json!([8]), json!(8)),
        (json!([8, 16]), json!([8, 16])),
        (json!([8, 16, 8]), json!([8, 16])),
        (json!([8, 16, 24]), json!([8, 16, 24, 16])),
        (json!([8, 16, 24, 32]), json!([8, 16, 24, 32])),
        (json!([8, 8, 8, 8]), json!(8)),
        (json!("$space"), json!("$space")),
    ] {
        assert_eq!(
            Edges::from_json(&read).unwrap().to_json(),
            written,
            "{read}"
        );
    }
    assert!(Edges::from_json(&json!([1, 2, 3, 4, 5])).is_err());
    assert_eq!(
        error(Edges::from_json(&json!([1, "wide"]))),
        "`[1]`: expected a number or \"$variable\", got \"wide\""
    );
    assert_eq!(
        Corners::from_json(&json!([4, 4, 4, 4])).unwrap().to_json(),
        json!(4)
    );
    assert_eq!(
        Corners::from_json(&json!([4, 4, 0, 0])).unwrap().to_json(),
        json!([4, 4, 0, 0])
    );
    assert!(Corners::from_json(&json!([4, 4])).is_err());
    assert_eq!(Gap::from_json(&json!([8, 8])).unwrap().to_json(), json!(8));
    assert_eq!(
        Gap::from_json(&json!([8, 16])).unwrap().to_json(),
        json!([8, 16])
    );
    assert!(Gap::from_json(&json!([1, 2, 3])).is_err());
}

#[test]
fn reads_columns() {
    assert_eq!(Tracks::from_json(&json!(3)).unwrap(), Tracks::Count(3));
    let list = json!(["1fr", 200, "$side", "hug", "2.5fr"]);
    assert_eq!(Tracks::from_json(&list).unwrap().to_json(), list);
    assert_eq!(
        Tracks::from_json(&json!(["fill"])).unwrap().to_json(),
        json!(["1fr"])
    );
    for bad in [
        json!(0),
        json!(500),
        json!([]),
        json!(["0fr"]),
        json!(["wide"]),
        json!("three"),
    ] {
        assert!(Tracks::from_json(&bad).is_err(), "{bad}");
    }
}

#[test]
fn themes_match_and_combine() {
    let read = |json: Json| Theme::from_json(&json).unwrap();
    let dark = read(json!({"mode": "dark"}));
    let large_dark = read(json!({"mode": "dark", "size": "large"}));
    assert!(dark.holds_in(&large_dark) && !large_dark.holds_in(&dark));
    assert!(Theme::default().holds_in(&dark));
    assert_eq!(
        dark.with(&read(json!({"mode": "light", "size": "large"}))),
        read(json!({"mode": "light", "size": "large"}))
    );
    assert_eq!(
        error(Theme::from_json(&json!({"mode": 1}))),
        "`mode`: expected a word, got 1"
    );
}

#[test]
fn reads_component_parts() {
    let props = json!({"label": {"layer": "t1tle567", "key": "text"}, "tone": {"layer": "ic0n4567/sh4pe123", "key": "fill"}});
    let read = PropDefs::from_json(&props).unwrap();
    assert_eq!(read.to_json(), props);
    assert_eq!(read.get("label").unwrap().key, Key::Text);
    assert_eq!(read.get("missing"), None);
    assert_eq!(
        error(PropDefs::from_json(
            &json!({"label": {"layer": "t1tle567"}})
        )),
        "`label`: expected `key`, got nothing"
    );
    assert_eq!(
        error(PropDefs::from_json(&json!({"label": {"key": "text"}}))),
        "`label`: expected `layer`, got nothing"
    );
    assert_eq!(
        error(PropDefs::from_json(
            &json!({"label": {"layer": "x", "key": "text"}})
        )),
        "`label.layer`: expected a layer's ID or path, got \"x\""
    );
    assert!(
        error(PropDefs::from_json(
            &json!({"label": {"layer": "t1tle567", "key": "colour"}})
        ))
        .starts_with("`label.key`")
    );

    let axes = json!({"tone": ["primary", "danger"]});
    assert_eq!(VariantAxes::from_json(&axes).unwrap().to_json(), axes);
    assert!(error(VariantAxes::from_json(&json!({"tone": []}))).contains("at least one word"));

    let overrides = json!({"ic0n4567/sh4pe123": {"fill": "#C8452F", "opacity": 1}});
    let read = Overrides::from_json(&overrides).unwrap();
    // An override keeps values that look like defaults: they undo the component's.
    assert_eq!(read.to_json(), overrides);
    assert_eq!(read.parts().next().unwrap().0.as_str(), "sh4pe123");
    assert!(error(Overrides::from_json(&json!({"title": {}}))).contains("a part's ID or path"));
    assert!(
        error(Overrides::from_json(&json!({"sh4pe123": {"colour": 1}})))
            .contains("a key a layer can have")
    );
}

#[test]
fn tells_values_from_variables() {
    let bind: Bind<Real> = Bind::length(&json!("$gap")).unwrap();
    assert_eq!(
        (bind.literal(), bind.variable().map(|name| &**name)),
        (None, Some("gap"))
    );
    let bind = Bind::from(Real::ONE);
    assert_eq!((bind.literal(), bind.variable()), (Some(&Real::ONE), None));
    // A dollar sign alone isn't a variable.
    assert!(Bind::<Real>::length(&json!("$")).is_err());
    assert_eq!(
        Bind::name(&json!("$font-body"), "a font")
            .unwrap()
            .to_json(),
        json!("$font-body")
    );
    assert!(Bind::name(&json!("  "), "a font").is_err());
    assert_eq!(
        error(Bind::toggle(&json!("yes"))),
        "expected true, false or \"$variable\", got \"yes\""
    );
}

#[test]
fn reads_pins() {
    let pin = Pin::from_json(&json!(["right", "center"])).unwrap();
    assert_eq!(
        pin,
        Pin {
            x: PinX::Right,
            y: PinY::Middle
        }
    );
    assert_eq!(pin.to_json(), json!(["right", "middle"]));
    assert!(Pin::from_json(&json!("right")).is_err());
    assert!(error(Pin::from_json(&json!(["right", "right"]))).starts_with("`[1]`"));
    assert!(error(Pin::from_json(&json!(["up", "top"]))).starts_with("`[0]`"));
}
