//
//  Zoba
//  expand_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::{collections::BTreeMap, sync::Arc};

use serde_json::{Value as Json, json};

use super::*;
use crate::{
    At, Draft,
    testing::{PAGE, blank, design, id, map, path},
};

/// A row with a label, an amount and an icon, as a component.
fn row() -> Json {
    json!({
        "id": "r0w00001", "type": "frame", "name": "Bill row", "component": true, "layout": "row", "gap": 8, "fill": "#FFFFFF",
        "props": {"label": "Label", "amount": "Amount"},
        "children": [
            {"id": "ic0n0001", "type": "icon", "name": "Icon", "icon": "house"},
            {"id": "lab00001", "type": "text", "name": "Label", "text": "Rent", "fill": "#17231F"},
            {"id": "am0unt01", "type": "text", "name": "Amount", "text": "$450.00"},
        ]
    })
}

fn used(uses: Json) -> Document {
    design(&[row(), uses])
}

fn whole<'a>(doc: &'a Document, of: &str) -> Part<'a> {
    expand(doc, id(of)).expect("a layer that is there")
}

fn part<'p, 'a>(whole: &'p Part<'a>, at: &str) -> &'p Part<'a> {
    whole
        .find(&path(at))
        .unwrap_or_else(|| panic!("no part {at}"))
}

fn shows(part: &Part<'_>, key: Key) -> Json {
    part.layer.get(key).map_or(Json::Null, Value::to_json)
}

#[test]
fn a_use_shows_the_component() {
    let doc = used(json!({"id": "use00001", "type": "use", "of": "Bill row", "x": 40}));
    let whole = whole(&doc, "use00001");
    assert_eq!(whole.path, path("use00001"));
    assert_eq!(whole.layer.id, id("use00001"));
    assert_eq!(whole.layer.kind, Kind::Frame);
    assert_eq!(whole.layer.name(), "Bill row");
    assert_eq!(whole.of, Some(id("r0w00001").into()));
    assert_eq!(shows(&whole, Key::X), json!(40));
    assert_eq!(shows(&whole, Key::Gap), json!(8));
    assert_eq!(
        shows(&whole, Key::Component),
        Json::Null,
        "a use isn't a component itself"
    );
    let names: Vec<&str> = whole
        .children
        .iter()
        .map(|part| part.layer.name())
        .collect();
    assert_eq!(names, ["Icon", "Label", "Amount"]);
    assert_eq!(whole.children[1].path, path("use00001/lab00001"));
    assert_eq!(whole.problems, []);
}

#[test]
fn a_use_changes_what_it_says_and_nothing_else() {
    let doc = used(json!({
        "id": "use00001", "type": "use", "of": "Bill row", "fill": "#EEEEEE", "name": "Rent row",
        "set": {"label": "School fees"}, "override": {"Amount": {"fill": "#C8452F", "hidden": true}}
    }));
    let shown = whole(&doc, "use00001");
    assert_eq!(shown.layer.name(), "Rent row");
    assert_eq!(shows(&shown, Key::Fill), json!("#EEEEEE"));
    assert_eq!(
        shows(part(&shown, "use00001/lab00001"), Key::Text),
        json!("School fees")
    );
    assert_eq!(
        shows(part(&shown, "use00001/lab00001"), Key::Fill),
        json!("#17231F")
    );
    assert_eq!(
        shows(part(&shown, "use00001/am0unt01"), Key::Fill),
        json!("#C8452F")
    );
    assert_eq!(
        shows(part(&shown, "use00001/am0unt01"), Key::Hidden),
        json!(true)
    );
    let own = whole(&doc, "r0w00001");
    assert_eq!(
        shows(part(&own, "lab00001"), Key::Text),
        json!("Rent"),
        "the component stays as it was"
    );
}

#[test]
fn the_outermost_change_wins() {
    let doc = design(&[
        row(),
        json!({"id": "l1st0001", "type": "frame", "name": "List", "component": true, "children": [
            {"id": "1nner001", "type": "use", "name": "First", "of": "Bill row", "set": {"label": "Water"}, "override": {"Amount": {"fill": "#111111"}}}
        ]}),
        json!({"id": "use00001", "type": "use", "of": "List", "override": {"First/Label": {"text": "Power"}, "First": {"fill": "#222222"}}}),
        json!({"id": "use00002", "type": "use", "of": "List"}),
    ]);
    let changed = whole(&doc, "use00001");
    assert_eq!(
        shows(part(&changed, "use00001/1nner001/lab00001"), Key::Text),
        json!("Power")
    );
    assert_eq!(
        shows(part(&changed, "use00001/1nner001/am0unt01"), Key::Fill),
        json!("#111111")
    );
    assert_eq!(
        shows(part(&changed, "use00001/1nner001"), Key::Fill),
        json!("#222222")
    );
    let plain = whole(&doc, "use00002");
    assert_eq!(
        shows(part(&plain, "use00002/1nner001/lab00001"), Key::Text),
        json!("Water")
    );
    assert_eq!(
        shows(part(&plain, "use00002/1nner001"), Key::Fill),
        json!("#FFFFFF")
    );
}

/// A card whose body each use can fill.
fn card() -> Json {
    json!({"id": "card0001", "type": "frame", "name": "Card", "component": true, "layout": "column", "children": [
        {"id": "head0001", "type": "text", "name": "Title", "text": "Title"},
        {"id": "b0dy0001", "type": "frame", "name": "Body", "slot": true, "children": [
            {"id": "empty001", "type": "text", "name": "Empty", "text": "Nothing here"}
        ]}
    ]})
}

#[test]
fn a_slot_shows_what_the_use_puts_in_it() {
    let doc = design(&[
        card(),
        json!({"id": "use00001", "type": "use", "of": "Card"}),
    ]);
    let plain = whole(&doc, "use00001");
    assert_eq!(
        part(&plain, "use00001/b0dy0001").children[0].layer.name(),
        "Empty"
    );
    let mut draft = Draft::new(&doc);
    draft
        .insert_json(
            &path("use00001/b0dy0001"),
            At::End,
            &json!({"id": "f1ll0001", "type": "text", "name": "Mine", "text": "Hello"}),
        )
        .expect("a slot takes layers");
    let (doc, _) = draft.finish();
    let filled = whole(&doc, "use00001");
    let body = part(&filled, "use00001/b0dy0001");
    let inside: Vec<_> = body
        .children
        .iter()
        .map(|part| (part.path.to_string(), part.layer.name().to_owned()))
        .collect();
    assert_eq!(
        inside,
        [("f1ll0001".to_owned(), "Mine".to_owned())],
        "a layer in a slot is a layer of the file"
    );
    doc.check().expect("a whole design");
}

#[test]
fn a_layer_can_stand_in_for_a_part() {
    let doc = design(&[
        row(),
        json!({"id": "use00001", "type": "use", "of": "Bill row", "override": {"Icon": {"fill": "#FF0000"}}}),
        json!({"id": "use00002", "type": "use", "of": "Bill row"}),
    ]);
    let mut draft = Draft::new(&doc);
    let made = draft
        .replace(&path("use00001/ic0n0001"), &crate::Spec::new(Kind::Ellipse))
        .expect("a part can be replaced");
    let (doc, _) = draft.finish();
    let first = whole(&doc, "use00001");
    assert_eq!(first.children[0].path, made.into());
    assert_eq!(first.children[0].layer.kind, Kind::Ellipse);
    assert_eq!(
        first.children.len(),
        3,
        "it takes the part's place and isn't shown twice"
    );
    assert_eq!(
        whole(&doc, "use00002").children[0].layer.kind,
        Kind::Icon,
        "other uses keep the icon"
    );
    assert_eq!(
        doc.layer(id("use00001"))
            .expect("the use")
            .get(Key::Override),
        None,
        "changes to the old part are gone"
    );
}

#[test]
fn a_component_can_itself_be_a_use() {
    let doc = design(&[
        row(),
        json!({"id": "s1ze0001", "type": "use", "name": "Big row", "of": "Bill row", "component": true, "gap": 24, "set": {"label": "Big"}, "props": {"title": "Label"}}),
        json!({"id": "use00001", "type": "use", "of": "Big row"}),
        json!({"id": "use00002", "type": "use", "of": "Big row", "gap": 32, "override": {"Label": {"text": "Mine"}}}),
    ]);
    let plain = whole(&doc, "use00001");
    assert_eq!(plain.of, Some(id("s1ze0001").into()));
    assert_eq!(
        plain
            .shows
            .iter()
            .map(|shown| shown.layer.id)
            .collect::<Vec<_>>(),
        [id("s1ze0001"), id("r0w00001")]
    );
    assert_eq!(shows(&plain, Key::Gap), json!(24));
    assert_eq!(
        shows(part(&plain, "use00001/lab00001"), Key::Text),
        json!("Big")
    );
    let changed = whole(&doc, "use00002");
    assert_eq!(shows(&changed, Key::Gap), json!(32));
    assert_eq!(
        shows(part(&changed, "use00002/lab00001"), Key::Text),
        json!("Mine")
    );
    assert_eq!(changed.layer.id, id("use00002"));
}

fn button() -> Json {
    json!({"id": "butt0n01", "type": "frame", "name": "Button", "variants": {"tone": ["primary", "danger"], "size": ["md", "lg"]}, "children": [
        {"id": "pr1mary1", "type": "frame", "name": "Primary", "component": true, "variant": {"tone": "primary", "size": "md"}, "fill": "#2F9E80", "children": [{"id": "pr1text1", "type": "text", "name": "Label", "text": "Save"}]},
        {"id": "danger01", "type": "frame", "name": "Danger", "component": true, "variant": {"tone": "danger", "size": "md"}, "fill": "#C8452F", "children": [{"id": "dantext1", "type": "text", "name": "Label", "text": "Delete"}]},
    ]})
}

#[test]
fn a_use_shows_the_variant_that_fits() {
    let mut set = button();
    set["props"] = json!({"label": "Label"});
    let doc = design(&[
        set,
        json!({"id": "use00001", "type": "use", "of": "Button"}),
        json!({"id": "use00002", "type": "use", "of": "Button", "variant": {"tone": "danger"}, "set": {"label": "Remove"}}),
        json!({"id": "use00003", "type": "use", "of": "Button/Danger"}),
    ]);
    assert_eq!(
        shows(&whole(&doc, "use00001"), Key::Fill),
        json!("#2F9E80"),
        "without a wish, the first value of each axis"
    );
    let danger = whole(&doc, "use00002");
    assert_eq!(shows(&danger, Key::Fill), json!("#C8452F"));
    assert_eq!(shows(&danger, Key::Variant), Json::Null);
    assert_eq!(
        shows(part(&danger, "use00002/dantext1"), Key::Text),
        json!("Remove")
    );
    assert_eq!(danger.problems, []);
    assert_eq!(
        shows(&whole(&doc, "use00003"), Key::Fill),
        json!("#C8452F"),
        "a variant can be asked for by name"
    );
}

#[test]
fn a_name_for_another_variant_is_no_mistake() {
    let mut set = button();
    set["children"][1]["props"] = json!({"warning": "Label"});
    let mut draft = Draft::new(&design(&[
        set,
        json!({"id": "use00001", "type": "use", "of": "Button", "variant": "danger", "set": {"warning": "Sure?"}}),
    ]));
    draft
        .update(&path("use00001"), &map(&json!({"variant": "primary"})))
        .expect("a variant that is there");
    let (doc, _) = draft.finish();
    let shown = whole(&doc, "use00001");
    assert_eq!(shown.problems, []);
    assert_eq!(
        shows(part(&shown, "use00001/pr1text1"), Key::Text),
        json!("Save")
    );
}

/// A design read from lines, for what no edit would make.
fn broken(lines: &[Json]) -> Document {
    let mut text = String::from(
        "{\"zob\":1,\"id\":\"d3s1gn01\",\"name\":\"Test\"}\n{\"page\":\"page0001\",\"name\":\"Page\"}\n",
    );
    for line in lines {
        text.push_str(&line.to_string());
        text.push('\n');
    }
    Document::from_file(zoba_file::read(&text).expect("a design").file)
}

#[test]
fn says_what_is_wrong_with_a_use() {
    let doc = broken(&[
        json!({"layer": "use00001", "in": PAGE, "type": "use", "of": "m1ss1ng1"}),
        json!({"layer": "l00p0001", "in": PAGE, "type": "frame", "component": true}),
        json!({"layer": "l00puse1", "in": "l00p0001", "type": "use", "of": "l00p0001"}),
        json!({"layer": "r0w00001", "in": PAGE, "type": "frame", "component": true, "props": {"label": {"layer": "lab00001", "key": "size"}}}),
        json!({"layer": "lab00001", "in": "r0w00001", "type": "text"}),
        json!({"layer": "use00002", "in": PAGE, "type": "use", "of": "r0w00001", "set": {"label": "big", "nope": 1}}),
        json!({"layer": "use00003", "in": PAGE, "type": "use"}),
    ]);
    assert_eq!(
        whole(&doc, "use00001").problems,
        [UseProblem::NoComponent(id("m1ss1ng1").into())]
    );
    assert_eq!(
        whole(&doc, "l00p0001").children[0].problems,
        [UseProblem::Loop(id("l00p0001").into())]
    );
    let problems = whole(&doc, "use00002").problems;
    assert_eq!(problems.len(), 2);
    assert!(
        matches!(&problems[0], UseProblem::Set { name, why } if &**name == "label" && why.contains("number")),
        "{problems:?}"
    );
    assert!(matches!(&problems[1], UseProblem::Set { name, .. } if &**name == "nope"));
    assert_eq!(whole(&doc, "use00003").of, None);
    assert!(expand(&doc, id("n0where1")).is_none());
}

#[test]
fn components_nested_very_deep_stop_somewhere() {
    let mut lines =
        vec![json!({"layer": "c0000000", "in": PAGE, "type": "frame", "component": true})];
    for at in 1..80 {
        lines.push(
            json!({"layer": format!("c{at:07}"), "in": PAGE, "type": "frame", "component": true}),
        );
        lines.push(json!({"layer": format!("u{at:07}"), "in": format!("c{at:07}"), "type": "use", "of": format!("c{:07}", at - 1)}));
    }
    let doc = broken(&lines);
    let mut problems = 0;
    whole(&doc, "c0000079").walk(&mut |part| problems += part.problems.len());
    assert_eq!(problems, 1);
}

#[test]
fn library_parts_follow_the_librarys_variables() {
    let mut kit = Draft::new(&design(&[row()]));
    kit.set_vars(&map(&json!({"ink": "#000001"})))
        .expect("a variable");
    kit.update(&path("lab00001"), &map(&json!({"fill": "$ink"})))
        .expect("a text");
    let kit = Arc::new(kit.finish().0);
    let mut doc = blank();
    doc.link(Arc::new(BTreeMap::from([("kit".into(), Arc::clone(&kit))])));
    let mut draft = Draft::new(&doc);
    draft.add_library("kit", "kit.zob").expect("a new name");
    draft.insert_json(&path(PAGE), At::End, &json!({"id": "use00001", "type": "use", "of": "kit:Bill row", "override": {"Amount": {"fill": "$ink"}}})).expect("a library's component");
    let (doc, _) = draft.finish();
    let shown = whole(&doc, "use00001");
    let (label, amount) = (
        part(&shown, "use00001/lab00001"),
        part(&shown, "use00001/am0unt01"),
    );
    assert!(
        std::ptr::eq(label.doc_for(Key::Fill), &raw const *kit),
        "the component's own colour is the library's"
    );
    assert!(
        std::ptr::eq(amount.doc_for(Key::Fill), &raw const doc),
        "a colour set here is this file's"
    );
    assert!(std::ptr::eq(amount.doc_for(Key::Text), &raw const *kit));
}
