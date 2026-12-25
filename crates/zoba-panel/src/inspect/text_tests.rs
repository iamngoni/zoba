//
//  Zoba
//  text_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for words and letters.

use serde_json::{Value as Json, json};
use zoba_doc::testing::path;
use zoba_file::JsonMap;
use zoba_hand::Step;

use crate::{
    inspect::{Did, Shows},
    testing::Table,
};

fn table() -> Table {
    let mut table = Table::new(&[
        json!({"id": "txt00001", "type": "text", "text": "Rent", "size": 20}),
        json!({"id": "txt00002", "type": "text", "text": "Water", "y": 60, "font": "Georgia"}),
    ]);
    table.pick(&["txt00001"]);
    table
}

fn own(table: &Table, key: &str) -> Json {
    table.keys("txt00001")[key].clone()
}

#[test]
fn letters_have_a_weight_with_a_name() {
    let mut table = table();
    assert_eq!(table.said("weight"), "Regular (400)");
    for (typed, kept, shown) in [
        ("bold", json!(700), "Bold (700)"),
        ("Semi Bold", json!(600), "Semibold (600)"),
        ("extra-light", json!(200), "Extra light (200)"),
        ("550", json!(550), "550"),
        ("+50", json!(600), "Semibold (600)"),
        ("5000", json!(1000), "1000"),
        ("", Json::Null, "Regular (400)"),
    ] {
        assert!(table.typed("weight", typed), "{typed}");
        assert_eq!(own(&table, "weight"), kept, "{typed}");
        assert_eq!(table.said("weight"), shown, "{typed}");
    }
    assert!(!table.typed("weight", "chunky"));
    assert!(table.answer("weight", &Did::By(200.0)));
    assert_eq!(own(&table, "weight"), 600);
    // Nobody knows this font, so all weights are offered.
    assert_eq!(table.cell("weight").offers("").len(), 9);
}

#[test]
fn lines_are_a_share_or_in_points() {
    let mut table = table();
    assert_eq!(table.said("lineHeight"), "Line Auto");
    assert!(table.typed("lineHeight", "1.5"));
    assert_eq!(table.said("lineHeight"), "Line 1.5 (30)");
    // This many times as tall as the letters are points.
    assert!(table.typed("lineHeight", "24"));
    assert_eq!(own(&table, "lineHeight"), json!(1.2));
    assert_eq!(table.said("lineHeight"), "Line 1.2 (24)");
    assert!(table.answer("lineHeight", &Did::By(0.1)));
    assert_eq!(own(&table, "lineHeight"), json!(1.3));
    assert!(table.typed("lineHeight", " auto "));
    assert_eq!(own(&table, "lineHeight"), Json::Null);
    // The same points are another share for each size.
    table.pick(&["txt00001", "txt00002"]);
    assert!(table.typed("lineHeight", "24"));
    assert_eq!(own(&table, "lineHeight"), json!(1.2));
    assert_eq!(table.keys("txt00002")["lineHeight"], json!(1.5));
    assert_eq!(table.said("lineHeight"), "Line Mixed");
}

#[test]
fn fonts_that_are_not_there_say_so() {
    let mut table = table();
    // Tests have no other fonts than Zoba's own.
    assert_eq!(table.said("font"), "Inter");
    assert!(table.typed("font", "Fraunces"));
    assert_eq!(own(&table, "font"), "Fraunces");
    assert_eq!(table.said("font"), "Fraunces (not found)");
    let offers = |table: &mut Table, words: &str| -> Vec<String> {
        let all = table.cell("font").offers(words);
        all.iter().map(|offer| offer.title.to_string()).collect()
    };
    // What the design uses comes first.
    assert_eq!(offers(&mut table, ""), ["Fraunces", "Georgia"]);
    assert_eq!(offers(&mut table, "geo"), ["Georgia"]);
    assert!(table.typed("font", ""));
    assert_eq!(own(&table, "font"), Json::Null);
    table.pick(&["txt00001", "txt00002"]);
    assert_eq!(table.said("font"), "Mixed");
}

#[test]
fn styles_are_buttons() {
    let mut table = table();
    assert_eq!(table.said("italic"), "<>");
    for at in 0..4 {
        assert!(table.answer("italic", &Did::Chose(at)));
    }
    assert_eq!(
        table.said("italic"),
        "<Bold, Italic, Underline, Strike through>"
    );
    assert_eq!(own(&table, "weight"), 700);
    assert_eq!(own(&table, "strike"), true);
    assert!(table.answer("italic", &Did::Chose(0)));
    assert!(!table.answer("italic", &Did::Chose(7)));
    assert_eq!(table.said("italic"), "<Italic, Underline, Strike through>");
}

#[test]
fn lines_move_down_only_where_there_is_room() {
    let mut table = table();
    assert!(table.panel().cell("vAlign").is_none());
    assert!(table.typed("h", "200"));
    assert_eq!(table.said("vAlign"), "<At the top>");
    assert!(table.answer("vAlign", &Did::Chose(1)));
    assert_eq!(own(&table, "vAlign"), "middle");
}

#[test]
fn what_most_texts_do_not_have_is_added() {
    let mut table = table();
    let adds = |table: &mut Table| {
        let panel = table.panel();
        let own = panel.section("text").unwrap().adds.iter();
        own.map(|add| add.title.to_string()).collect::<Vec<_>>()
    };
    assert_eq!(adds(&mut table).len(), 6);
    for (title, cell, said, kept) in [
        (
            "Other letter case",
            "case",
            "[ALL CAPITALS]",
            json!("upper"),
        ),
        ("Most lines", "lines", "Most lines 2", json!(2)),
        ("Link", "link", "Link https://", json!("https://")),
        (
            "Features of the font",
            "features",
            "Features tnum",
            json!(["tnum"]),
        ),
        (
            "Shape of the letters",
            "axes",
            "Shape opsz 16",
            json!({"opsz": 16}),
        ),
        ("Raised letters", "raise", "Raised by 4", json!(4)),
    ] {
        table.add("text", title);
        assert_eq!(table.said(cell), said);
        assert_eq!(own(&table, cell), kept);
    }
    assert!(adds(&mut table).is_empty());

    assert!(table.typed("lines", "3.4"));
    assert_eq!(own(&table, "lines"), 3);
    assert!(table.answer("case", &Did::Chose(3)));
    assert_eq!(own(&table, "case"), "title");
    assert!(table.answer("case", &Did::Chose(0)));
    assert_eq!(own(&table, "case"), Json::Null);
    assert!(table.typed("link", "https://example.com"));
    assert_eq!(own(&table, "link"), "https://example.com");
    assert!(table.typed("raise", "-2.5"));
    assert_eq!(own(&table, "raise"), -2.5);
    // Emptied, they are gone again.
    for cell in ["lines", "link", "features", "axes", "raise"] {
        assert!(table.typed(cell, " "), "{cell}");
        assert!(table.panel().cell(cell).is_none());
    }
    assert_eq!(adds(&mut table).len(), 6);
}

#[test]
fn features_and_shapes_of_a_font() {
    let mut table = table();
    table.add("text", "Features of the font");
    let offer = |table: &mut Table, title: &str| {
        let all = table.cell("features").offers("");
        let own = all.into_iter().find(|offer| *offer.title == *title);
        own.unwrap().words.to_string()
    };
    // Taking one adds it, and taking it again takes it out.
    let both = offer(&mut table, "Zero with a stroke");
    assert_eq!(both, "tnum, zero");
    assert!(table.typed("features", &both));
    assert_eq!(own(&table, "features"), json!(["tnum", "zero"]));
    let left = offer(&mut table, "Figures all as wide");
    assert_eq!(left, "zero");
    assert!(!table.typed("features", "nonsense"));

    table.add("text", "Shape of the letters");
    assert!(table.typed("axes", "opsz 32, SOFT: 50"));
    assert_eq!(own(&table, "axes"), json!({"opsz": 32, "SOFT": 50}));
    assert!(!table.typed("axes", "opsz"));
    assert!(!table.typed("axes", "optical 32"));
}

#[test]
fn words_with_several_styles_are_changed_on_the_canvas() {
    let mut table = Table::new(&[json!({"id": "txt00001", "type": "text", "runs": [
        {"text": "Rent "}, {"text": "now", "weight": 700}]})]);
    table.pick(&["txt00001"]);
    let Shows::Words(field) = table.cell("text").shows else {
        panic!("not words");
    };
    assert!(field.is_off);
    assert_eq!(&*field.text, "Rent now");
}

#[test]
fn each_stretch_changes_by_itself() {
    let mut table = Table::new(&[
        json!({"id": "txt00001", "type": "text", "size": 20, "runs": [
        {"text": "$450"}, {"text": ".00", "size": 12}, {"text": " a month", "weight": 600}]}),
    ]);
    table.pick(&["txt00001"]);
    assert_eq!(table.said("size"), "Size Mixed");
    assert!(table.typed("size", "*2"));
    assert_eq!(own(&table, "size"), 40);
    assert_eq!(own(&table, "runs")[1], json!({"text": ".00", "size": 24}));
    assert!(table.answer("size", &Did::By(-4.0)));
    assert_eq!(own(&table, "size"), 36);
    assert_eq!(own(&table, "runs")[1]["size"], 20);
    assert_eq!(
        own(&table, "runs")[2],
        json!({"text": " a month", "weight": 600})
    );
    // One number is the same for all of them.
    assert!(table.typed("size", "30"));
    assert_eq!(table.said("size"), "Size 30");
    assert_eq!(own(&table, "runs").as_array().unwrap().len(), 2);
}

#[test]
fn selected_letters_have_their_own_style() {
    let mut table = Table::new(&[json!({"id": "txt00001", "type": "text", "runs": [
        {"text": "Rent "}, {"text": "now", "weight": 700}]})]);
    table.pick(&["txt00001"]);
    assert_eq!(table.said("weight"), "Mixed");
    assert!(table.hand.write_in(&path("txt00001")));
    table.hand.select_text();
    assert_eq!(table.said("weight"), "Mixed");
    // Each letter by itself would be guesswork.
    assert!(!table.answer("weight", &Did::By(100.0)));
    table.hand.step(Step::End, false);
    table.hand.step(Step::WordLeft, true);
    assert_eq!(table.said("weight"), "Bold (700)");
    // Only these letters change.
    assert!(table.typed("weight", "500"));
    assert_eq!(table.said("weight"), "Medium (500)");
    table.hand.step(Step::Start, false);
    table.hand.step(Step::WordRight, true);
    assert_eq!(table.said("weight"), "Regular (400)");
    assert!(table.typed("size", "30"));
    table.hand.stop_typing();
    table.take_in();
    let runs = table.keys("txt00001")["runs"].clone();
    assert_eq!(runs.as_array().unwrap().len(), 3, "{runs}");
    assert_eq!(runs[0], json!({"text": "Rent", "size": 30}));
    assert_eq!(runs[2], json!({"text": "now", "weight": 500}));
    // Nobody types any more.
    assert_eq!(table.hand.text_style(), None::<JsonMap>);
}
