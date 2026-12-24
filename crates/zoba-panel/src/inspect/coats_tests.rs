//
//  Zoba
//  coats_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what layers are painted with.

use serde_json::{Value as Json, json};
use zoba_doc::{FillKind, testing::map};
use zoba_file::Asset;

use crate::{
    inspect::{Coat, Did, Shows},
    testing::Table,
};

fn table(fill: &Json) -> Table {
    let mut table = Table::new(&[
        json!({"id": "one00001", "type": "rect", "w": 50, "h": 40, "fill": fill}),
        json!({"id": "txt00001", "type": "text", "text": "Rent", "y": 90}),
    ]);
    let vars = map(&json!({"ink": "#111111", "faded": 0.5}));
    table.edit(|draft| draft.set_vars(&vars));
    table.pick(&["one00001"]);
    table
}

fn fill(table: &Table) -> Json {
    table.keys("one00001")["fill"].clone()
}

fn coat(table: &mut Table, id: &str) -> Coat {
    match table.cell(id).shows {
        Shows::Coat(coat) => coat,
        shows => panic!("{shows:?}"),
    }
}

#[test]
fn a_colour_stays_as_solid_as_it_was() {
    let mut table = table(&json!("#FF000080"));
    assert_eq!(table.said("fill.0"), "#FF0000, 50%");
    assert!(table.typed("fill.0", "00f"));
    assert_eq!(fill(&table), "#0000FF80");
    // Unless it says so itself.
    assert!(table.typed("fill.0", "#0000FF40"));
    assert_eq!(table.said("fill.0"), "#0000FF, 25%");
    // A variable says nothing about that.
    assert!(table.typed("fill.0", "$ink"));
    assert_eq!(
        fill(&table),
        json!({"color": "$ink", "opacity": 0.25098, "paint": "solid"})
    );
    assert_eq!(table.said("fill.0"), "$ink (#111111), 25%");
    assert!(table.answer("fill.0", &Did::Share("100".into())));
    assert_eq!(fill(&table), "$ink");
    assert!(!table.typed("fill.0", "$nothing"));
    assert!(!table.typed("fill.0", "bluish"));
}

#[test]
fn how_solid_a_coat_is() {
    let mut table = table(&json!("#FF0000"));
    let share = |table: &mut Table, words: &str| {
        assert!(table.answer("fill.0", &Did::Share(words.into())), "{words}");
    };
    share(&mut table, "50%");
    assert_eq!(fill(&table), "#FF000080");
    share(&mut table, "/2");
    assert_eq!(fill(&table), "#FF000040");
    assert!(table.answer("fill.0", &Did::ShareBy(-90.0)));
    assert_eq!(fill(&table), "#FF000000");
    share(&mut table, "200");
    assert_eq!(fill(&table), "#FF0000");
    assert!(!table.answer("fill.0", &Did::Share("half".into())));
    // Everything that isn't one plain colour says it beside the paint.
    let gradient = json!({"paint": "linear", "stops": [["#FF0000", 0], ["#0000FF", 1]]});
    let keys = map(&json!({"fill": gradient}));
    table.edit(|draft| draft.update(&"one00001".parse().unwrap(), &keys));
    share(&mut table, "30");
    assert_eq!(fill(&table)["opacity"], json!(0.3));
    assert_eq!(table.said("fill.0"), "Gradient, 30%");
}

#[test]
fn coats_are_added_hidden_moved_and_removed() {
    let mut table = table(&Json::Null);
    assert!(table.panel().cell("fill.0").is_none());
    table.add("fill", "Add a fill");
    assert_eq!(fill(&table), "#D9DCE0");
    // One over another lets it through.
    table.add("fill", "Add a fill");
    assert_eq!(fill(&table), json!(["#D9DCE0", "#00000033"]));
    let panel = table.panel();
    let ids: Vec<&str> = panel
        .section("fill")
        .unwrap()
        .cells
        .iter()
        .map(|cell| &*cell.id)
        .collect();
    // The one on top comes first.
    assert_eq!(ids, ["fill.1", "fill.0"]);
    assert!(table.answer("fill.0", &Did::Moved(1)));
    assert_eq!(fill(&table), json!(["#00000033", "#D9DCE0"]));
    assert!(!table.answer("fill.1", &Did::Moved(1)));
    assert!(!table.answer("fill.0", &Did::Moved(-1)));

    assert!(!coat(&mut table, "fill.1").is_hidden);
    assert!(table.answer("fill.1", &Did::Switched(false)));
    assert!(coat(&mut table, "fill.1").is_hidden);
    assert_eq!(table.said("fill.1"), "#D9DCE0, 100% hidden");
    // It stays hidden when its colour changes.
    assert!(table.typed("fill.1", "#FF0000"));
    assert!(coat(&mut table, "fill.1").is_hidden);
    assert!(table.answer("fill.1", &Did::Switched(true)));
    assert_eq!(fill(&table), json!(["#00000033", "#FF0000"]));

    assert!(table.answer("fill.0", &Did::Removed));
    assert_eq!(fill(&table), "#FF0000");
    // An empty field takes it away as well.
    assert!(table.typed("fill.0", ""));
    assert_eq!(fill(&table), Json::Null);
}

#[test]
fn words_without_a_fill_say_so() {
    let mut table = table(&Json::Null);
    table.pick(&["txt00001"]);
    // Nobody said it is black, but it is.
    assert_eq!(table.said("fill.0"), "#000000, 100%");
    assert!(table.answer("fill.0", &Did::Removed));
    assert_eq!(table.keys("txt00001")["fill"], json!([]));
    assert!(table.panel().cell("fill.0").is_none());
}

#[test]
fn other_paints_are_called_by_their_kind() {
    let mut table = table(&json!("#FF0000"));
    let photo = table.edited(|draft| {
        let asset = Asset {
            id: "sea-0a1b2c".parse().unwrap(),
            mime: "image/png".into(),
            size: Some((4, 4)),
            data: zoba_file::AssetData::Bytes(vec![1, 2, 3].into()),
            extra: None,
        };
        Ok(draft.add_asset(asset))
    });
    let stops = json!([["#FF0000", 0], ["$ink", 1]]);
    for (paint, said) in [
        (json!({"paint": "linear", "stops": stops}), "Gradient, 100%"),
        (
            json!({"paint": "radial", "stops": stops}),
            "Ring gradient, 100%",
        ),
        (
            json!({"paint": "angular", "stops": stops}),
            "Round gradient, 100%",
        ),
        (
            json!({"paint": "image", "asset": photo.as_str()}),
            "Picture (sea), 100%",
        ),
        (
            json!({"paint": "mesh", "columns": 2, "rows": 2,
            "colors": ["#FF0000", "#00FF00", "#0000FF", "#FFFFFF"]}),
            "Mesh, 100%",
        ),
    ] {
        let keys = map(&json!({"fill": paint}));
        table.edit(|draft| draft.update(&"one00001".parse().unwrap(), &keys));
        assert_eq!(table.said("fill.0"), said);
        let own = coat(&mut table, "fill.0");
        assert_eq!(own.field.swatch.unwrap().0.len(), 1, "{said}");
        assert_eq!(own.coat.unwrap().at, 0);
    }
    // A plain colour or a variable takes its place.
    assert!(table.answer("fill.0", &Did::Follow("ink".into())));
    assert_eq!(fill(&table), "$ink");
    let swatch = coat(&mut table, "fill.0").field.swatch.unwrap();
    assert!(matches!(swatch.0[0].kind, FillKind::Solid(color) if color.r == 0x11));
}

#[test]
fn layers_with_other_fills_have_none_in_common() {
    let mut table = table(&json!(["#FF0000", "#00000033"]));
    table.pick(&["one00001", "txt00001"]);
    let panel = table.panel();
    let section = panel.section("fill").unwrap();
    assert_eq!(&*section.cells[0].label, "Filled differently");
    // Adding one still works.
    table.add("fill", "Add a fill");
    assert_eq!(fill(&table).as_array().unwrap().len(), 3);
    assert_eq!(
        table.keys("txt00001")["fill"],
        json!(["#000000", "#00000033"])
    );
    // With as many of the same kind, each keeps what isn't changed.
    table.edit(|draft| {
        draft.update(
            &"one00001".parse().unwrap(),
            &map(&json!({"fill": "#FF000080"})),
        )?;
        draft.update(
            &"txt00001".parse().unwrap(),
            &map(&json!({"fill": "#00FF00"})),
        )
    });
    assert_eq!(table.said("fill.0"), "Mixed, Mixed");
    assert_eq!(coat(&mut table, "fill.0").coat, None);
    assert!(table.answer("fill.0", &Did::Share("*0.5".into())));
    assert_eq!(fill(&table), "#FF000040");
    assert_eq!(table.keys("txt00001")["fill"], "#00FF0080");
    assert!(table.typed("fill.0", "#0000FF"));
    assert_eq!(fill(&table), "#0000FF40");
    // The colour is the same, and how solid it is isn't.
    assert_eq!(table.said("fill.0"), "#0000FF, Mixed");
    assert_eq!(coat(&mut table, "fill.0").field.swatch.unwrap().0.len(), 1);
}

#[test]
fn borders_have_a_width_a_side_and_dashes() {
    let mut table = table(&json!("#FFFFFF"));
    let stroke = |table: &Table| table.keys("one00001")["stroke"].clone();
    table.add("border", "Add a border");
    assert_eq!(stroke(&table), json!({"paint": "#000000", "width": 1}));
    assert_eq!(table.said("stroke.0.width"), "Width 1");
    assert!(table.typed("stroke.0.width", "2"));
    assert!(table.typed("stroke.0.paint.0", "$ink"));
    assert!(table.answer("stroke.0.align", &Did::Chose(1)));
    assert_eq!(
        stroke(&table),
        json!({"paint": "$ink", "width": 2, "align": "center"})
    );
    // Only what has ends says how these look.
    assert!(table.panel().cell("stroke.0.cap").is_none());
    assert_eq!(table.said("stroke.0.dash"), "Dashes");
    assert!(table.typed("stroke.0.dash", "6 4"));
    assert_eq!(stroke(&table)["dash"], json!([6, 4]));
    assert!(table.answer("stroke.0.cap", &Did::Chose(1)));
    assert_eq!(table.said("stroke.0.cap"), "Ends [Round]");
    assert!(table.answer("stroke.0.join", &Did::Chose(2)));
    assert_eq!(stroke(&table)["join"], "bevel");
    assert!(table.typed("stroke.0.dash", ""));
    assert_eq!(stroke(&table)["dash"], Json::Null);
    // Sides of their own.
    assert!(table.typed("stroke.0.width", "0, 0, 1, 0"));
    assert_eq!(stroke(&table)["width"], json!([0, 0, 1, 0]));

    table.add("border", "Add a border");
    assert_eq!(stroke(&table).as_array().unwrap().len(), 2);
    let own = coat(&mut table, "stroke.1.paint.0").coat.unwrap();
    assert_eq!((own.border, own.at), (Some(1), 0));
    // The last paint takes its border with it.
    assert!(table.answer("stroke.1.paint.0", &Did::Removed));
    assert!(table.answer("stroke.0.paint.0", &Did::Removed));
    assert_eq!(stroke(&table), Json::Null);
}

#[test]
fn a_line_has_its_border_in_the_middle() {
    let mut table = Table::new(&[
        json!({"id": "lin00001", "type": "path", "d": "M0 0 L10 10", "w": 10, "h": 10}),
        json!({"id": "one00001", "type": "rect", "x": 50, "w": 50, "h": 40,
            "stroke": ["#FF0000", "#00FF00"]}),
    ]);
    table.pick(&["lin00001"]);
    table.add("border", "Add a border");
    assert_eq!(table.keys("lin00001")["stroke"]["align"], "center");
    assert_eq!(table.said("stroke.0.cap"), "Ends [Cut off]");
    table.pick(&["lin00001", "one00001"]);
    let panel = table.panel();
    let section = panel.section("border").unwrap();
    assert_eq!(&*section.cells[0].label, "They have different borders");
}

#[test]
fn a_variable_that_is_gone_says_so() {
    let mut table = table(&json!("#FF0000"));
    table.typed("fill.0", "$ink");
    table.edit(|draft| draft.remove_var("ink"));
    // One that is taken away leaves its value behind.
    assert_eq!(fill(&table), "#111111");
    let gone = map(&json!({"fill": {"paint": "solid", "color": "$gone", "opacity": 0.5}}));
    table.edit(|draft| draft.update(&"one00001".parse().unwrap(), &gone));
    assert_eq!(table.said("fill.0"), "$gone (not found), 50%");
    // There is nothing to keep.
    assert!(!table.answer("fill.0", &Did::Unfollow));
}
