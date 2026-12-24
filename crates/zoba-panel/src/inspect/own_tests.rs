//
//  Zoba
//  own_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use serde_json::json;
use zoba_doc::testing::map;

use super::*;
use crate::{inspect::Did, testing::Table};

/// A design with nothing on it but variables.
fn table() -> Table {
    let mut table = Table::new(&[]);
    let vars = json!({"ink": "#17231F", "soft": "$ink", "gap": 8});
    table.edit(|draft| draft.set_vars(&map(&vars)));
    table
}

fn background(table: &Table) -> Json {
    let page = &table.doc.pages()[0];
    let own = page.background.clone();
    own.map_or(Json::Null, |own| zoba_file::VarValue::Color(own).to_json())
}

#[test]
fn a_page_gets_a_background() {
    let mut table = table();
    assert_eq!(table.said("page.background"), "Background  (None)");
    assert!(!table.cell("page.background").can_go);
    assert!(table.typed("page.background", "#f4f6f3"));
    assert_eq!(background(&table), "#F4F6F3");
    assert_eq!(table.said("page.background"), "Background #F4F6F3");
    assert!(table.typed("page.background", "$ink"));
    assert_eq!(background(&table), "$ink");
    assert_eq!(table.said("page.background"), "Background $ink (#17231F)");
    assert!(!table.typed("page.background", "$nope"));
    assert!(!table.typed("page.background", "greenish"));
    assert!(table.answer("page.background", &Did::Unfollow));
    assert_eq!(background(&table), "#17231F");
    assert!(table.answer("page.background", &Did::Follow("soft".into())));
    assert_eq!(background(&table), "$soft");
    // Numbers aren't for this.
    assert_eq!(table.follows("page.background"), ["ink", "soft"]);
    assert!(table.answer("page.background", &Did::Removed));
    assert_eq!(background(&table), Json::Null);
    assert!(table.typed("page.background", "white"));
    assert!(table.typed("page.background", " "));
    assert_eq!(background(&table), Json::Null);
}

#[test]
fn a_background_becomes_a_variable() {
    let mut table = table();
    assert!(!table.cell("page.background").links().can_name);
    table.typed("page.background", "#F4F6F3");
    assert!(table.cell("page.background").links().can_name);
    assert!(!table.answer("page.background", &Did::Named(" ".into())));
    table.answer("page.background", &Did::Named("ink".into()));
    assert_eq!(table.refused.len(), 1, "there is one by that name");
    table.answer("page.background", &Did::Named("$paper".into()));
    assert_eq!(background(&table), "$paper");
    let paper = table.doc.var("paper").unwrap().value.to_json();
    assert_eq!(paper, "#F4F6F3");
    assert!(!table.cell("page.background").links().can_name);
}

#[test]
fn the_box_changes_its_colour() {
    let mut table = table();
    let dab = |table: &mut Table| table.cell("page.background").dab().unwrap();
    // One that isn't there yet starts from white.
    assert_eq!(dab(&mut table).shade.color, FIRST);
    table.typed("page.background", "#FF000080");
    let own = dab(&mut table);
    assert_eq!(own.shade.color.to_string(), "#FF000080");
    assert_eq!(own.shade.follows, None);
    let answer = |table: &mut Table, id: &str, did: Did| {
        let own = dab(table).panel.cell(id).unwrap().write(&did);
        own.is_some_and(|change| {
            change.make(&mut table.hand);
            table.take_in();
            true
        })
    };
    let tint = own.panel.cell("paint.tint").unwrap().field().unwrap();
    assert_eq!(&*tint.text, "#FF0000");
    // It stays as solid as it was, unless somebody says so.
    let typed = |words: &str| Did::Typed(words.to_owned());
    assert!(answer(&mut table, "paint.tint", typed("#00FF00")));
    assert_eq!(background(&table), "#00FF0080");
    assert!(answer(&mut table, "paint.tint", typed("#00FF0040")));
    assert_eq!(background(&table), "#00FF0040");
    let dyed = Did::Dyed(Color::rgb(1, 2, 3));
    assert!(answer(&mut table, "paint.tint", dyed));
    assert_eq!(background(&table), "#010203");
    assert!(answer(&mut table, "paint.solid", typed("50")));
    assert_eq!(background(&table), "#01020380");
    assert!(answer(&mut table, "paint.solid", Did::By(-10.0)));
    assert_eq!(background(&table), "#01020366");
    assert!(!answer(&mut table, "paint.solid", typed("half")));
    assert!(!answer(&mut table, "paint.solid", Did::Removed));
    assert!(answer(&mut table, "paint.tint", Did::Follow("ink".into())));
    assert_eq!(dab(&mut table).shade.follows, Some("ink".into()));
}

#[test]
fn a_change_is_shown_before_it_is_made() {
    let mut table = table();
    let cell = table.cell("page.background");
    for color in [Color::rgb(1, 1, 1), Color::rgb(2, 2, 2)] {
        let change = cell.write(&Did::Dyed(color)).unwrap();
        assert!(change.try_out(&mut table.hand));
        let shown = Json::Array(vec![json!(table.said("page.background"))]);
        assert_eq!(shown, json!([format!("Background {color}")]));
    }
    assert_eq!(background(&table), Json::Null);
    table.hand.keep_tried();
    table.take_in();
    assert_eq!(background(&table), "#020202");
    assert_eq!(table.made, ["Changed the page's background"]);
}
