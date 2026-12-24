//
//  Zoba
//  given_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what scripts and shaders are given.

use serde_json::{Value as Json, json};
use zoba_doc::testing::{design_with, map};
use zoba_file::{Asset, AssetData};

use super::spoken;
use crate::{
    inspect::Did,
    testing::{Table, lines},
};

const BARS: &str = r#"/**
 * Bars that grow.
 * @input count: number = 12 [3, 40]  How many bars
 * @input heights: numbers = [1, 2]  How tall they are
 * @input title: string = "Rent"  Words above
 * @input isRound: boolean = true
 * @input tone: color = #2266EE  Their colour
 * @input shape: enum("bar", "dot") = "bar"
 * @input photo: image
 * @input unit: ref
 */
zoba.rect(0, 0, 10, 10);
"#;

fn table() -> Table {
    let bars = Asset::text("bars", "text/javascript", BARS);
    let id = bars.id.to_string();
    let photo = Asset {
        id: "sea-0a1b2c".parse().unwrap(),
        mime: "image/png".into(),
        size: Some((40, 30)),
        data: AssetData::Bytes(vec![1, 2, 3].into()),
        extra: None,
    };
    let mut table = Table::with(design_with(
        &[bars, photo],
        &[
            json!({"id": "cmp00001", "type": "frame", "component": true, "name": "Badge"}),
            json!({"id": "bar00001", "type": "script", "x": 300, "w": 200, "h": 80, "asset": id}),
            json!({"id": "pic00001", "type": "rect", "x": 600, "w": 40, "h": 40,
                "fill": {"paint": "image", "asset": "sea-0a1b2c"}}),
        ],
    ));
    table.pick(&["bar00001"]);
    table
}

fn inputs(table: &Table) -> Json {
    table.keys("bar00001")["inputs"].clone()
}

#[test]
fn a_script_has_a_field_for_everything_it_takes() {
    let mut table = table();
    let mut panel = table.panel();
    panel.sections.retain(|section| section.id == "script");
    let said = lines(&panel);
    let said: Vec<&str> = said.iter().map(|line| line.trim()).collect();
    let expected = [
        "Bars",
        "Count 12",
        "Heights 1, 2",
        "Title Rent",
        "Is round [x]",
        "Tone #2266EE",
        "Shape [Bar]",
        "Photo",
        "Unit",
        "Clip [ ]",
    ];
    assert_eq!(said, expected);
    assert_eq!(&*table.cell("inputs.count").about, "How many bars");
}

#[test]
fn what_is_answered_is_what_it_is_given() {
    let mut table = table();
    for (cell, did, kept) in [
        ("count", Did::Typed("80".into()), json!(40)),
        (
            "heights",
            Did::Typed("3, 5, 8, 13, 21".into()),
            json!([3, 5, 8, 13, 21]),
        ),
        ("title", Did::Typed("Bills".into()), json!("Bills")),
        ("isRound", Did::Switched(false), json!(false)),
        ("tone", Did::Typed("f00".into()), json!("#FF0000")),
        ("shape", Did::Chose(1), json!("dot")),
        ("photo", Did::Typed("sea".into()), json!("sea-0a1b2c")),
        ("unit", Did::Typed("Badge".into()), json!("cmp00001")),
    ] {
        assert!(table.answer(&format!("inputs.{cell}"), &did), "{cell}");
        assert_eq!(inputs(&table)[cell], kept, "{cell}");
    }
    assert_eq!(table.said("inputs.unit"), "Unit Badge");
    assert_eq!(table.said("inputs.photo"), "Photo sea");
    assert!(!table.typed("inputs.photo", "mountain"));
    assert_eq!(&*table.cell("inputs.photo").offers("")[0].note, "40 × 30");
    // One bar is a list too.
    assert!(table.typed("inputs.heights", "4"));
    assert_eq!(inputs(&table)["heights"], json!([4]));
    // Without an answer it goes back to its own.
    for cell in ["count", "heights", "title", "photo", "unit"] {
        assert!(table.typed(&format!("inputs.{cell}"), ""));
        assert_eq!(inputs(&table)[cell], Json::Null, "{cell}");
    }
    assert_eq!(table.said("inputs.count"), "Count 12");
}

#[test]
fn what_follows_a_variable_shows_what_that_is() {
    let script = "/** @input tone: color = $accent or #2266EE */ return [];";
    let bars = Asset::text("bars", "text/javascript", script);
    let layer =
        json!({"id": "bar00001", "type": "script", "w": 20, "h": 80, "asset": bars.id.to_string()});
    let mut table = Table::with(design_with(&[bars], &[layer]));
    table.pick(&["bar00001"]);
    assert_eq!(table.said("inputs.tone"), "Tone #2266EE");
    table.edit(|draft| draft.set_vars(&map(&json!({"accent": "#CC0044"}))));
    assert_eq!(table.said("inputs.tone"), "Tone #CC0044");
    assert_eq!(inputs(&table), Json::Null, "nothing is written down");
}

#[test]
fn words_that_start_with_a_dollar_mean_themselves() {
    let mut table = table();
    table.edit(|draft| {
        draft.set_vars(&map(&json!({
            "due": {"type": "text", "value": "Due soon"}
        })))
    });
    assert!(table.typed("inputs.title", "$5"));
    assert_eq!(inputs(&table)["title"], "$5");
    assert_eq!(table.said("inputs.title"), "Title $5");
    assert!(table.typed("inputs.title", "$due"));
    assert_eq!(inputs(&table)["title"], "$due");
    assert_eq!(table.said("inputs.title"), "Title $due (Due soon)");
    assert!(table.answer("inputs.title", &Did::Unfollow));
    assert_eq!(inputs(&table)["title"], "Due soon");
}

#[test]
fn a_script_that_is_gone_takes_nothing() {
    let mut table = Table::new(&[json!({"id": "bar00001", "type": "script", "w": 20, "h": 20})]);
    table.pick(&["bar00001"]);
    assert!(table.panel().section("script").is_none());
}

#[test]
fn names_in_code_become_words() {
    for (name, words) in [
        ("count", "Count"),
        ("barWidth", "Bar width"),
        ("line_height", "Line height"),
        ("dash-gap", "Dash gap"),
        ("", ""),
    ] {
        assert_eq!(spoken(name), words);
    }
}
