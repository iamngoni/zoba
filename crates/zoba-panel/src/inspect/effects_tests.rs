//
//  Zoba
//  effects_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for shadows, blurs, glass and shaders.

use serde_json::{Value as Json, json};
use zoba_doc::testing::{design_with, map};
use zoba_file::Asset;

use crate::{
    inspect::{Did, Shows},
    testing::{Table, lines},
};

const WAVES: &str = "uniform float height; // @label Height of the waves @range 0, 10 @default 3\n\
    uniform float2 drift; // @default 1, 2\n\
    half4 main(float2 at) { return half4(height / 10, drift.x, drift.y, 1); }";

fn table() -> Table {
    let waves = Asset::text("waves", "x-shader/x-fragment", WAVES);
    let mut table = Table::with(design_with(
        &[waves],
        &[
            json!({"id": "one00001", "type": "rect", "w": 50, "h": 40}),
            json!({"id": "two00001", "type": "rect", "x": 90, "w": 50, "h": 40}),
        ],
    ));
    table.pick(&["one00001"]);
    table
}

fn effects(table: &Table) -> Json {
    table.keys("one00001")["effects"].clone()
}

#[test]
fn every_effect_is_added_and_has_its_fields() {
    let mut table = table();
    assert!(table.panel().section("effects").unwrap().cells.is_empty());
    for (title, own) in [
        (
            "Shadow",
            &[
                "Shadow --",
                "X 0",
                "Y 4",
                "Blur 16",
                "Spread 0",
                "#0000001F",
                "Inside the layer [ ]",
            ][..],
        ),
        (
            "Inner shadow",
            &[
                "Inner shadow --",
                "X 0",
                "Y 1",
                "Blur 2",
                "Spread 0",
                "#00000033",
                "Inside the layer [x]",
            ],
        ),
        ("Blur", &["Blur --", "Blur 8"]),
        ("Blur behind it", &["Blur behind it --", "Blur 16"]),
        (
            "Glass",
            &["Glass --", "Bend 24", "Rim 16", "Frost 2", "Tint #FFFFFF1F"],
        ),
    ] {
        table.add("effects", title);
        let mut panel = table.panel();
        panel.sections.retain(|section| section.id == "effects");
        let said = lines(&panel);
        let said: Vec<&str> = said[1..].iter().map(|line| line.trim()).collect();
        assert_eq!(said, own, "{title}");
        assert!(table.answer("effects.0", &Did::Removed));
        assert_eq!(effects(&table), Json::Null);
    }
}

#[test]
fn one_of_several_effects_is_changed() {
    let mut table = table();
    table.add("effects", "Shadow");
    table.add("effects", "Blur");
    assert!(table.typed("effects.0.blur", "24"));
    assert!(table.typed("effects.0.y", "-2"));
    assert!(table.typed("effects.1.radius", "+2"));
    assert_eq!(
        effects(&table),
        json!([
            {"effect": "shadow", "y": -2, "blur": 24, "color": "#0000001F"},
            {"effect": "blur", "radius": 10},
        ])
    );
    let is_hidden = |table: &mut Table| match table.cell("effects.0").shows {
        Shows::Head { is_hidden } => is_hidden,
        _ => None,
    };
    assert_eq!(is_hidden(&mut table), Some(false));
    assert!(table.answer("effects.0", &Did::Switched(false)));
    assert_eq!(is_hidden(&mut table), Some(true));
    assert_eq!(effects(&table)[0]["hidden"], true);
    assert!(table.answer("effects.0", &Did::Switched(true)));
    assert_eq!(effects(&table)[0]["hidden"], Json::Null);
    assert!(table.answer("effects.0", &Did::Removed));
    assert_eq!(effects(&table), json!([{"effect": "blur", "radius": 10}]));
}

#[test]
fn layers_with_the_same_effects_change_together() {
    let mut table = table();
    table.pick(&["one00001", "two00001"]);
    table.add("effects", "Shadow");
    table.edit(|draft| {
        let other = json!({"effects": [{"effect": "shadow", "y": 8, "blur": 16}]});
        draft.update(&"two00001".parse().unwrap(), &map(&other))
    });
    assert_eq!(table.said("effects.0.y"), "Y Mixed");
    assert_eq!(table.said("effects.0.blur"), "Blur 16");
    assert!(table.typed("effects.0.y", "*2"));
    assert_eq!(effects(&table)[0]["y"], 8);
    assert_eq!(table.keys("two00001")["effects"][0]["y"], 16);
    // Others have nothing in common, but can get another one.
    table.pick(&["two00001"]);
    table.add("effects", "Glass");
    table.pick(&["one00001", "two00001"]);
    assert_eq!(table.said("effects.note"), "They have different effects");
    table.add("effects", "Blur");
    assert_eq!(effects(&table).as_array().unwrap().len(), 2);
    assert_eq!(
        table.keys("two00001")["effects"].as_array().unwrap().len(),
        3
    );
}

#[test]
fn a_shader_of_the_design_is_an_effect() {
    let mut table = table();
    let panel = table.panel();
    let adds = &panel.section("effects").unwrap().adds;
    assert_eq!(&*adds.last().unwrap().title, "Waves");
    table.add("effects", "Waves");
    let own = effects(&table);
    assert_eq!(own[0]["effect"], "shader");
    assert_eq!(table.said("effects.0"), "Waves --");
    assert_eq!(
        table.said("effects.0.inputs.height"),
        "Height of the waves 3"
    );
    assert!(table.typed("effects.0.inputs.height", "40"));
    // No more than it takes.
    assert_eq!(effects(&table)[0]["inputs"], json!({"height": 10}));
    assert_eq!(table.said("effects.0.inputs.drift"), "Drift 1, 2");
    assert!(table.typed("effects.0.inputs.drift", "4 8"));
    assert_eq!(effects(&table)[0]["inputs"]["drift"], json!([4, 8]));
    // It takes two.
    assert!(!table.typed("effects.0.inputs.drift", "4 8 12"));
}
