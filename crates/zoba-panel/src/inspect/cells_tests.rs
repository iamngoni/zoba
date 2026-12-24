//
//  Zoba
//  cells_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the cells most things are made of.

use serde_json::{Value as Json, json};
use zoba_doc::{EditError, testing::map};

use crate::{
    inspect::{Did, Links, Shows},
    testing::Table,
};

/// Two rectangles that differ, and a few variables.
fn table() -> Table {
    let mut table = Table::new(&[
        json!({"id": "one00001", "type": "rect", "w": 50, "h": 40, "opacity": 0.5}),
        json!({"id": "two00001", "type": "rect", "x": 100, "w": 80, "h": 40, "opacity": 0.2}),
        json!({"id": "txt00001", "type": "text", "text": "Rent", "y": 90, "size": 20}),
    ]);
    table.edit(|draft| {
        draft.set_axes(&map(&json!({"mode": ["light", "dark"]})))?;
        draft.set_vars(&map(&json!({
            "ink": {"light": "#111111", "dark": "#EEEEEE"},
            "paper": "#FFFFFF",
            "faded": 0.4,
            "big": 32,
            "due": {"type": "text", "value": "Due soon"},
            "is slanted": true,
        })))
    });
    table.pick(&["one00001", "two00001"]);
    table
}

#[test]
fn numbers_change_for_each_layer_by_itself() {
    let mut table = table();
    let of = |table: &Table| ["one00001", "two00001"].map(|id| table.keys(id)["opacity"].as_f64());
    assert_eq!(table.said("opacity"), "Opacity Mixed");
    // Half as solid as each was.
    assert!(table.typed("opacity", "/2"));
    assert_eq!(of(&table), [Some(0.25), Some(0.1)]);
    assert!(table.typed("opacity", "+15"));
    assert_eq!(of(&table), [Some(0.4), Some(0.25)]);
    assert!(table.answer("opacity", &Did::By(5.0)));
    assert_eq!(of(&table), [Some(0.45), Some(0.3)]);
    // A number is the same for both, and a sum is a number.
    assert!(table.typed("opacity", "40 + 30%"));
    assert_eq!(of(&table), [Some(0.7), Some(0.7)]);
    assert_eq!(table.said("opacity"), "Opacity 70%");
    // Never less than nothing or more than all of it.
    assert!(table.typed("opacity", "-20"));
    assert_eq!(of(&table), [Some(0.0), Some(0.0)]);
    assert!(table.answer("opacity", &Did::By(900.0)));
    // All of it is what it is when nobody says.
    assert_eq!(of(&table), [None, None]);
    assert!(table.typed("opacity", "50"));
    assert!(table.typed("opacity", " "));
    assert_eq!(of(&table), [None, None]);
    // Words are no numbers.
    assert!(!table.typed("opacity", "half"));
    assert!(!table.typed("opacity", "$ink"));
    assert!(!table.typed("opacity", "$nothing"));
    assert_eq!(table.made[0], "Changed the opacity of 2 layers");
}

#[test]
fn angles_go_round() {
    let mut table = table();
    table.pick(&["one00001"]);
    for (typed, shown) in [
        ("90", "R 90°"),
        ("+135", "R -135°"),
        ("360", "R 0°"),
        ("-190", "R 170°"),
        ("180", "R 180°"),
        ("12.345", "R 12.35°"),
    ] {
        assert!(table.typed("rotate", typed), "{typed}");
        assert_eq!(table.said("rotate"), shown);
    }
}

#[test]
fn numbers_follow_variables() {
    let mut table = table();
    table.pick(&["one00001"]);
    assert!(table.typed("opacity", "$faded"));
    assert_eq!(table.keys("one00001")["opacity"], "$faded");
    assert_eq!(table.said("opacity"), "Opacity $faded (40%)");
    let cell = table.cell("opacity");
    assert_eq!(cell.follows.as_deref(), Some("faded"));
    assert_eq!(&*cell.field().unwrap().typed, "$faded");
    // A step goes on from what the variable comes to.
    assert!(table.answer("opacity", &Did::By(-10.0)));
    assert_eq!(table.keys("one00001")["opacity"], json!(0.3));

    // From the list of variables, and back to what it came to.
    assert!(table.answer("opacity", &Did::Follow("faded".into())));
    assert_eq!(table.said("opacity"), "Opacity $faded (40%)");
    assert!(!table.cell("opacity").links().can_name);
    assert!(table.answer("opacity", &Did::Unfollow));
    assert_eq!(table.keys("one00001")["opacity"], json!(0.4));
}

#[test]
fn only_variables_that_fit_are_offered() {
    let mut table = table();
    let names = |table: &mut Table, cell: &str, words: &str| -> Vec<String> {
        let all = table.cell(cell).variables(words);
        all.iter()
            .map(|offer| format!("{} {}", offer.title, offer.note).trim().to_owned())
            .collect()
    };
    assert_eq!(names(&mut table, "opacity", ""), ["faded 0.4", "big 32"]);
    assert_eq!(names(&mut table, "opacity", "$b"), ["big 32"]);
    table.add("fill", "Add a fill");
    assert_eq!(
        names(&mut table, "fill.0", "$"),
        ["ink #111111", "paper #FFFFFF"]
    );
    let offers = table.cell("fill.0").variables("ink");
    assert_eq!(&*offers[0].words, "$ink");
    assert_eq!(offers[0].swatch.as_ref().unwrap().0.len(), 1);
    table.pick(&["txt00001"]);
    assert_eq!(names(&mut table, "text", "$"), ["due Due soon"]);
    // Something one only picks follows none.
    assert!(!table.cell("textAlign").can_follow());
    assert!(names(&mut table, "textAlign", "").is_empty());
}

#[test]
fn a_value_becomes_a_variable() {
    let mut table = table();
    table.pick(&["one00001"]);
    let can_name = |table: &mut Table| table.cell("opacity").links().can_name;
    assert!(can_name(&mut table));
    assert!(table.answer("opacity", &Did::Named(" $see through ".into())));
    assert_eq!(table.keys("one00001")["opacity"], "$see through");
    let var = table.doc.var("see through").unwrap();
    assert_eq!(var.value.type_name(), "number");
    assert_eq!(table.said("opacity"), "Opacity $see through (50%)");
    assert_eq!(table.made.last().unwrap(), "Made the variable see through");

    // Two can't have the same name.
    table.pick(&["two00001"]);
    assert!(table.answer("opacity", &Did::Named("faded".into())));
    assert_eq!(table.keys("two00001")["opacity"], json!(0.2));
    assert!(
        table.refused[0].contains("faded already"),
        "{:?}",
        table.refused
    );
    assert!(!table.answer("opacity", &Did::Named("  ".into())));
    // Nothing that is said has nothing to give.
    assert!(table.typed("opacity", ""));
    assert!(!can_name(&mut table));
    assert!(!table.answer("opacity", &Did::Named("more".into())));
}

#[test]
fn words_are_kept_as_they_are() {
    let mut table = table();
    table.pick(&["txt00001"]);
    let words = |table: &Table| table.keys("txt00001")["text"].clone();
    assert!(table.typed("text", "$5 a month"));
    assert_eq!(words(&table), "$5 a month");
    assert_eq!(table.said("text"), "$5 a month");
    assert_eq!(table.cell("text").follows, None);
    assert!(table.typed("text", "$due"));
    assert_eq!(words(&table), json!({"var": "due"}));
    assert_eq!(table.said("text"), "$due (Due soon)");
    assert!(table.answer("text", &Did::Unfollow));
    assert_eq!(words(&table), "Due soon");
    // One that is gone stays what it is.
    let gone = map(&json!({"text": {"var": "gone"}}));
    table.edit(|draft| draft.update(&"txt00001".parse().unwrap(), &gone));
    assert_eq!(table.said("text"), "$gone (not found)");
    assert!(table.typed("text", "$gone"));
    assert_eq!(words(&table), json!({"var": "gone"}));
    assert!(table.typed("text", "Two\nlines "));
    assert_eq!(words(&table), "Two\nlines ");
    assert!(table.typed("text", ""));
    assert_eq!(words(&table), Json::Null);
}

#[test]
fn colours_are_read_the_way_people_write_them() {
    let mut table = table();
    table.pick(&["txt00001"]);
    table.edit(|draft| {
        let shadow = json!({"effects": [{"effect": "shadow", "blur": 4, "color": "#00000040"}]});
        draft.update(&"txt00001".parse().unwrap(), &map(&shadow))
    });
    let color = |table: &Table| table.keys("txt00001")["effects"][0]["color"].clone();
    for (typed, kept) in [
        ("#ff8800", "#FF8800"),
        ("ff8800", "#FF8800"),
        ("f80", "#FF8800"),
        ("rebeccapurple", "#663399"),
        ("rgb(0 128 255 / 50%)", "#0080FF80"),
        ("$ink", "$ink"),
    ] {
        assert!(table.typed("effects.0.color", typed), "{typed}");
        assert_eq!(color(&table), kept, "{typed}");
    }
    assert_eq!(table.said("effects.0.color"), "$ink (#111111)");
    assert!(!table.typed("effects.0.color", "reddish"));
    // The colour of a shadow nobody gave one.
    assert!(table.typed("effects.0.color", ""));
    assert_eq!(table.said("effects.0.color"), "#00000040");
}

#[test]
fn switches_picks_and_buttons() {
    let mut table = Table::new(&[
        json!({"id": "one00001", "type": "frame", "layout": "row", "children": [
            {"id": "lab00001", "type": "text", "text": "Rent"},
            {"id": "lab00002", "type": "text", "text": "Water", "textAlign": "center"},
        ]}),
    ]);
    table.pick(&["one00001"]);
    assert_eq!(table.said("wrap"), "Go on in a new row when it is full [ ]");
    assert!(table.answer("wrap", &Did::Switched(true)));
    assert_eq!(table.keys("one00001")["wrap"], true);
    assert_eq!(table.said("wrap"), "Go on in a new row when it is full [x]");
    assert!(!table.typed("wrap", "yes"));

    assert!(table.answer("blend", &Did::Chose(1)));
    let blend = table.keys("one00001")["blend"].clone();
    assert_ne!(blend, Json::Null);
    assert!(table.answer("blend", &Did::Chose(0)));
    assert_eq!(table.keys("one00001")["blend"], Json::Null);
    assert!(!table.answer("blend", &Did::Chose(99)));

    table.pick(&["lab00001", "lab00002"]);
    assert_eq!(table.said("textAlign"), "<>");
    assert!(table.answer("textAlign", &Did::Chose(2)));
    assert_eq!(table.said("textAlign"), "<To the right>");
    assert_eq!(table.keys("lab00001")["textAlign"], "right");
    let Shows::Buttons(buttons) = table.cell("textAlign").shows else {
        panic!("not buttons");
    };
    assert_eq!(buttons.len(), 4);
}

#[test]
fn a_toggle_follows_a_variable() {
    let mut table = table();
    table.pick(&["txt00001"]);
    let slant = map(&json!({"mask": "$is slanted"}));
    table.edit(|draft| draft.update(&"txt00001".parse().unwrap(), &slant));
    assert_eq!(table.said("mask"), "Shows others only where it is $[x]");
    assert_eq!(table.cell("mask").variables("").len(), 1);
    assert!(table.answer("mask", &Did::Switched(false)));
    assert_eq!(table.keys("txt00001")["mask"], Json::Null);
}

#[test]
fn a_variable_has_the_value_of_the_theme_around_a_layer() {
    let mut table = table();
    table.edit(|draft| -> Result<(), EditError> {
        let night = json!({"id": "nig00001", "type": "frame", "y": 300, "theme": {"mode": "dark"},
            "children": [{"id": "txt00002", "type": "text", "text": "Rent", "fill": "$ink"}]});
        draft.insert_json(&"page0001".parse().unwrap(), zoba_doc::At::End, &night)?;
        draft.update(&"txt00001".parse().unwrap(), &map(&json!({"fill": "$ink"})))
    });
    table.pick(&["txt00001"]);
    assert_eq!(table.said("fill.0"), "$ink (#111111), 100%");
    table.pick(&["txt00002"]);
    assert_eq!(table.said("fill.0"), "$ink (#EEEEEE), 100%");
    // Letting go of it keeps the colour that was seen.
    assert!(table.answer("fill.0", &Did::Unfollow));
    assert_eq!(table.keys("txt00002")["fill"], "#EEEEEE");
}

#[test]
fn nothing_can_be_linked_where_there_is_nothing_to_link() {
    let mut table = table();
    table.pick(&["one00001"]);
    assert_eq!(table.cell("rotate").links(), Links::default());
    assert!(!table.answer("rotate", &Did::Unfollow));
    assert!(!table.answer("rotate", &Did::Promised("Angle".into())));
    assert!(!table.answer("blend", &Did::Named("mix".into())));
    // Nothing to reset, nothing done.
    assert!(table.answer("rotate", &Did::Reset));
    assert!(table.made.is_empty());
}
