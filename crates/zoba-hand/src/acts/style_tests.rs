//
//  Zoba
//  style_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for changing what layers look like.

use serde_json::{Value as Json, json};
use zoba_doc::testing::{map, path};

use crate::{Act, Step, testing::Table};

fn act(table: &mut Table, act: Act) {
    table.hand.act(act);
    table.take_in();
}

fn set(table: &mut Table, keys: Json) {
    table.hand.set("the look", &map(&keys));
    table.take_in();
}

fn words() -> Table {
    Table::new(&[
        json!({"id": "plain001", "type": "text", "text": "Rent is due", "size": 20}),
        json!({"id": "mixed001", "type": "text", "y": 100, "runs": [
            {"text": "Due "}, {"text": "Friday", "weight": 700, "size": 30, "fill": "#FF0000"},
        ]}),
        json!({"id": "box00001", "type": "rect", "y": 200, "w": 50, "h": 50, "fill": "#00FF00"}),
    ])
}

#[test]
fn keys_are_set_on_everything_that_is_selected() {
    let mut table = words();
    table.pick(&["plain001", "mixed001", "box00001"]);
    set(&mut table, json!({"fill": "#0000FF", "opacity": 0.5}));
    assert_eq!(table.made, ["Changed the look of 3 layers"]);
    for id in ["plain001", "mixed001", "box00001"] {
        assert_eq!(table.keys(id)["fill"], "#0000FF");
        assert_eq!(table.keys(id)["opacity"], 0.5);
    }
    // Words that had a colour of their own have this one now too.
    assert_eq!(
        table.keys("mixed001")["runs"],
        json!([{"text": "Due "}, {"text": "Friday", "size": 30, "weight": 700}])
    );
    set(&mut table, json!({"size": 12, "weight": 400}));
    assert_eq!(table.keys("mixed001")["text"], "Due Friday");
    assert!(table.keys("mixed001").get("runs").is_none());
    table.pick(&[]);
    set(&mut table, json!({"size": 12}));
    assert_eq!(table.made.len(), 2);
}

#[test]
fn keys_are_set_on_the_words_that_are_selected() {
    let mut table = words();
    table.hand.write_in(&path("plain001"));
    table.hand.step(Step::Start, false);
    table.hand.step(Step::WordRight, true);
    set(&mut table, json!({"fill": "#0000FF", "opacity": 0.5}));
    assert_eq!(
        table.keys("plain001")["runs"],
        json!([{"text": "Rent", "fill": "#0000FF"}, {"text": " is due"}])
    );
    assert_eq!(table.keys("plain001")["opacity"], 0.5, "all of it");
    assert!(table.hand.is_typing());
    act(&mut table, Act::Bold);
    act(&mut table, Act::Underline);
    assert_eq!(
        table.keys("plain001")["runs"][0],
        json!({"text": "Rent", "fill": "#0000FF", "weight": 700, "underline": true})
    );
    act(&mut table, Act::Bold);
    assert_eq!(
        table.keys("plain001")["runs"][0],
        json!({"text": "Rent", "fill": "#0000FF", "weight": 400, "underline": true})
    );
    act(&mut table, Act::Larger);
    assert_eq!(table.keys("plain001")["runs"][0]["size"], 21);
    act(&mut table, Act::TextCenter);
    assert_eq!(table.keys("plain001")["textAlign"], "center");
    assert!(table.hand.is_typing());
    // Where nothing is selected, it is for what is typed next.
    table.hand.step(Step::End, false);
    act(&mut table, Act::Larger);
    act(&mut table, Act::Larger);
    table.hand.write("!");
    table.take_in();
    let runs = &table.keys("plain001")["runs"];
    assert_eq!(runs[2], json!({"text": "!", "size": 22}));
}

#[test]
fn letters_are_switched() {
    let mut table = words();
    table.pick(&["plain001", "mixed001", "box00001"]);
    act(&mut table, Act::Bold);
    assert_eq!(table.keys("plain001")["weight"], 700);
    assert_eq!(table.keys("mixed001")["weight"], 700);
    assert!(table.keys("box00001").get("weight").is_none());
    assert_eq!(table.picked().len(), 3, "the selection stays");
    act(&mut table, Act::Bold);
    for id in ["plain001", "mixed001"] {
        let weight = table.keys(id).get("weight").cloned();
        assert!(weight.is_none_or(|weight| weight == 400), "{id}");
    }
    act(&mut table, Act::Italic);
    act(&mut table, Act::Strike);
    assert_eq!(table.keys("mixed001")["italic"], true);
    assert_eq!(table.keys("mixed001")["strike"], true);
    act(&mut table, Act::TextRight);
    act(&mut table, Act::TextJustify);
    act(&mut table, Act::TextLeft);
    let align = table.keys("plain001").get("textAlign").cloned();
    assert!(align.is_none_or(|align| align == "left"));
}

#[test]
fn letters_grow_each_as_they_are() {
    let mut table = words();
    table.pick(&["plain001", "mixed001", "box00001"]);
    act(&mut table, Act::Larger);
    assert_eq!(table.keys("plain001")["size"], 21);
    assert_eq!(table.keys("mixed001")["size"], 17);
    assert_eq!(table.keys("mixed001")["runs"][1]["size"], 31);
    act(&mut table, Act::Smaller);
    act(&mut table, Act::Smaller);
    assert_eq!(table.keys("mixed001")["size"], 15);
    assert_eq!(table.keys("mixed001")["runs"][1]["size"], 29);
    table.pick(&["box00001"]);
    let before = table.made.len();
    act(&mut table, Act::Larger);
    assert_eq!(table.made.len(), before);
}

#[test]
fn fill_and_border_change_places() {
    let mut table = Table::new(&[
        json!({"id": "both0001", "type": "rect", "w": 9, "h": 9, "fill": "#111111", "stroke": {"paint": "#222222", "width": 3, "align": "center"}}),
        json!({"id": "fill0001", "type": "rect", "w": 9, "h": 9, "fill": "#111111"}),
        json!({"id": "line0001", "type": "rect", "w": 9, "h": 9, "stroke": "#222222"}),
        json!({"id": "text0001", "type": "text", "text": "a"}),
    ]);
    table.pick(&["both0001", "fill0001", "line0001", "text0001"]);
    act(&mut table, Act::SwapPaints);
    let both = table.keys("both0001");
    assert_eq!(both["fill"], "#222222");
    assert_eq!(both["stroke"]["paint"], "#111111");
    assert_eq!(both["stroke"]["width"], 3);
    let fill = table.keys("fill0001");
    assert!(fill.get("fill").is_none());
    assert!(fill.contains_key("stroke"));
    let line = table.keys("line0001");
    assert_eq!(line["fill"], "#222222");
    assert!(line.get("stroke").is_none());
    let text = table.keys("text0001");
    assert_eq!(
        text["fill"],
        json!([]),
        "words without a fill would be black"
    );
    assert!(text.contains_key("stroke"));
    act(&mut table, Act::SwapPaints);
    assert_eq!(table.keys("both0001")["fill"], "#111111");
    assert_eq!(table.keys("fill0001")["fill"], "#111111");
    act(&mut table, Act::NoFill);
    act(&mut table, Act::NoBorder);
    for id in ["both0001", "fill0001", "line0001"] {
        assert!(table.keys(id).get("fill").is_none(), "{id}");
        assert!(table.keys(id).get("stroke").is_none(), "{id}");
    }
    assert_eq!(table.keys("text0001")["fill"], json!([]));
}

#[test]
fn a_look_is_tried_before_it_is_kept() {
    let mut table = words();
    table.pick(&["box00001"]);
    let look = |table: &mut Table, keys: Json| table.hand.try_set("the fill", &map(&keys));
    look(&mut table, json!({"fill": "#111111"}));
    look(&mut table, json!({"fill": "#222222"}));
    assert!(table.hand.deeds().is_empty(), "nothing is made yet");
    let shown = |table: &Table| {
        let doc = table.hand.view().doc();
        doc.layer(path("box00001").first()).unwrap().to_json()["fill"].clone()
    };
    assert_eq!(shown(&table), "#222222");
    // Somebody else changes something in the meantime.
    table.edit(|draft| draft.update(&path("plain001"), &map(&json!({"x": 5}))));
    assert_eq!(shown(&table), "#222222");
    table.hand.keep_tried();
    table.take_in();
    assert_eq!(table.made, ["Changed the fill of a rectangle"]);
    assert_eq!(table.keys("box00001")["fill"], "#222222");
    assert_eq!(table.keys("plain001")["x"], 5);
    look(&mut table, json!({"fill": "#333333"}));
    table.hand.cancel();
    assert_eq!(shown(&table), "#222222");
    table.hand.keep_tried();
    look(&mut table, json!({"fill": "no colour"}));
    table.take_in();
    assert_eq!(table.refused.len(), 1);
    assert_eq!(table.made.len(), 1);
}

#[test]
fn a_look_is_tried_on_the_words_that_are_selected() {
    let mut table = words();
    table.hand.write_in(&path("plain001"));
    table.hand.step(Step::Start, false);
    table.hand.step(Step::WordRight, true);
    for color in ["#111111", "#222222", "#333333"] {
        table
            .hand
            .try_set("the fill", &map(&json!({"fill": color})));
    }
    table.hand.keep_tried();
    table.take_in();
    assert_eq!(
        table.keys("plain001")["runs"],
        json!([{"text": "Rent", "fill": "#333333"}, {"text": " is due"}])
    );
    assert_eq!(table.made.len(), 1);
}

#[test]
fn a_look_goes_from_one_layer_to_others() {
    let mut table = Table::new(&[
        json!({"id": "from0001", "type": "text", "text": "a", "size": 30, "weight": 600, "fill": "#123456", "opacity": 0.5}),
        json!({"id": "text0001", "type": "text", "text": "b", "tracking": 2, "raise": 1, "runs": [{"text": "b"}, {"text": "c", "size": 9}]}),
        json!({"id": "rect0001", "type": "rect", "w": 9, "h": 9, "radius": 4, "stroke": "#000000"}),
        json!({"id": "plain001", "type": "text", "text": "d"}),
    ]);
    table.pick(&["from0001"]);
    let look = table.hand.look().unwrap();
    table.pick(&["text0001", "rect0001"]);
    assert!(table.hand.wear(&look));
    table.take_in();
    let text = table.keys("text0001");
    assert_eq!(
        (&text["size"], &text["weight"], &text["fill"]),
        (&json!(30), &json!(600), &json!("#123456"))
    );
    assert_eq!(text["text"], "bc", "one style for all of it");
    assert!(text.get("tracking").is_none() && text.get("raise").is_none());
    let rect = table.keys("rect0001");
    assert_eq!(
        (&rect["fill"], &rect["opacity"]),
        (&json!("#123456"), &json!(0.5))
    );
    assert!(rect.get("stroke").is_none() && rect.get("radius").is_none());
    assert!(rect.get("size").is_none());
    // Black words make black shapes.
    table.pick(&["plain001"]);
    let look = table.hand.look().unwrap();
    table.pick(&["rect0001"]);
    assert!(table.hand.wear(&look));
    table.take_in();
    assert_eq!(table.keys("rect0001")["fill"], "#000000");
    // And shapes leave letters as they are.
    let look = table.hand.look().unwrap();
    table.pick(&["text0001"]);
    assert!(table.hand.wear(&look));
    table.take_in();
    assert_eq!(table.keys("text0001")["size"], 30);
    assert!(!table.hand.wear("not a design"));
    table.pick(&[]);
    assert!(table.hand.look().is_none());
    assert!(table.hand.wear(&look), "there is only nothing to change");
}

#[test]
fn a_look_brings_its_colours_to_another_design() {
    let mut table = words();
    table.edit(|draft| draft.set_vars(&map(&json!({"brand": "#2F9E80"}))));
    table.pick(&["box00001"]);
    set(&mut table, json!({"fill": "$brand"}));
    let look = table.hand.look().unwrap();
    let mut other = Table::new(&[json!({"id": "else0001", "type": "rect", "w": 9, "h": 9})]);
    other.doc = {
        let own = zoba_file::read(
            &zoba_file::write(&other.doc.to_file(|_| true))
                .replace(&other.doc.id().to_string(), "0therd0c"),
        );
        zoba_doc::Document::from_file(own.unwrap().file)
    };
    other.hand.meet(2, &other.doc);
    other.pick(&["else0001"]);
    assert!(other.hand.wear(&look));
    other.take_in();
    assert_eq!(other.keys("else0001")["fill"], "$brand");
    assert!(other.doc.var("brand").is_some());
    assert_eq!(other.doc.layer_count(), 1, "nothing else is left behind");
}
