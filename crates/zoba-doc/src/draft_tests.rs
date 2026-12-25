//
//  Zoba
//  draft_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::prelude::*;
use serde_json::json;
use zoba_file::{Asset, IdMaker, Name, Real, Reply, Theme};

use super::*;
use crate::testing::{PAGE, blank, design, id, map, path};

fn draft(doc: &Document) -> Draft {
    Draft::with_ids(doc, IdMaker::seeded(7))
}

/// The layers in a page, layer or slot, as `name` or `name(inside)`.
fn tree(doc: &Document, of: &str) -> String {
    let names: Vec<String> = doc
        .children(&path(of))
        .iter()
        .map(|child| {
            let inside = tree(doc, child.as_str());
            let name = doc.layer(*child).expect("a layer").name();
            if inside.is_empty() {
                name.to_owned()
            } else {
                format!("{name}({inside})")
            }
        })
        .collect();
    names.join(" ")
}

fn get(doc: &Document, of: Id, key: Key) -> Json {
    doc.layer(of)
        .expect("a layer")
        .get(key)
        .map_or(Json::Null, Value::to_json)
}

fn boxes() -> Document {
    design(&[
        json!({"id": "a0000001", "type": "frame", "name": "A", "x": 5, "children": [{"id": "a1000001", "type": "text", "name": "A1"}, {"id": "a2000001", "type": "text", "name": "A2"}]}),
        json!({"id": "b0000001", "type": "frame", "name": "B", "layout": "row"}),
        json!({"id": "c0000001", "type": "rect", "name": "C", "fill": "#112233"}),
    ])
}

fn row() -> Json {
    json!({"id": "r0w00001", "type": "frame", "name": "Row", "component": true, "layout": "row", "w": 300, "props": {"label": "Label"}, "children": [
        {"id": "ic0n0001", "type": "icon", "name": "Icon", "icon": "house"},
        {"id": "lab00001", "type": "text", "name": "Label", "text": "Rent"},
        {"id": "sl0t0001", "type": "frame", "name": "Extra", "slot": true},
    ]})
}

#[test]
fn puts_layers_where_they_are_wanted() {
    let mut draft = draft(&boxes());
    let mut add = |at, name: &str| {
        draft
            .insert_json(&path(PAGE), at, &json!({"type": "rect", "name": name}))
            .expect("a rect")
    };
    let last = add(At::End, "last");
    add(At::Start, "first");
    add(At::Index(1), "second");
    add(At::Before(id("c0000001")), "before C");
    add(At::After(id("c0000001")), "after C");
    add(At::Index(99), "far");
    assert_eq!(
        tree(draft.doc(), PAGE),
        "first second A(A1 A2) B before C C after C last far"
    );
    assert!(
        draft
            .insert_json(&path("b0000001"), At::Before(last), &json!({}))
            .expect_err("not in there")
            .what
            .contains("isn't in frame \"B\"")
    );
    let (doc, delta) = draft.finish();
    doc.check().expect("a whole design");
    assert_eq!(delta.layers().count(), 6);
}

#[test]
fn says_why_a_layer_cannot_go_somewhere() {
    let doc = design(&[
        row(),
        json!({"id": "use00001", "type": "use", "of": "Row"}),
        json!({"id": "text0001", "type": "text", "name": "Words"}),
    ]);
    let mut draft = draft(&doc);
    let mut refuse = |into: &str| {
        draft
            .insert_json(&path(into), At::End, &json!({"type": "rect"}))
            .expect_err("no room")
    };
    let error = refuse("text0001");
    assert_eq!(error.why, Why::Place);
    assert_eq!(
        error.what,
        "text \"Words\" (text0001) can't hold layers. Put them in a frame"
    );
    assert_eq!(refuse("n0where1").why, Why::NotFound);
    assert!(refuse("use00001").what.contains("isn't a slot"));
    assert_eq!(
        refuse("use00001/lab00001").what,
        "text \"Label\" (use00001/lab00001) is a text, which can't hold layers"
    );
    assert!(refuse("use00001/n0where1").what.contains(
        "Its parts: ic0n0001 icon \"Icon\", lab00001 text \"Label\", sl0t0001 frame \"Extra\""
    ));
    assert!(
        refuse("text0001/n0where1")
            .what
            .contains("isn't a use of a component")
    );
}

#[test]
fn nesting_has_a_floor() {
    let mut spec = Spec::new(Kind::Frame);
    for _ in 1..DEEPEST {
        spec = Spec::new(Kind::Frame).containing([spec]);
    }
    let mut draft = draft(&blank());
    let top = draft
        .insert(&path(PAGE), At::End, &spec)
        .expect("as deep as it goes");
    let mut deepest = top;
    draft.doc().walk_in(top, &mut |layer, _| {
        deepest = layer.id;
        true
    });
    assert!(
        draft
            .insert(&deepest.into(), At::End, &Spec::new(Kind::Rect))
            .expect_err("too deep")
            .what
            .contains("200 deep")
    );
    let other = draft
        .insert(&path(PAGE), At::End, &Spec::new(Kind::Frame))
        .expect("a frame");
    assert_eq!(
        draft
            .move_to(&top.into(), &other.into(), At::End)
            .expect_err("too deep")
            .why,
        Why::Place
    );
    assert!(
        draft
            .copy(&top.into(), &other.into(), At::End, &JsonMap::new())
            .is_err()
    );
}

#[test]
fn keeps_an_id_that_is_free() {
    let mut draft = draft(&boxes());
    assert_eq!(
        draft
            .insert_json(&path(PAGE), At::End, &json!({"id": "mine0001"}))
            .expect("a rect"),
        id("mine0001")
    );
    assert_ne!(
        draft
            .insert_json(&path(PAGE), At::End, &json!({"id": "mine0001"}))
            .expect("a rect"),
        id("mine0001")
    );
}

#[test]
fn finds_layers_by_id_or_name() {
    let doc = design(&[
        row(),
        json!({"id": "use00001", "type": "use", "name": "Rent row", "of": "Row"}),
        json!({"id": "tw1n0001", "type": "text", "name": "Twin"}),
        json!({"id": "tw1n0002", "type": "text", "name": "Twin"}),
    ]);
    let draft = draft(&doc);
    assert_eq!(draft.find("use00001"), Ok(path("use00001")));
    assert_eq!(draft.find("Rent row"), Ok(path("use00001")));
    assert_eq!(draft.find("Rent row/Label"), Ok(path("use00001/lab00001")));
    assert_eq!(
        draft.find("use00001/lab00001"),
        Ok(path("use00001/lab00001"))
    );
    assert_eq!(draft.find("Page 1"), Ok(path(PAGE)));
    let unclear = draft.find("Twin").expect_err("two of them");
    assert_eq!(unclear.why, Why::Unclear);
    assert_eq!(
        unclear.what,
        "2 layers are called \"Twin\". Use an ID: tw1n0001 in page \"Page 1\", tw1n0002 in page \"Page 1\""
    );
    assert_eq!(
        draft.find("Rent rwo").expect_err("a slip").what,
        "there is no layer `Rent rwo`. Did you mean `Rent row`?"
    );
}

#[test]
fn a_page_with_the_name_of_layers_comes_first() {
    let doc = design(&[
        json!({"id": "tw1n0001", "type": "text", "name": "Page 1"}),
        json!({"id": "tw1n0002", "type": "text", "name": "Page 1"}),
    ]);
    let unclear = draft(&doc).find("Page 1").expect_err("three things");
    assert_eq!(
        unclear.what,
        "2 layers and a page are called \"Page 1\". Use an ID: page0001 for the page, \
         tw1n0001 in page \"Page 1\", tw1n0002 in page \"Page 1\""
    );
}

#[test]
fn changes_layers_the_way_they_are_written() {
    let mut draft = draft(&boxes());
    draft
        .update(
            &path("c0000001"),
            &map(
                &json!({"fill": null, "width": "120px", "shadow": "0 1px 2px #0003", "colour": 1}),
            ),
        )
        .expect("a change");
    assert_eq!(get(draft.doc(), id("c0000001"), Key::Fill), Json::Null);
    assert_eq!(get(draft.doc(), id("c0000001"), Key::W), json!(120));
    assert_eq!(
        draft.warnings(),
        ["rect \"C\" (c0000001): `colour` isn't a key layers have, so it was left out"]
    );
    let error = draft
        .update(&path("c0000001"), &map(&json!({"w": "wide"})))
        .expect_err("not a size");
    assert_eq!(
        error.what,
        "rect \"C\" (c0000001): `w`: expected a number, \"hug\", \"fill\" or \"$variable\", got \"wide\""
    );
    draft
        .update(&path("a1000001"), &map(&json!({"flex": 1})))
        .expect("a change");
    assert_eq!(get(draft.doc(), id("a1000001"), Key::W), json!("fill"));
    // Words take the place of runs, and the other way round.
    draft
        .update(
            &path("a1000001"),
            &map(&json!({"text": ["a", {"text": "b", "weight": 700}]})),
        )
        .expect("runs");
    draft
        .update(&path("a1000001"), &map(&json!({"text": "plain"})))
        .expect("words");
    assert_eq!(get(draft.doc(), id("a1000001"), Key::Runs), Json::Null);
    draft
        .update(&path("a1000001"), &map(&json!({"runs": ["a"]})))
        .expect("runs");
    assert_eq!(get(draft.doc(), id("a1000001"), Key::Text), Json::Null);
    draft
        .update(
            &path("a0000001"),
            &map(&json!({"children": [{"type": "text", "name": "New"}]})),
        )
        .expect("new children");
    assert_eq!(tree(draft.doc(), "a0000001"), "New");
    assert!(draft.update(&path("n0where1"), &JsonMap::new()).is_err());
}

#[test]
fn a_layer_can_become_another_kind() {
    let mut draft = draft(&boxes());
    draft
        .update(&path("a0000001"), &map(&json!({"type": "group"})))
        .expect("a group");
    assert_eq!(
        draft.doc().layer(id("a0000001")).expect("it").kind,
        Kind::Group
    );
    assert!(
        draft
            .update(&path("a0000001"), &map(&json!({"type": "rect"})))
            .expect_err("it holds layers")
            .what
            .contains("can't hold any")
    );
    draft
        .update(
            &path("c0000001"),
            &map(&json!({"type": "ellipse", "radius": 4})),
        )
        .expect("an ellipse");
    assert_eq!(draft.warnings().len(), 1, "an ellipse has no corners");
    draft
        .update(
            &path("c0000001"),
            &map(&json!({"type": "text", "text": "Hi"})),
        )
        .expect("a text");
    assert_eq!(get(draft.doc(), id("c0000001"), Key::Text), json!("Hi"));
    assert_eq!(
        get(draft.doc(), id("c0000001"), Key::Fill),
        json!("#112233")
    );
}

#[test]
fn moves_layers() {
    let mut draft = draft(&boxes());
    let page = path(PAGE);
    draft
        .move_to(&path("c0000001"), &page, At::Before(id("a0000001")))
        .expect("a move");
    assert_eq!(tree(draft.doc(), PAGE), "C A(A1 A2) B");
    draft
        .move_to(&path("c0000001"), &page, At::After(id("a0000001")))
        .expect("a move");
    assert_eq!(tree(draft.doc(), PAGE), "A(A1 A2) C B");
    draft
        .move_to(&path("a0000001"), &page, At::Index(2))
        .expect("a move");
    assert_eq!(tree(draft.doc(), PAGE), "C B A(A1 A2)");
    draft
        .move_to(&path("a0000001"), &page, At::Before(id("a0000001")))
        .expect("nothing to do");
    draft
        .move_to(&path("c0000001"), &page, At::End)
        .expect("a move");
    assert_eq!(tree(draft.doc(), PAGE), "B A(A1 A2) C");
    draft
        .move_to(&path("a2000001"), &path("b0000001"), At::End)
        .expect("a move");
    draft
        .move_to(&path("b0000001"), &path("a0000001"), At::Start)
        .expect("a move");
    assert_eq!(tree(draft.doc(), PAGE), "A(B(A2) A1) C");
    assert_eq!(
        draft
            .move_to(&path("a0000001"), &path("b0000001"), At::End)
            .expect_err("into itself")
            .why,
        Why::Loop
    );
    assert!(draft.move_to(&page, &path("b0000001"), At::End).is_err());
    draft.doc().check().expect("a whole design");
}

#[test]
fn a_component_cannot_go_inside_itself() {
    let doc = design(&[
        row(),
        json!({"id": "l1st0001", "type": "frame", "name": "List", "component": true, "children": [{"id": "1nner001", "type": "use", "of": "Row"}]}),
        json!({"id": "l00se001", "type": "frame", "name": "Loose", "children": [{"id": "use00001", "type": "use", "of": "List"}]}),
    ]);
    let mut draft = draft(&doc);
    let into_row = path("r0w00001");
    for json in [
        json!({"type": "use", "of": "Row"}),
        json!({"type": "use", "of": "List"}),
        json!({"type": "frame", "children": [{"type": "use", "of": "List"}]}),
    ] {
        assert_eq!(
            draft
                .insert_json(&into_row, At::End, &json)
                .expect_err("a loop")
                .why,
            Why::Loop,
            "{json}"
        );
    }
    // A draft with an error in it is dropped, so start again.
    let mut draft = Draft::new(&doc);
    assert_eq!(
        draft
            .move_to(&path("l00se001"), &into_row, At::End)
            .expect_err("a loop")
            .why,
        Why::Loop
    );
    let mut draft = Draft::new(&doc);
    assert_eq!(
        draft
            .update(&path("1nner001"), &map(&json!({"of": "List"})))
            .expect_err("a loop")
            .why,
        Why::Loop
    );
    let mut draft = Draft::new(&doc);
    draft
        .insert_json(
            &path("l1st0001"),
            At::End,
            &json!({"type": "use", "of": "Row"}),
        )
        .expect("no loop");
}

#[test]
fn removes_layers_but_not_components_in_use() {
    let doc = design(&[
        row(),
        json!({"id": "use00001", "type": "use", "of": "Row", "x": 9, "set": {"label": "Water"}}),
    ]);
    let mut refused = draft(&doc);
    let error = refused
        .remove(&path("r0w00001"), Users::Refuse)
        .expect_err("in use");
    assert_eq!(error.why, Why::InUse);
    assert!(
        error
            .what
            .starts_with("1 layer uses frame \"Row\" (r0w00001), so it wasn't removed."),
        "{error}"
    );
    refused
        .remove(&path("use00001"), Users::Refuse)
        .expect("a use can go");
    refused
        .remove(&path("r0w00001"), Users::Refuse)
        .expect("and then its component");
    assert_eq!(refused.doc().layer_count(), 0);

    let mut detached = draft(&doc);
    detached
        .remove(&path("r0w00001"), Users::Detach)
        .expect("a removal");
    assert_eq!(tree(detached.doc(), PAGE), "Row(Icon Label Extra)");
    assert_eq!(
        detached.doc().layer(id("use00001")).expect("it").kind,
        Kind::Frame
    );
    assert_eq!(get(detached.doc(), id("use00001"), Key::X), json!(9));

    let mut both = draft(&doc);
    both.remove(&path("r0w00001"), Users::Remove)
        .expect("a removal");
    assert_eq!(both.doc().layer_count(), 0);
    assert!(both.remove(&path("r0w00001"), Users::Remove).is_err());
}

#[test]
fn removing_a_part_hides_it_in_that_use() {
    let doc = design(&[row(), json!({"id": "use00001", "type": "use", "of": "Row"})]);
    let mut draft = draft(&doc);
    draft
        .remove(&path("use00001/ic0n0001"), Users::Refuse)
        .expect("a part");
    assert_eq!(
        get(draft.doc(), id("use00001"), Key::Override),
        json!({"ic0n0001": {"hidden": true}})
    );
    assert!(
        draft
            .remove(&path("use00001/n0where1"), Users::Refuse)
            .is_err()
    );
    assert_eq!(
        draft
            .move_to(&path("use00001/ic0n0001"), &path(PAGE), At::End)
            .expect_err("it is the component's")
            .why,
        Why::Place
    );
}

#[test]
fn a_detached_component_leaves_nothing_of_itself_behind() {
    // The component is swapped in for a part of another one.
    let doc = design(&[
        row(),
        json!({"id": "s1mple01", "type": "frame", "name": "Simple", "component": true}),
        json!({"id": "l1st0001", "type": "frame", "name": "List", "component": true, "children": [{"id": "1nner001", "type": "use", "name": "Item", "of": "Simple"}]}),
        json!({"id": "use00001", "type": "use", "of": "List", "override": {"Item": {"of": "Row", "set": {"Label": "Gas"}}}}),
    ]);
    let mut draft = draft(&doc);
    draft
        .remove(&path("r0w00001"), Users::Detach)
        .expect("a removal");
    assert_eq!(tree(draft.doc(), "use00001"), "Item(Icon Label Extra)");
    assert_eq!(
        draft.doc().uses_of(id("r0w00001")),
        [] as [zoba_file::Id; 0]
    );
    let label = draft.find("Label").expect("the label");
    assert_eq!(get(draft.doc(), label.first(), Key::Text), json!("Gas"));
}

#[test]
fn replaces_a_layer_and_keeps_its_place() {
    let mut draft = draft(&boxes());
    let spec = Spec::read(&json!({"type": "frame", "name": "New", "component": true, "props": {"title": "Title"}, "children": [{"type": "text", "name": "Title"}]}), LayoutMode::Free, &mut Vec::new()).expect("a frame");
    assert_eq!(
        draft.replace(&path("a0000001"), &spec).expect("a layer"),
        id("a0000001")
    );
    assert_eq!(tree(draft.doc(), PAGE), "New(Title) B C");
    assert_eq!(get(draft.doc(), id("a0000001"), Key::X), json!(5));
    let title = draft.find("Title").expect("the title");
    assert_eq!(
        get(draft.doc(), id("a0000001"), Key::Props),
        json!({"title": {"layer": title.to_string(), "key": "text"}})
    );
    draft.doc().check().expect("a whole design");
    assert!(draft.replace(&path("n0where1"), &spec).is_err());
}

#[test]
fn copies_layers() {
    let doc = design(&[
        row(),
        json!({"id": "b0x00001", "type": "frame", "name": "Box", "children": [
            {"id": "use00001", "type": "use", "name": "Bill", "of": "Row", "set": {"label": "Water"}},
            {"id": "ch1p0001", "type": "frame", "name": "Chip", "component": true, "children": [{"type": "text", "name": "Tag"}]},
        ]}),
    ]);
    let mut draft = draft(&doc);
    draft
        .insert_json(
            &path("use00001/sl0t0001"),
            At::End,
            &json!({"type": "text", "name": "In slot"}),
        )
        .expect("a slot");
    draft
        .replace(&path("use00001/ic0n0001"), &Spec::new(Kind::Ellipse))
        .expect("a part");
    let copy = draft
        .copy(
            &path("b0x00001"),
            &path(PAGE),
            At::Start,
            &map(&json!({"name": "Copy", "x": 40})),
        )
        .expect("a copy");
    assert_eq!(
        tree(draft.doc(), PAGE),
        "Copy(Bill(ellipse) use) Row(Icon Label Extra) Box(Bill(ellipse) Chip(Tag))"
    );
    draft.doc().check().expect("a whole design");
    let [bill, chip] = draft.doc().children(&copy.into()) else {
        panic!("two layers")
    };
    assert_eq!(tree(draft.doc(), &format!("{bill}/sl0t0001")), "In slot");
    let stand_in = draft.doc().children(&(*bill).into())[0];
    assert_eq!(
        get(draft.doc(), stand_in, Key::Replaces),
        json!(format!("{bill}/ic0n0001"))
    );
    assert_eq!(
        get(draft.doc(), *chip, Key::Of),
        json!("ch1p0001"),
        "there is still one Chip, used twice"
    );
    let use_of_row = draft
        .copy(
            &path("r0w00001"),
            &path("b0x00001"),
            At::End,
            &map(&json!({"set": {"label": "Gas"}})),
        )
        .expect("a use");
    assert_eq!(draft.doc().layer(use_of_row).expect("it").kind, Kind::Use);
    assert_eq!(
        get(draft.doc(), use_of_row, Key::W),
        Json::Null,
        "it is as wide as the component is"
    );
    let own = draft
        .copy(
            &path("r0w00001"),
            &path(PAGE),
            At::End,
            &map(&json!({"component": true, "name": "Row 2"})),
        )
        .expect("a component");
    let label = draft.doc().children(&own.into())[1];
    assert_eq!(
        get(draft.doc(), own, Key::Props),
        json!({"label": {"layer": label.to_string(), "key": "text"}}),
        "its named parts are its own"
    );
    assert!(
        draft
            .copy(&path(PAGE), &path("b0x00001"), At::End, &JsonMap::new())
            .is_err()
    );
}

#[test]
fn a_copy_can_be_different_inside() {
    let doc = design(&[
        row(),
        json!({"id": "b0x00001", "type": "frame", "name": "Box", "children": [
            {"id": "use00001", "type": "use", "name": "Bill", "of": "Row"},
            {"id": "t1tle001", "type": "text", "name": "Title", "text": "Bills"},
        ]}),
    ]);
    for (key, title, bill) in [
        ("override", "Title", "Bill/Label"),
        ("descendants", "t1tle001", "use00001/lab00001"),
    ] {
        let mut draft = draft(&doc);
        let changes = json!({"name": "Copy", key: {
            title: {"text": "Rent"},
            bill: {"text": "Gas"},
        }});
        let copy = draft.copy(&path("b0x00001"), &path(PAGE), At::End, &map(&changes));
        let copy = copy.expect("a copy");
        let [use_id, title_id] = draft.doc().children(&copy.into()) else {
            panic!("two layers")
        };
        assert_eq!(get(draft.doc(), *title_id, Key::Text), json!("Rent"));
        let label = Path::from(*use_id).join(id("lab00001"));
        let part = draft.part(&label).expect("the label");
        assert_eq!(part.layer.to_json()["text"], json!("Gas"));
        // The one that was copied is as it was.
        assert_eq!(get(draft.doc(), id("t1tle001"), Key::Text), json!("Bills"));
        assert!(draft.warnings().is_empty(), "{:?}", draft.warnings());
    }
    let mut draft = draft(&doc);
    let changes = map(&json!({"override": {"Nope": {"text": "Gas"}}}));
    let wrong = draft.copy(&path("b0x00001"), &path(PAGE), At::End, &changes);
    let wrong = wrong.expect_err("nothing is called that").to_string();
    assert!(wrong.contains("has no part `Nope`"), "{wrong}");
}

#[test]
fn copying_a_part_gives_plain_layers() {
    let doc = design(&[
        row(),
        json!({"id": "l1st0001", "type": "frame", "name": "List", "component": true, "children": [{"id": "1nner001", "type": "use", "name": "Item", "of": "Row"}]}),
        json!({"id": "use00001", "type": "use", "of": "List", "override": {"Item/Label": {"text": "Gas"}}}),
    ]);
    let mut draft = draft(&doc);
    let copy = draft
        .copy(
            &path("use00001/1nner001"),
            &path(PAGE),
            At::End,
            &JsonMap::new(),
        )
        .expect("a copy");
    assert_eq!(draft.doc().layer(copy).expect("it").kind, Kind::Frame);
    assert_eq!(tree(draft.doc(), copy.as_str()), "Icon Label Extra");
    let label = draft.doc().children(&copy.into())[1];
    assert_eq!(get(draft.doc(), label, Key::Text), json!("Gas"));
    assert!(
        draft
            .copy(
                &path("use00001/n0where1"),
                &path(PAGE),
                At::End,
                &JsonMap::new()
            )
            .is_err()
    );
    draft.doc().check().expect("a whole design");
}

/// What a layer looks like all the way in: names, kinds and keys, but no IDs.
fn look(doc: &Document, of: Id) -> String {
    fn write(node: &crate::Node, out: &mut String) {
        use std::fmt::Write as _;
        write!(
            out,
            "[{} {:?} {:?} {:?} {:?}",
            node.name, node.shape, node.w, node.fills, node.layout.mode
        )
        .expect("a string takes text");
        for child in &node.children {
            write(child, out);
        }
        out.push(']');
    }
    let mut out = String::new();
    if let Some(node) = crate::Resolver::new(doc).resolve(of) {
        write(&node, &mut out);
    }
    out
}

#[test]
fn detaching_changes_nothing_you_can_see() {
    let doc = design(&[
        row(),
        json!({"id": "l1st0001", "type": "frame", "name": "List", "component": true, "layout": "column", "children": [
            {"id": "1nner001", "type": "use", "name": "First", "of": "Row", "set": {"label": "Water"}},
            {"id": "1nner002", "type": "use", "name": "Second", "of": "Row"},
        ]}),
        json!({"id": "b1gl1st1", "type": "use", "name": "Big list", "of": "List", "component": true, "gap": 20}),
        json!({"id": "use00001", "type": "use", "of": "Big list", "fill": "#EEEEEE", "override": {"First/Label": {"fill": "#FF0000"}, "Second": {"set": {"label": "Gas"}, "fill": "#00FF00"}}}),
    ]);
    let mut draft = draft(&doc);
    draft
        .insert_json(
            &path("use00001/1nner001/sl0t0001"),
            At::End,
            &json!({"type": "text", "name": "Deep"}),
        )
        .expect("a slot");
    draft
        .replace(
            &path("use00001/1nner002/ic0n0001"),
            &Spec::new(Kind::Ellipse),
        )
        .expect("a part");
    let before = look(draft.doc(), id("use00001"));
    assert!(before.contains("Deep") && before.contains("Ellipse"));
    draft.detach(&path("use00001")).expect("a detached list");
    draft.doc().check().expect("a whole design");
    let layer = draft.doc().layer(id("use00001")).expect("it");
    assert_eq!(layer.kind, Kind::Frame);
    assert_eq!(look(draft.doc(), id("use00001")), before);
    let first = draft.doc().children(&path("use00001"))[0];
    assert_eq!(
        draft.doc().layer(first).expect("it").kind,
        Kind::Use,
        "what is inside stays a use"
    );
    draft.detach(&first.into()).expect("a detached row");
    assert_eq!(look(draft.doc(), id("use00001")), before);
    assert!(
        draft.detach(&first.into()).is_err(),
        "it isn't a use any more"
    );
    assert!(draft.detach(&path("b1gl1st1/1nner001")).is_err());
}

#[test]
fn a_part_that_is_replaced_directly_goes_where_the_part_was() {
    let doc = design(&[row(), json!({"id": "use00001", "type": "use", "of": "Row"})]);
    let mut draft = draft(&doc);
    draft
        .replace(&path("use00001/ic0n0001"), &Spec::new(Kind::Ellipse))
        .expect("a part");
    draft
        .insert_json(
            &path("use00001/sl0t0001"),
            At::End,
            &json!({"type": "text", "name": "Mine"}),
        )
        .expect("a slot");
    let before = look(draft.doc(), id("use00001"));
    draft.detach(&path("use00001")).expect("detached");
    assert_eq!(tree(draft.doc(), "use00001"), "ellipse Label Extra(Mine)");
    assert_eq!(look(draft.doc(), id("use00001")), before);
}

#[test]
fn sets_parts_by_name() {
    let doc = design(&[row(), json!({"id": "use00001", "type": "use", "of": "Row"})]);
    let mut draft = draft(&doc);
    let user = path("use00001");
    draft
        .update(
            &user,
            &map(&json!({"set": {"label": "Water", "Icon": "droplet"}})),
        )
        .expect("two parts");
    assert_eq!(
        get(draft.doc(), id("use00001"), Key::Set),
        json!({"label": "Water"})
    );
    assert_eq!(
        get(draft.doc(), id("use00001"), Key::Override),
        json!({"ic0n0001": {"icon": "droplet"}}),
        "a layer's own name works too"
    );
    draft
        .update(
            &path("use00001/lab00001"),
            &map(&json!({"text": "Gas", "fontSize": "20px"})),
        )
        .expect("a part");
    assert_eq!(
        get(draft.doc(), id("use00001"), Key::Set),
        json!({"label": "Gas"}),
        "a named part is always set by its name"
    );
    assert_eq!(
        get(draft.doc(), id("use00001"), Key::Override),
        json!({"ic0n0001": {"icon": "droplet"}, "lab00001": {"size": 20}})
    );
    draft
        .update(
            &user,
            &map(&json!({"override": {"Icon": null, "Label": {"text": null}}})),
        )
        .expect("back to how it was");
    assert_eq!(get(draft.doc(), id("use00001"), Key::Set), Json::Null);
    assert_eq!(
        get(draft.doc(), id("use00001"), Key::Override),
        json!({"lab00001": {"size": 20}})
    );
    draft
        .update(&user, &map(&json!({"set": {"label": "Rent"}})))
        .expect("a part");
    draft
        .update(
            &user,
            &map(&json!({"set": {"label": null}, "override": null})),
        )
        .expect("back to how it was");
    assert_eq!(
        (
            get(draft.doc(), id("use00001"), Key::Set),
            get(draft.doc(), id("use00001"), Key::Override)
        ),
        (Json::Null, Json::Null)
    );

    let error = draft
        .update(&user, &map(&json!({"set": {"labl": "x"}})))
        .expect_err("a slip");
    assert_eq!(
        error.what,
        "use of \"Row\" (use00001): \"Row\" has no part called `labl`. Did you mean `label`? It has: label"
    );
    let error = draft
        .update(&user, &map(&json!({"override": {"Lable": {"text": "x"}}})))
        .expect_err("a slip");
    assert!(error.what.contains("Did you mean `Label`?"), "{error}");
    for wrong in [
        json!({"set": 4}),
        json!({"override": 4}),
        json!({"override": {"Label": 4}}),
        json!({"set": {"Icon": 4}}),
        json!({"of": 4}),
        json!({"of": null}),
        json!({"variant": "danger"}),
    ] {
        assert!(draft.update(&user, &map(&wrong)).is_err(), "{wrong}");
    }
    assert!(
        draft
            .set(
                &path("use00001/lab00001"),
                Key::Component,
                Some(Value::Toggle(true.into()))
            )
            .is_err()
    );
    let before = draft.warnings().len();
    draft
        .set(
            &path("use00001/lab00001"),
            Key::Gap,
            Key::Gap.read(&json!(4)).ok(),
        )
        .expect("nothing happens");
    assert_eq!(draft.warnings().len(), before + 1);
}

#[test]
fn names_parts_of_a_component_in_several_ways() {
    let doc = design(&[
        row(),
        json!({"id": "card0001", "type": "frame", "name": "Card", "component": true, "fill": "#FFFFFF", "children": [
            {"id": "t1tle001", "type": "text", "name": "Title"}, {"id": "p1cture1", "type": "rect", "name": "Picture"}, {"id": "1nner001", "type": "use", "name": "Bill", "of": "Row"},
        ]}),
    ]);
    let mut draft = draft(&doc);
    draft.update(&path("card0001"), &map(&json!({"props": {
        "title": "Title", "colour": "Title.fill", "photo": {"layer": "Picture"}, "size": {"layer": "t1tle001", "key": "fontSize"}, "bill": "Bill/Label", "row": "Bill", "tone": {"layer": "card0001", "key": "fill"}
    }}))).expect("names");
    assert_eq!(
        get(draft.doc(), id("card0001"), Key::Props),
        json!({
            "title": {"layer": "t1tle001", "key": "text"}, "colour": {"layer": "t1tle001", "key": "fill"}, "photo": {"layer": "p1cture1", "key": "fill"}, "size": {"layer": "t1tle001", "key": "size"},
            "bill": {"layer": "1nner001/lab00001", "key": "text"}, "row": {"layer": "1nner001", "key": "of"}, "tone": {"layer": "card0001", "key": "fill"}
        })
    );
    let user = draft.insert_json(&path(PAGE), At::End, &json!({"type": "use", "of": "Card", "set": {"title": "Hi", "bill": "Gas", "tone": "#EEE", "row": "Row", "size": "24px"}})).expect("a use");
    assert_eq!(
        get(draft.doc(), user, Key::Set),
        json!({"bill": "Gas", "row": "r0w00001", "size": 24, "title": "Hi", "tone": "#EEEEEE"})
    );
    assert!(look(draft.doc(), user).contains("Gas"));
    draft
        .update(
            &path("card0001"),
            &map(&json!({"props": {"title": null, "photo": "Title"}})),
        )
        .expect("names");
    assert_eq!(
        draft
            .doc()
            .layer(id("card0001"))
            .expect("it")
            .get(Key::Props)
            .map(|props| props.to_json()["title"].clone()),
        Some(Json::Null)
    );
    for wrong in [
        json!({"x": "Nope"}),
        json!({"x": 4}),
        json!({"x": {"layer": "Title", "key": "nope"}}),
        json!(4),
    ] {
        assert!(
            draft
                .update(&path("card0001"), &map(&json!({"props": wrong})))
                .is_err()
        );
    }
}

fn button() -> Json {
    json!({"id": "butt0n01", "type": "frame", "name": "Button", "variants": {"tone": ["primary", "danger"], "size": ["md", "lg"]}, "props": {"label": "Label"}, "children": [
        {"id": "pr1mary1", "type": "frame", "name": "Primary", "component": true, "variant": {"tone": "primary", "size": "md"}, "children": [{"id": "pr1text1", "type": "text", "name": "Label"}, {"id": "pr1sl0t1", "type": "frame", "slot": true, "name": "Slot"}]},
        {"id": "danger01", "type": "frame", "name": "Danger", "component": true, "variant": {"tone": "danger", "size": "md"}, "children": [{"id": "dantext1", "type": "text", "name": "Label"}, {"id": "dansl0t1", "type": "frame", "slot": true, "name": "Slot"}]},
    ]})
}

#[test]
fn picks_variants_and_carries_changes_over() {
    let doc = design(&[
        button(),
        json!({"id": "use00001", "type": "use", "of": "Button", "set": {"label": "Go"}, "override": {"Label": {"fill": "#FF0000"}}}),
    ]);
    let mut draft = draft(&doc);
    let user = path("use00001");
    draft
        .insert_json(
            &path("use00001/pr1sl0t1"),
            At::End,
            &json!({"type": "text", "name": "Mine"}),
        )
        .expect("a slot");
    draft
        .update(&user, &map(&json!({"variant": "danger"})))
        .expect("a variant");
    assert_eq!(
        get(draft.doc(), id("use00001"), Key::Variant),
        json!({"size": "md", "tone": "danger"})
    );
    assert_eq!(
        get(draft.doc(), id("use00001"), Key::Override),
        json!({"dantext1": {"fill": "#FF0000"}})
    );
    assert_eq!(
        get(draft.doc(), id("use00001"), Key::Set),
        json!({"label": "Go"})
    );
    assert_eq!(tree(draft.doc(), "use00001/dansl0t1"), "Mine");
    draft
        .update(&user, &map(&json!({"variant": "tone=primary, size: LG"})))
        .expect("a variant");
    assert_eq!(
        get(draft.doc(), id("use00001"), Key::Variant),
        json!({"size": "lg", "tone": "primary"})
    );
    let error = draft
        .update(&user, &map(&json!({"variant": {"tone": "warning"}})))
        .expect_err("no such tone");
    assert!(
        error.what.contains(
            "\"Button\" has no variant `warning`. It has tone: primary, danger. size: md, lg"
        ),
        "{error}"
    );
    assert!(draft.update(&user, &map(&json!({"variant": 4}))).is_err());
    assert!(
        draft
            .update(&user, &map(&json!({"variant": {"tone": 4}})))
            .is_err()
    );
    draft
        .update(&user, &map(&json!({"variant": null})))
        .expect("the usual one");
    assert_eq!(get(draft.doc(), id("use00001"), Key::Variant), Json::Null);
    // A new variant starts as a copy of another.
    let copy = draft
        .copy(
            &path("danger01"),
            &path("butt0n01"),
            At::End,
            &map(&json!({"name": "Danger large", "variant": {"tone": "danger", "size": "lg"}})),
        )
        .expect("a variant");
    assert!(draft.doc().layer(copy).expect("it").is_component());
    draft.doc().check().expect("a whole design");
}

#[test]
fn swapping_a_component_keeps_what_fits() {
    let other = json!({"id": "0ther001", "type": "frame", "name": "Other", "component": true, "props": {"title": "Label"}, "children": [{"id": "0lab0001", "type": "text", "name": "Label"}]});
    let doc = design(&[
        row(),
        other,
        json!({"id": "use00001", "type": "use", "of": "Row", "set": {"label": "Gas"}, "override": {"Label": {"fill": "#FF0000"}, "Icon": {"fill": "#00FF00"}}}),
    ]);
    let mut draft = draft(&doc);
    draft
        .insert_json(
            &path("use00001/sl0t0001"),
            At::End,
            &json!({"type": "text"}),
        )
        .expect("a slot");
    draft
        .replace(&path("use00001/ic0n0001"), &Spec::new(Kind::Ellipse))
        .expect("a part");
    draft
        .update(&path("use00001"), &map(&json!({"of": "other"})))
        .expect("another component");
    assert_eq!(get(draft.doc(), id("use00001"), Key::Of), json!("0ther001"));
    assert_eq!(
        get(draft.doc(), id("use00001"), Key::Override),
        json!({"0lab0001": {"fill": "#FF0000"}})
    );
    assert_eq!(
        get(draft.doc(), id("use00001"), Key::Set),
        Json::Null,
        "the new one has no `label`"
    );
    assert_eq!(draft.warnings().len(), 1);
    assert!(
        draft.warnings()[0].contains("2 of the layers"),
        "{:?}",
        draft.warnings()
    );
    draft.doc().check().expect("a whole design");
}

#[test]
fn changes_uses_inside_uses() {
    let doc = design(&[
        row(),
        button(),
        json!({"id": "card0001", "type": "frame", "name": "Card", "component": true, "children": [{"id": "1nner001", "type": "use", "name": "Action", "of": "Button"}]}),
        json!({"id": "use00001", "type": "use", "of": "Card"}),
    ]);
    let mut draft = draft(&doc);
    let inner = path("use00001/1nner001");
    draft.update(&inner, &map(&json!({"set": {"label": "Go"}, "variant": "danger", "fill": "#123456", "theme": {"mode": "dark"}}))).expect("a nested use");
    assert_eq!(
        get(draft.doc(), id("use00001"), Key::Override)["1nner001"],
        json!({"fill": "#123456", "variant": {"size": "md", "tone": "danger"}, "theme": {"mode": "dark"}})
    );
    draft
        .update(
            &inner,
            &map(&json!({"override": {"Label": {"fill": "#FF0000"}}, "set": {"label": "Stop"}})),
        )
        .expect("a nested use");
    assert_eq!(
        get(draft.doc(), id("use00001"), Key::Override)["1nner001/dantext1"],
        json!({"text": "Stop", "fill": "#FF0000"})
    );
    draft
        .update(&inner, &map(&json!({"override": null})))
        .expect("back to how it was");
    assert_eq!(
        get(draft.doc(), id("use00001"), Key::Override)["1nner001/dantext1"],
        Json::Null
    );
    draft
        .update(&inner, &map(&json!({"of": "Row"})))
        .expect("another component");
    assert!(look(draft.doc(), id("use00001")).contains("Rent"));
    assert!(
        draft
            .update(&inner, &map(&json!({"props": {"a": "Label"}})))
            .is_err()
    );
    assert!(
        draft
            .update(&inner, &map(&json!({"type": "rect"})))
            .is_err()
    );
}

#[test]
fn names_components_loosely_but_clearly() {
    let doc = design(&[
        row(),
        button(),
        json!({"id": "tw1n0001", "type": "frame", "name": "Twin", "component": true}),
        json!({"id": "tw1n0002", "type": "frame", "name": "Twin", "component": true}),
        json!({"id": "pla1n001", "type": "frame", "name": "Plain"}),
    ]);
    let mut draft = draft(&doc);
    let mut of = |name: &str| {
        draft
            .component_named(name)
            .map(|(of, variant)| (of.to_string(), variant.map(|variant| variant.0.len())))
    };
    assert_eq!(of("Row"), Ok(("r0w00001".into(), None)));
    assert_eq!(of("row"), Ok(("r0w00001".into(), None)));
    assert_eq!(of("r0w00001"), Ok(("r0w00001".into(), None)));
    assert_eq!(
        of("danger01"),
        Ok(("butt0n01".into(), Some(2))),
        "a variant is asked for through its set"
    );
    assert_eq!(of("Button/danger"), Ok(("butt0n01".into(), Some(2))));
    assert_eq!(of("Twin").expect_err("two").why, Why::Unclear);
    assert!(
        of("pla1n001")
            .expect_err("no component")
            .what
            .contains("component: true")
    );
    assert_eq!(
        of("Rwo").expect_err("a slip").what,
        "there is no component `Rwo`. Did you mean `Row`?"
    );
    assert_eq!(
        of("Sidebar").expect_err("not here").what,
        "there is no component `Sidebar`. There is: Button, Row, Twin"
    );
    assert!(
        Draft::new(&blank())
            .component_named("Row")
            .expect_err("none")
            .what
            .contains("no components yet")
    );
}

#[test]
fn uses_a_library() {
    let mut kit = Draft::new(&design(&[row(), button()]));
    kit.set_vars(&map(&json!({"ink": "#000001"})))
        .expect("a variable");
    kit.update(&path("lab00001"), &map(&json!({"fill": "$ink"})))
        .expect("a fill");
    let picture = kit.add_asset(Asset::text("dots.js", "text/javascript", "// dots"));
    kit.update(
        &path("r0w00001"),
        &map(&json!({"fill": {"paint": "shader", "asset": picture.as_str()}})),
    )
    .expect("a fill");
    let mut doc = blank();
    doc.link(std::sync::Arc::new(
        [("kit".into(), std::sync::Arc::new(kit.finish().0))].into(),
    ));
    let mut draft = draft(&doc);
    draft.add_library("kit", "kit.zob").expect("a library");
    assert_eq!(
        draft
            .add_library("kit", "other.zob")
            .expect_err("taken")
            .why,
        Why::Taken
    );
    assert!(draft.add_library("a:b", "other.zob").is_err());
    let user = draft
        .insert_json(
            &path(PAGE),
            At::End,
            &json!({"type": "use", "of": "Row", "set": {"label": "Gas"}}),
        )
        .expect("a use");
    assert_eq!(get(draft.doc(), user, Key::Of), json!("kit:r0w00001"));
    let named = draft
        .insert_json(
            &path(PAGE),
            At::End,
            &json!({"type": "use", "of": "kit:Button/Danger"}),
        )
        .expect("a use");
    assert_eq!(get(draft.doc(), named, Key::Of), json!("kit:butt0n01"));
    assert_eq!(
        draft
            .remove_library("kit", Users::Refuse)
            .expect_err("in use")
            .why,
        Why::InUse
    );
    let before = look(draft.doc(), user);
    draft.detach(&user.into()).expect("plain layers");
    assert_eq!(
        look(draft.doc(), user),
        before,
        "its colours and pictures come along"
    );
    let label = draft.doc().children(&user.into())[1];
    assert_eq!(get(draft.doc(), label, Key::Fill), json!("$kit:ink"));
    assert!(draft.doc().asset(&picture).is_some());
    let part = draft
        .insert_json(
            &path(PAGE),
            At::End,
            &json!({"type": "use", "of": "kit:Row"}),
        )
        .expect("a use");
    let copied = draft
        .copy(
            &format!("{part}/lab00001").parse().expect("a path"),
            &path(PAGE),
            At::End,
            &JsonMap::new(),
        )
        .expect("a copy");
    assert_eq!(get(draft.doc(), copied, Key::Fill), json!("$kit:ink"));
    draft
        .remove_library("kit", Users::Detach)
        .expect("detached");
    assert_eq!(draft.doc().libraries(), []);
    assert!(draft.remove_library("kit", Users::Detach).is_err());
    draft.doc().check().expect("a whole design");
}

#[test]
fn edits_pages() {
    let mut draft = draft(&boxes());
    let second = draft.add_page("Second", None);
    let first = draft.add_page("First", Some(0));
    draft
        .update(
            &second.into(),
            &map(&json!({"name": "Renamed", "background": "#EEE", "w": 4})),
        )
        .expect("a page");
    assert_eq!(draft.warnings().len(), 1);
    draft.move_page(second, 0).expect("a move");
    let names: Vec<&str> = draft.doc().pages().iter().map(|page| &*page.name).collect();
    assert_eq!(names, ["Renamed", "First", "Page 1"]);
    let copy = draft.copy_page(id(PAGE), None).expect("a copy");
    assert_eq!(&*draft.doc().page(copy).expect("it").name, "Page 1 copy");
    assert_eq!(tree(draft.doc(), copy.as_str()), "A(A1 A2) B C");
    let named = draft.copy_page(second, Some("Third")).expect("a copy");
    assert_eq!(
        draft
            .doc()
            .page(named)
            .and_then(|page| page.background.clone()),
        draft
            .doc()
            .page(second)
            .and_then(|page| page.background.clone())
    );
    draft
        .update(&second.into(), &map(&json!({"background": null})))
        .expect("a page");
    draft
        .remove(&copy.into(), Users::Refuse)
        .expect("a page can go");
    for page in [second, first, named] {
        draft
            .remove_page(page, Users::Refuse)
            .expect("a page can go");
    }
    assert!(
        draft
            .remove_page(id(PAGE), Users::Refuse)
            .expect_err("the last one")
            .what
            .contains("at least one page")
    );
    for missing in [
        draft.remove_page(first, Users::Refuse),
        draft.move_page(first, 0),
        draft.update_page(first, &JsonMap::new()),
        draft.copy_page(first, None).map(|_| ()),
    ] {
        assert_eq!(missing.expect_err("it is gone").why, Why::NotFound);
    }
    assert!(
        draft
            .update(&path(PAGE), &map(&json!({"background": "greenish"})))
            .is_err()
    );
    assert!(
        draft
            .update(&path(PAGE), &map(&json!({"name": ""})))
            .is_err()
    );
    draft.doc().check().expect("a whole design");
}

#[test]
fn sets_variables_the_short_way() {
    let mut draft = draft(&blank());
    draft.set_vars(&map(&json!({"$accent": "#2F9E80", "gap": 8, "wide": "120px", "heading": "Fraunces", "cockpit": "B612", "year": "2026", "on": true, "link": "$accent", "text": {"light": "#17231F", "dark": "#FFFFFF", "about": "Body text"}}))).expect("variables");
    let line = |draft: &Draft, name: &str| {
        Json::Object(draft.doc().var(name).expect("a variable").to_json())
    };
    assert_eq!(
        line(&draft, "accent"),
        json!({"var": "accent", "type": "color", "value": "#2F9E80"})
    );
    assert_eq!(line(&draft, "gap")["type"], json!("number"));
    assert_eq!(line(&draft, "wide")["value"], json!(120));
    for (name, words) in [
        ("heading", "Fraunces"),
        ("cockpit", "B612"),
        ("year", "2026"),
    ] {
        assert_eq!(line(&draft, name)["type"], json!("text"), "{name}");
        assert_eq!(line(&draft, name)["value"], json!(words), "{name}");
    }
    assert_eq!(line(&draft, "on")["type"], json!("toggle"));
    assert_eq!(
        line(&draft, "link"),
        json!({"var": "link", "type": "color", "value": "$accent"})
    );
    assert_eq!(
        line(&draft, "text"),
        json!({"var": "text", "type": "color", "value": "#17231F", "when": [{"mode": "dark", "value": "#FFFFFF"}], "about": "Body text"})
    );
    assert_eq!(draft.doc().axes().len(), 1);

    draft
        .set_vars(&map(&json!({"text": "#000000"})))
        .expect("a new base");
    assert_eq!(
        line(&draft, "text")["when"][0]["value"],
        json!("#FFFFFF"),
        "the dark value stays"
    );
    draft
        .set_vars(&map(&json!({"text": {"dark": "#EEEEEE"}})))
        .expect("a new dark value");
    assert_eq!(
        (
            line(&draft, "text")["value"].clone(),
            line(&draft, "text")["when"][0]["value"].clone()
        ),
        (json!("#000000"), json!("#EEEEEE"))
    );
    draft
        .set_vars(&map(&json!({"text": {"about": "Words"}})))
        .expect("a note");
    assert_eq!(line(&draft, "text")["about"], json!("Words"));
    draft
        .set_vars(&map(&json!({"text": {"value": "#111111"}})))
        .expect("a base");
    assert_eq!(line(&draft, "text")["when"][0]["value"], json!("#EEEEEE"));
    draft.set_vars(&map(&json!({"size": {"value": 14, "when": [{"density": "roomy", "value": 16}, {"mode": "dim", "value": 15}]}}))).expect("a variable");
    let axes: Vec<String> = draft
        .doc()
        .axes()
        .iter()
        .map(|axis| format!("{} {}", axis.name, axis.values.join(",")))
        .collect();
    assert_eq!(axes, ["mode light,dark,dim", "density default,roomy"]);

    let warned = draft.warnings().len();
    draft
        .set_vars(&map(&json!({"gap": "wide open"})))
        .expect("words now");
    assert_eq!(draft.warnings().len(), warned + 1);
    for wrong in [
        json!({"": 4}),
        json!({"a:b": 4}),
        json!({"a": [4]}),
        json!({"a": "$nope"}),
        json!({"a": {"hot": 4}}),
        json!({"a": {}}),
        json!({"a": {"type": "color", "value": "greenish"}}),
        json!({"nope": null}),
        json!({"accent": {"light": "red", "dark": 4}}),
    ] {
        assert!(draft.set_vars(&map(&wrong)).is_err(), "{wrong}");
    }
}

#[test]
fn sets_axes() {
    let mut draft = draft(&blank());
    draft
        .set_axes(&map(&json!({"brand": ["blue", "red"]})))
        .expect("an axis");
    draft
        .set_vars(&map(
            &json!({"accent": {"blue": "#0000FF", "red": "#FF0000"}}),
        ))
        .expect("a variable");
    draft
        .set_axes(&map(&json!({"brand": ["blue", "red", "green"]})))
        .expect("more values");
    assert_eq!(draft.doc().axes()[0].values.len(), 3);
    draft
        .insert_json(
            &path(PAGE),
            At::End,
            &json!({"id": "a0000001", "type": "frame", "theme": "red"}),
        )
        .expect("a frame");
    assert_eq!(
        get(draft.doc(), id("a0000001"), Key::Theme),
        json!({"brand": "red"})
    );
    let error = draft
        .update(&path("a0000001"), &map(&json!({"theme": "dark"})))
        .expect_err("no such theme");
    assert!(
        error
            .what
            .contains("there is no theme `dark`. There is brand: blue, red, green"),
        "{error}"
    );
    assert!(
        draft
            .update(&path("a0000001"), &map(&json!({"theme": 4})))
            .is_err()
    );
    draft.set_axes(&map(&json!({"brand": null}))).expect("gone");
    assert_eq!(draft.doc().axes(), []);
    assert_eq!(
        draft.doc().var("accent").expect("it").when,
        [] as [(zoba_file::Theme, zoba_file::VarValue); 0]
    );
    assert!(draft.set_axes(&map(&json!({"brand": []}))).is_err());
    assert!(draft.set_axes(&map(&json!({"brand": ["a", 4]}))).is_err());
    assert!(
        draft
            .update(&path("a0000001"), &map(&json!({"theme": "dark"})))
            .expect_err("none")
            .what
            .contains("no themes yet")
    );
}

/// A design with variables for light and dark, and for two sizes.
fn themed() -> Draft {
    let mut draft = draft(&blank());
    let axes = json!({"mode": ["light", "dark"], "size": ["md", "lg"]});
    draft.set_axes(&map(&axes)).expect("axes");
    let vars = json!({
        "ink": {"light": "#111111", "dark": "#EEEEEE"},
        "text": "$ink",
        "gap": {"value": 8, "when": [{"size": "lg", "mode": "dark", "value": 16}]},
    });
    draft.set_vars(&map(&vars)).expect("variables");
    draft
}

fn theme(pairs: &[(&str, &str)]) -> Theme {
    let own = pairs.iter();
    Theme(
        own.map(|(axis, value)| ((*axis).into(), (*value).into()))
            .collect(),
    )
}

fn line(draft: &Draft, name: &str) -> Json {
    Json::Object(draft.doc().var(name).expect("a variable").to_json())
}

#[test]
fn a_variable_is_something_else_in_one_theme() {
    let mut draft = themed();
    let dark = theme(&[("mode", "dark")]);
    let set = |draft: &mut Draft, name: &str, theme: &Theme, value: Json| {
        let value = Some(&value).filter(|value| !value.is_null());
        draft.set_value(name, theme, value)
    };
    set(&mut draft, "ink", &dark, json!("#FFFFFF")).expect("a colour");
    set(&mut draft, "$ink", &Theme::default(), json!("black")).expect("a colour");
    assert_eq!(
        line(&draft, "ink"),
        json!({"var": "ink", "type": "color", "value": "#000000",
            "when": [{"mode": "dark", "value": "#FFFFFF"}]})
    );
    // What is said for dark and large goes on counting more than dark does.
    set(&mut draft, "gap", &dark, json!(10)).expect("a number");
    set(&mut draft, "gap", &theme(&[("size", "lg")]), json!(12)).expect("a number");
    let gap = |mode: &str, size: &str| {
        let theme = theme(&[("mode", mode), ("size", size)]);
        let var = draft.doc().var("gap").expect("it");
        var.value_in(&theme).to_json()
    };
    let all = [
        gap("light", "md"),
        gap("dark", "md"),
        gap("light", "lg"),
        gap("dark", "lg"),
    ];
    assert_eq!(all, [json!(8), json!(10), json!(12), json!(16)]);
    // Taking it back leaves what is so otherwise.
    set(&mut draft, "ink", &dark, Json::Null).expect("it is gone");
    set(&mut draft, "ink", &dark, Json::Null).expect("nothing to do");
    assert_eq!(line(&draft, "ink").get("when"), None);
    let why = |draft: &mut Draft, name: &str, value: Json| {
        let error = set(draft, name, &dark, value);
        error.expect_err("it can't be done").why
    };
    assert_eq!(why(&mut draft, "ink", json!(4)), Why::Value);
    assert_eq!(why(&mut draft, "nope", json!(4)), Why::NotFound);
}

#[test]
fn a_variable_never_follows_itself() {
    for rings in [
        json!({"ink": "$ink"}),
        json!({"ink": "$text"}),
        json!({"ink": {"light": "#111111", "dark": "$text"}}),
        json!({"a": {"type": "color", "value": "$text"}, "ink": "$a"}),
    ] {
        let mut draft = themed();
        let error = draft.set_vars(&map(&rings)).expect_err("a ring");
        assert_eq!(error.why, Why::Loop, "{rings}");
    }
    let mut draft = themed();
    let dark = theme(&[("mode", "dark")]);
    let error = draft
        .set_value("ink", &dark, Some(&json!("$text")))
        .expect_err("a ring");
    assert_eq!(error.why, Why::Loop);
    // Nor one that isn't there, or that is something else.
    let mut draft = themed();
    for (value, why) in [(json!("$nope"), Why::NotFound), (json!("$gap"), Why::Value)] {
        let error = draft.set_value("ink", &dark, Some(&value));
        assert_eq!(error.expect_err("it can't").why, why);
        for all in [
            json!({"ink": {"type": "color", "value": value}}),
            json!({"ink": {"light": "#111111", "dark": value}}),
        ] {
            let error = draft.set_vars(&map(&all));
            assert_eq!(error.expect_err("it can't").why, why, "{all}");
        }
    }
    // One that goes another way in each theme is none.
    let mut draft = themed();
    let vars = json!({
        "a": {"light": "#111111", "dark": "$ink"},
        "b": {"light": "$a", "dark": "#222222"},
    });
    draft.set_vars(&map(&vars)).expect("no ring");
    let vars = json!({"ink": {"light": "$b", "dark": "#EEEEEE"}});
    draft.set_vars(&map(&vars)).expect("no ring");
}

#[test]
fn renames_themes_everywhere() {
    let mut draft = themed();
    let card = json!({"id": "card0001", "type": "frame", "component": true, "theme": "dark",
        "children": [{"id": "t1tle001", "type": "text", "text": "Rent"}]});
    draft
        .insert_json(&path(PAGE), At::End, &card)
        .expect("a component");
    let user = json!({"id": "use00001", "type": "use", "of": "card0001",
        "theme": {"mode": "dark", "size": "lg"}, "override": {"t1tle001": {"theme": "dark"}}});
    draft
        .insert_json(&path(PAGE), At::End, &user)
        .expect("a use");
    draft
        .rename_axis_value("mode", "dark", "night")
        .expect("another name");
    draft.rename_axis("mode", " look ").expect("another name");
    let axes = draft.doc().axes();
    assert_eq!(&*axes[0].name, "look");
    assert_eq!(axes[0].values, ["light".into(), "night".into()]);
    assert_eq!(
        line(&draft, "gap")["when"],
        json!([{"look": "night", "size": "lg", "value": 16}])
    );
    assert_eq!(
        get(draft.doc(), id("card0001"), Key::Theme),
        json!({"look": "night"})
    );
    assert_eq!(
        get(draft.doc(), id("use00001"), Key::Theme),
        json!({"look": "night", "size": "lg"})
    );
    assert_eq!(
        get(draft.doc(), id("use00001"), Key::Override),
        json!({"t1tle001": {"theme": {"look": "night"}}})
    );
    let mut why = |axis: &str, value: Option<&str>, to: &str| {
        let done = match value {
            Some(value) => draft.rename_axis_value(axis, value, to),
            None => draft.rename_axis(axis, to),
        };
        done.expect_err("it can't be done").why
    };
    assert_eq!(why("nope", None, "a"), Why::NotFound);
    assert_eq!(why("look", Some("nope"), "a"), Why::NotFound);
    assert_eq!(why("look", None, "size"), Why::Taken);
    assert_eq!(why("look", Some("night"), "light"), Why::Taken);
    assert_eq!(why("look", None, "  "), Why::Value);
    assert_eq!(why("look", None, "value"), Why::Value);
    draft.rename_axis("look", "look").expect("nothing to do");
}

#[test]
fn finds_who_follows_a_variable() {
    let mut draft = themed();
    let layers = [
        json!({"id": "a0000001", "type": "rect", "fill": "$ink"}),
        json!({"id": "b0000001", "type": "rect", "fill": "$text"}),
        json!({"id": "c0000001", "type": "frame", "gap": "$gap", "children": [
            {"id": "d0000001", "type": "text", "text": "$ink", "fill": [{"paint": "linear",
                "stops": [["$ink", 0], ["#FFFFFF", 1]]}]}]}),
    ];
    for layer in &layers {
        draft
            .insert_json(&path(PAGE), At::End, layer)
            .expect("a layer");
    }
    let found = |name: &str| {
        let mut all = draft.doc().followers(name);
        all.sort();
        all
    };
    assert_eq!(found("ink"), [id("a0000001"), id("d0000001")]);
    assert_eq!(found("text"), [id("b0000001")]);
    assert_eq!(found("gap"), [id("c0000001")]);
    assert_eq!(found("nope"), []);
}

proptest! {
    #![proptest_config(zoba_file::testing::config(128))]

    /// Whatever is said for one theme is what counts there, and nothing
    /// changes where it doesn't apply.
    #[test]
    fn a_value_counts_where_it_is_said(
        said in prop::collection::vec((0..3_usize, 0..3_usize, 0..100_i32), 1..8),
    ) {
        let mut draft = themed();
        for (mode, size, value) in said {
            // Nothing said about an axis is the third choice.
            let mut own = Theme::default();
            if let Some(mode) = ["light", "dark"].get(mode) {
                own.0.insert("mode".into(), (*mode).into());
            }
            if let Some(size) = ["md", "lg"].get(size) {
                own.0.insert("size".into(), (*size).into());
            }
            let before = draft.doc().var("gap").expect("it").clone();
            draft.set_value("gap", &own, Some(&json!(value))).expect("a number");
            let after = draft.doc().var("gap").expect("it").clone();
            prop_assert_eq!(
                after.when.iter().filter(|(when, _)| *when == own).count(),
                usize::from(!own.0.is_empty())
            );
            for mode in ["light", "dark"] {
                for size in ["md", "lg"] {
                    let now = theme(&[("mode", mode), ("size", size)]);
                    if !own.holds_in(&now) {
                        prop_assert_eq!(before.value_in(&now), after.value_in(&now));
                    }
                }
            }
            // In the theme that is meant, unless more is said about it.
            if own.0.len() == 2 {
                let now = after.value_in(&own).to_json();
                prop_assert_eq!(now, json!(value));
            }
        }
    }

    /// Another name and back again is as if nothing had happened.
    #[test]
    fn themes_get_their_names_back(name in "[a-z]{1,8}") {
        prop_assume!(!matches!(&*name, "mode" | "size" | "light" | "dark" | "value"));
        let mut draft = themed();
        let layer = json!({"type": "frame", "theme": {"mode": "dark", "size": "lg"}});
        draft.insert_json(&path(PAGE), At::End, &layer).expect("a layer");
        let before = draft.doc().to_file(|_| true);
        draft.rename_axis("mode", &name).expect("another name");
        draft.rename_axis_value(&name, "dark", &name).expect("another name");
        draft.rename_axis_value(&name, &name, "dark").expect("the old name");
        draft.rename_axis(&name, "mode").expect("the old name");
        prop_assert_eq!(draft.doc().to_file(|_| true), before);
    }
}

#[test]
fn renames_and_removes_variables_everywhere() {
    let doc = design(&[row()]);
    let mut draft = draft(&doc);
    draft
        .set_vars(&map(
            &json!({"accent": "#2F9E80", "link": "$accent", "words": "Rent due", "size": 14}),
        ))
        .expect("variables");
    draft
        .update(&path(PAGE), &map(&json!({"background": "$accent"})))
        .expect("a page");
    let user = draft.insert_json(&path(PAGE), At::End, &json!({"type": "use", "of": "Row", "stroke": {"paint": "$accent", "width": "$size"}, "override": {"Label": {"fill": "$accent"}}})).expect("a use");
    let text = draft
        .insert_json(
            &path(PAGE),
            At::End,
            &json!({"type": "text", "text": {"var": "words"}, "name": "$accent"}),
        )
        .expect("a text");
    draft.rename_var("accent", "$brand").expect("a new name");
    assert_eq!(
        get(draft.doc(), user, Key::Override),
        json!({"lab00001": {"fill": "$brand"}})
    );
    assert_eq!(
        get(draft.doc(), text, Key::Name),
        json!("$accent"),
        "a name is only words"
    );
    assert_eq!(
        draft.doc().var("link").expect("it").value.to_json(),
        json!("$brand")
    );
    assert_eq!(
        draft.doc().pages()[0]
            .background
            .as_ref()
            .and_then(|color| color.variable())
            .map(|name| &**name),
        Some("brand")
    );
    assert_eq!(
        draft.rename_var("brand", "link").expect_err("taken").why,
        Why::Taken
    );
    assert_eq!(
        draft.rename_var("nope", "x").expect_err("not there").why,
        Why::NotFound
    );
    assert!(draft.rename_var("brand", "a:b").is_err());
    draft.rename_var("brand", "brand").expect("nothing to do");

    draft.move_var("size", 0).expect("a move");
    assert_eq!(&*draft.doc().vars()[0].name, "size");
    assert!(draft.move_var("nope", 0).is_err());

    draft
        .set_vars(&map(&json!({"brand": null, "words": null})))
        .expect("gone");
    assert_eq!(
        get(draft.doc(), user, Key::Stroke),
        json!({"paint": "#2F9E80", "width": "$size"})
    );
    assert_eq!(
        get(draft.doc(), user, Key::Override),
        json!({"lab00001": {"fill": "#2F9E80"}})
    );
    assert_eq!(get(draft.doc(), text, Key::Text), json!("Rent due"));
    assert_eq!(
        draft.doc().var("link").expect("it").value.to_json(),
        json!("#2F9E80")
    );
    assert_eq!(
        draft.doc().pages()[0]
            .background
            .as_ref()
            .and_then(|color| color.literal())
            .map(ToString::to_string),
        Some("#2F9E80".into())
    );
    assert_eq!(
        draft.warnings(),
        [
            "1 layer used `$brand`, so it now has its value, \"#2F9E80\"",
            "1 layer used `$words`, so it now has its value, \"Rent due\""
        ]
    );
}

#[test]
fn assets_with_the_same_short_id_stay_apart() {
    let mut draft = Draft::new(&blank());
    let asset = |content: &str| Asset {
        id: "photo-a1b2c3".parse().unwrap(),
        ..Asset::text("photo.svg", "image/svg+xml", content)
    };
    assert_eq!(draft.add_asset(asset("one")).as_str(), "photo-a1b2c3");
    assert_eq!(draft.add_asset(asset("two")).as_str(), "photo-a1b2c3-2");
    assert_eq!(draft.add_asset(asset("three")).as_str(), "photo-a1b2c3-3");
    // The same content is found again, whatever number it got.
    assert_eq!(draft.add_asset(asset("two")).as_str(), "photo-a1b2c3-2");
    assert_eq!(draft.doc().assets().count(), 3);
    for asset in draft.doc().assets() {
        assert_eq!(draft.doc().asset(&asset.id), Some(asset));
    }
}

#[test]
fn a_layer_names_its_assets_as_they_are_called_here() {
    let asset = |content: &str| Asset {
        id: "logo-1".parse().unwrap(),
        ..Asset::text("logo.svg", "image/svg+xml", content)
    };
    let mut draft = Draft::new(&blank());
    draft.add_asset(asset("one"));
    let mut layer = json!({"type": "frame", "name": "logo-1", "children": [
        {"type": "rect", "fill": ["#FFFFFF", {"paint": "image", "asset": "logo-1"}]},
        {"type": "text", "text": "logo-1"},
        {"type": "text", "text": "my logo-1", "w": 5}]});
    let before = layer.clone();
    draft.stock(&mut layer, [asset("one")]);
    assert_eq!(layer, before);
    draft.stock(&mut layer, [asset("two")]);
    let mut wanted = before;
    wanted["children"][0]["fill"][1]["asset"] = json!("logo-1-2");
    assert_eq!(layer, wanted);
}

#[test]
fn comments_and_assets() {
    let mut draft = draft(&boxes());
    let reply = |text: &str| Reply {
        by: "Claude".into(),
        agent: true,
        at: "2026-12-23T10:00:00Z".into(),
        text: text.into(),
    };
    let comment = draft
        .add_comment(NewComment {
            on: id("a1000001"),
            x: 1.0,
            y: f64::NAN,
            first: reply("Too small"),
        })
        .expect("a comment");
    draft.reply(comment, reply("Fixed")).expect("a reply");
    draft.resolve(comment, true).expect("resolved");
    draft.reword(comment, "Much too small").expect("reworded");
    let now = draft.doc().comment(comment).expect("it");
    assert_eq!(
        (now.replies.len(), now.resolved, &*now.first.text, now.y),
        (1, true, "Much too small", Real::ZERO)
    );
    draft.remove_comment(comment).expect("gone");
    for missing in [
        draft.remove_comment(comment),
        draft.reply(comment, reply("x")),
        draft.resolve(comment, true),
        draft
            .add_comment(NewComment {
                on: id("n0where1"),
                x: 0.0,
                y: 0.0,
                first: reply("x"),
            })
            .map(|_| ()),
    ] {
        assert_eq!(missing.expect_err("not there").why, Why::NotFound);
    }

    let dots = draft.add_asset(Asset::text("dots.js", "text/javascript", "// dots"));
    assert_eq!(
        draft.add_asset(Asset::text("dots.js", "text/javascript", "// dots")),
        dots
    );
    let script = draft
        .insert_json(
            &path(PAGE),
            At::End,
            &json!({"type": "script", "asset": dots.as_str()}),
        )
        .expect("a script");
    let (new, count) = draft
        .swap_asset(
            &dots,
            Asset::text("dots.js", "text/javascript", "// more dots"),
        )
        .expect("a new version");
    assert_eq!(
        (get(draft.doc(), script, Key::Asset), count),
        (json!(new.as_str()), 1)
    );
    assert!(draft.doc().asset(&dots).is_none());
    assert_eq!(
        draft
            .swap_asset(
                &new,
                Asset::text("dots.js", "text/javascript", "// more dots")
            )
            .expect("the same"),
        (new.clone(), 0)
    );
    assert!(
        draft
            .swap_asset(&dots, Asset::text("x", "y", "z"))
            .expect_err("gone")
            .what
            .contains(&format!("There is a `{new}`"))
    );
}

#[test]
fn a_picture_is_found_wherever_it_fills_something() {
    let doc = design(&[
        json!({"id": "card0001", "type": "frame", "component": true, "children": [
            {"id": "ph0t0001", "type": "rect", "name": "Photo", "w": 10, "h": 10,
             "fill": ["#EEEEEE", {"paint": "image", "asset": "sea-1"}]},
        ]}),
        json!({"id": "use00001", "type": "use", "of": "card0001",
               "override": {"ph0t0001": {"fill": {"paint": "image", "asset": "sky-1"}}}}),
        json!({"id": "plain001", "type": "rect", "w": 10, "h": 10, "fill": "#FFFFFF"}),
    ]);
    let filled = |asset: &str| doc.filled_with(&asset.parse().expect("an ID"));
    assert_eq!(filled("sea-1"), [path("ph0t0001")]);
    assert_eq!(filled("sky-1"), [path("use00001/ph0t0001")]);
    assert_eq!(filled("sun-1"), []);
}

#[test]
fn only_what_nothing_uses_is_dropped() {
    let mut draft = draft(&boxes());
    let dots = draft.add_asset(Asset::text("dots.js", "text/javascript", "// dots"));
    draft
        .insert_json(
            &PAGE.parse().expect("a page"),
            At::End,
            &json!({"id": "scr1pt01", "type": "script", "asset": dots.as_str(), "w": 9, "h": 9}),
        )
        .expect("a script");
    assert!(!draft.drop_asset(&dots));
    draft
        .remove(&path("scr1pt01"), Users::Refuse)
        .expect("gone");
    assert!(draft.drop_asset(&dots));
    assert!(draft.doc().asset(&dots).is_none());
    assert!(!draft.drop_asset(&dots), "it is gone already");
}

#[test]
fn looks_over_what_changed() {
    let mut draft = draft(&boxes());
    draft
        .set_vars(&map(&json!({"accent": "#2F9E80", "gap": 4})))
        .expect("variables");
    draft
        .update(
            &path("c0000001"),
            &map(&json!({"fill": ["$acent", "$gap", {"paint": "image", "asset": "n0ne-1"}]})),
        )
        .expect("a fill");
    draft.review();
    assert_eq!(
        draft.warnings(),
        [
            "rect \"C\" (c0000001): `fill` uses `$acent`, which isn't there. Did you mean `accent`?",
            "rect \"C\" (c0000001): `fill` uses `$gap`, which isn't the right type for it",
            "rect \"C\" (c0000001): the asset `n0ne-1` isn't in the file",
        ]
    );
}

#[test]
fn finds_parts_by_names_all_the_way_in() {
    let doc = design(&[
        row(),
        json!({"id": "l1st0001", "type": "frame", "name": "List", "component": true, "children": [
            {"id": "1nner001", "type": "use", "name": "First", "of": "Row"},
            {"id": "1nner002", "type": "use", "name": "Second", "of": "Row"},
        ]}),
        json!({"id": "c0lumn01", "type": "frame", "name": "Column", "component": true, "children": [{"id": "1nner003", "type": "use", "name": "Mine", "of": "List"}]}),
        json!({"id": "use00001", "type": "use", "name": "Left", "of": "Column"}),
    ]);
    let draft = draft(&doc);
    assert_eq!(
        draft.find("Left/Second/Label"),
        Ok(path("use00001/1nner003/1nner002/lab00001"))
    );
    assert_eq!(
        draft.find("Left/Mine/First/Icon"),
        Ok(path("use00001/1nner003/1nner001/ic0n0001"))
    );
    let unclear = draft.find("Left/Label").expect_err("two of them");
    assert_eq!(unclear.why, Why::Unclear);
    assert_eq!(
        unclear.what,
        "2 parts are called \"Label\". Use an ID: 1nner003/1nner001/lab00001, 1nner003/1nner002/lab00001"
    );
    let missing = draft.find("Left/Third/Label").expect_err("no such part");
    assert!(missing.what.starts_with("use \"Left\" (use00001) has no part `Third/Label`. Did you mean `Label`? Its parts: 1nner003 use \"Mine\""), "{missing}");
}

#[test]
fn named_parts_have_to_be_clear() {
    let twice = json!({"id": "tw1ce001", "type": "frame", "name": "Twice", "component": true, "children": [{"id": "same0001", "type": "text", "name": "Same"}, {"id": "same0002", "type": "text", "name": "Same"}]});
    let mut draft = draft(&design(&[twice]));
    let error = draft
        .update(&path("tw1ce001"), &map(&json!({"props": {"a": "Same"}})))
        .expect_err("two of them");
    assert_eq!(
        (error.why, error.what.as_str()),
        (
            Why::Unclear,
            "frame \"Twice\" (tw1ce001): `a`: 2 layers in the component are called \"Same\". Use an ID: same0001, same0002"
        )
    );
    let user = draft
        .insert_json(&path(PAGE), At::End, &json!({"type": "use", "of": "Twice"}))
        .expect("a use");
    let error = draft
        .update(&user.into(), &map(&json!({"variant": "danger"})))
        .expect_err("no variants");
    assert!(error.what.ends_with("\"Twice\" has no variants"), "{error}");
}

#[test]
fn a_library_that_uses_a_library_comes_apart_too() {
    let base = std::sync::Arc::new(design(&[row()]));
    let mut kit = blank();
    kit.link(std::sync::Arc::new([("base".into(), base)].into()));
    let mut kit = Draft::with_ids(&kit, IdMaker::seeded(9));
    kit.add_library("base", "base.zob").expect("a library");
    kit.set_vars(&map(&json!({"ink": "#000001"})))
        .expect("a variable");
    kit.insert_json(
        &path(PAGE),
        At::End,
        &json!({"id": "ch1p0001", "type": "frame", "name": "Chip", "component": true}),
    )
    .expect("a component");
    kit.insert_json(&path(PAGE), At::End, &json!({"id": "card0001", "type": "frame", "name": "Card", "component": true, "fill": "$ink", "children": [
        {"id": "1nner001", "type": "use", "name": "Bill", "of": "base:Row"}, {"id": "1nner002", "type": "use", "name": "Tag", "of": "Chip"},
    ]})).expect("a component");
    let mut doc = blank();
    doc.link(std::sync::Arc::new(
        [("kit".into(), std::sync::Arc::new(kit.finish().0))].into(),
    ));
    let mut draft = Draft::with_ids(&doc, IdMaker::seeded(3));
    draft.add_library("kit", "kit.zob").expect("a library");
    let user = draft
        .insert_json(
            &path(PAGE),
            At::End,
            &json!({"type": "use", "of": "Card", "override": {"Bill/Label": {"text": "Gas"}}}),
        )
        .expect("a use");
    let before = look(draft.doc(), user);
    assert!(before.contains("Gas"));
    draft.detach(&user.into()).expect("plain layers");
    assert_eq!(look(draft.doc(), user), before);
    let [bill, tag] = draft.doc().children(&user.into()) else {
        panic!("two layers")
    };
    assert_eq!(
        (
            get(draft.doc(), *bill, Key::Of),
            get(draft.doc(), *tag, Key::Of)
        ),
        (json!("kit:base:r0w00001"), json!("kit:ch1p0001"))
    );
    let mut removed = Draft::new(draft.doc());
    removed
        .remove_library("kit", Users::Remove)
        .expect("a removal");
    assert_eq!(
        tree(removed.doc(), PAGE),
        "Card",
        "the detached layers stay, without what still used the library"
    );
    draft
        .remove_library("kit", Users::Detach)
        .expect("a removal");
    assert!(draft.doc().layers().all(|layer| layer.kind != Kind::Use));
}

#[test]
fn a_library_gets_another_name_everywhere() {
    let linked = |name: &str, doc: Document| {
        std::sync::Arc::new([(Name::from(name), std::sync::Arc::new(doc))].into())
    };
    let mut kit = blank();
    kit.link(linked("base", design(&[row()])));
    let mut kit = Draft::with_ids(&kit, IdMaker::seeded(9));
    kit.add_library("base", "base.zob").expect("a library");
    kit.set_vars(&map(&json!({"ink": "#000001"})))
        .expect("a variable");
    let card = json!({"id": "card0001", "type": "frame", "name": "Card", "component": true,
        "fill": "$ink"});
    kit.insert_json(&path(PAGE), At::End, &card)
        .expect("a component");
    let mut doc = blank();
    doc.link(linked("kit", kit.finish().0));
    let mut draft = draft(&doc);
    draft.add_library("kit", "kit.zob").expect("a library");
    draft
        .add_library("kitchen", "kitchen.zob")
        .expect("a library");
    draft
        .set_vars(&map(&json!({"text": "$kit:ink"})))
        .expect("a variable");
    let slip = draft.set_vars(&map(&json!({"text": "$kit:inc"})));
    let slip = slip.expect_err("a slip").what;
    assert!(slip.ends_with("Did you mean `kit:ink`?"), "{slip}");
    let price = draft.set_vars(&map(&json!({"price": "$450.00"})));
    let price = price.expect_err("it may be a price").what;
    assert!(
        price.ends_with("are written {\"type\":\"text\",\"value\":\"$450.00\"}"),
        "{price}"
    );
    let mut insert = |layer: Json| {
        draft
            .insert_json(&path(PAGE), At::End, &layer)
            .expect("a layer")
    };
    let card = insert(json!({"type": "use", "of": "Card"}));
    let row = insert(json!({"type": "use", "of": "kit:base:r0w00001"}));
    let own = insert(json!({"type": "rect", "fill": "$kit:ink", "stroke": "$kitchen:ink"}));
    let before = look(draft.doc(), card);
    draft.rename_library("kit", " ui ").expect("another name");
    let names = draft.doc().libraries().iter().map(|own| &*own.name);
    assert_eq!(names.collect::<Vec<_>>(), ["ui", "kitchen"]);
    let doc = draft.doc();
    assert_eq!(get(doc, card, Key::Of), json!("ui:card0001"));
    assert_eq!(get(doc, row, Key::Of), json!("ui:base:r0w00001"));
    assert_eq!(get(doc, own, Key::Fill), json!("$ui:ink"));
    assert_eq!(get(doc, own, Key::Stroke)["paint"], json!("$kitchen:ink"));
    assert_eq!(
        line(&draft, "text")["value"],
        json!("$ui:ink"),
        "variables come along"
    );
    assert_eq!(look(doc, card), before);
    let mut why = |from: &str, to: &str| {
        let done = draft.rename_library(from, to);
        done.expect_err("it can't be done").why
    };
    assert_eq!(why("kit", "a"), Why::NotFound);
    assert_eq!(why("ui", "kitchen"), Why::Taken);
    assert_eq!(why("ui", "a:b"), Why::Value);
    assert_eq!(why("ui", " "), Why::Value);
    draft.rename_library("ui", "ui").expect("nothing to do");
}

#[test]
fn variables_can_follow_any_type() {
    let mut draft = draft(&blank());
    draft
        .set_vars(&map(
            &json!({"gap": 8, "on": true, "font": "Inter", "a": "$gap", "b": "$on", "c": "$font"}),
        ))
        .expect("variables");
    let kinds: Vec<&str> = ["a", "b", "c"]
        .iter()
        .map(|name| draft.doc().var(name).expect("a variable").value.type_name())
        .collect();
    assert_eq!(kinds, ["number", "toggle", "text"]);
    draft
        .set_vars(&map(
            &json!({"gap": {"value": 8, "when": [{"size": "lg", "value": 12}]}}),
        ))
        .expect("a variable");
    draft
        .set_vars(&map(
            &json!({"gap": {"value": 8, "when": [{"size": "xl", "value": 16}]}}),
        ))
        .expect("a variable");
    draft
        .set_vars(&map(
            &json!({"night": {"value": 8, "when": [{"mode": "dark", "value": 16}]}}),
        ))
        .expect("a variable");
    let axes: Vec<String> = draft
        .doc()
        .axes()
        .iter()
        .map(|axis| axis.values.join(","))
        .collect();
    assert_eq!(axes, ["default,lg,xl", "light,dark"]);
    // Changing every value changes the type. Changing one can't.
    draft
        .set_vars(&map(
            &json!({"night": {"light": "#FFFFFF", "dark": "#000000"}}),
        ))
        .expect("a colour now");
    assert_eq!(
        draft.doc().var("night").expect("it").value.type_name(),
        "color"
    );
    let error = draft
        .set_vars(&map(&json!({"night": {"dark": 4}})))
        .expect_err("not a colour");
    assert!(
        error
            .what
            .starts_with("variable `night`: dark: expected a colour"),
        "{error}"
    );
}

#[test]
fn moves_comments_and_the_design_has_a_name() {
    let mut draft = draft(&boxes());
    let first = Reply {
        by: "Ada".into(),
        agent: false,
        at: "2026-12-23T10:00:00Z".into(),
        text: "Here".into(),
    };
    let comment = draft
        .add_comment(NewComment {
            on: id("a0000001"),
            x: 1.0,
            y: 2.0,
            first,
        })
        .expect("a comment");
    draft
        .move_comment(comment, id("b0000001"), 3.0, 4.0)
        .expect("a move");
    assert_eq!(
        draft.doc().comment(comment).map(|comment| comment.on),
        Some(id("b0000001"))
    );
    assert!(
        draft
            .move_comment(comment, id("n0where1"), 0.0, 0.0)
            .is_err()
    );
    assert!(
        draft
            .move_comment(id("n0where1"), id("b0000001"), 0.0, 0.0)
            .is_err()
    );
    draft
        .remove(&path("b0000001"), Users::Refuse)
        .expect("a removal");
    assert!(
        draft.doc().comment(comment).is_none(),
        "it goes with what it was on"
    );
    draft.rename("New name");
    assert_eq!(&**draft.doc().name(), "New name");
}

#[test]
fn looks_over_uses_too() {
    let doc = design(&[
        row(),
        json!({"id": "use00001", "type": "use", "of": "Row", "set": {"label": "Gas"}}),
    ]);
    let mut draft = draft(&doc);
    // Names the component no longer has, and too many problems to list.
    draft
        .update(&path("r0w00001"), &map(&json!({"props": {"label": null}})))
        .expect("a change");
    draft
        .update(&path("use00001"), &map(&json!({"x": 1})))
        .expect("a change");
    let many: Vec<Json> = (0..30)
        .map(|at| json!({"type": "rect", "name": format!("R{at}"), "fill": "$nope"}))
        .collect();
    draft
        .insert_json(
            &path(PAGE),
            At::End,
            &json!({"type": "frame", "children": many}),
        )
        .expect("a frame");
    draft.review();
    assert_eq!(
        draft.warnings()[0],
        "use of \"Row\" (use00001): `label` can't be set: the component has no part with this name"
    );
    assert_eq!(
        draft.warnings().last().map(String::as_str),
        Some("and 11 more like these")
    );
    let (mut doc, _) = draft.finish();
    doc.cut(id("r0w00001"));
    let mut draft = Draft::new(&doc);
    draft
        .update(&path("use00001"), &map(&json!({"x": 2})))
        .expect("a change");
    draft.review();
    assert_eq!(
        draft.warnings(),
        ["use (use00001): its component r0w00001 isn't there"]
    );
    assert!(
        draft
            .detach(&path("use00001"))
            .expect_err("nothing to turn it into")
            .what
            .contains("isn't here")
    );
    assert!(
        draft
            .update(&path("use00001"), &map(&json!({"set": {"label": "x"}})))
            .is_err()
    );
    assert!(
        draft
            .update(&path("use00001"), &map(&json!({"variant": "x"})))
            .is_err()
    );
}

#[test]
fn a_part_named_for_the_component_itself() {
    let doc = design(&[
        json!({"id": "card0001", "type": "frame", "name": "Card", "component": true, "fill": "#FFFFFF", "props": {"tone": {"layer": "card0001", "key": "fill"}}}),
        json!({"id": "h0lder01", "type": "frame", "name": "Holder", "component": true, "children": [{"id": "1nner001", "type": "use", "name": "Inner", "of": "Card"}]}),
        json!({"id": "use00001", "type": "use", "of": "Holder"}),
        json!({"id": "use00002", "type": "use", "of": "Card"}),
    ]);
    let mut draft = draft(&doc);
    draft
        .update(
            &path("use00001/1nner001"),
            &map(&json!({"set": {"tone": "#EEEEEE"}})),
        )
        .expect("a part");
    assert_eq!(
        get(draft.doc(), id("use00001"), Key::Override),
        json!({"1nner001": {"fill": "#EEEEEE"}})
    );
    draft
        .update(
            &path("use00001/1nner001"),
            &map(&json!({"set": {"tone": null}})),
        )
        .expect("back to how it was");
    draft
        .update(
            &path("use00002"),
            &map(&json!({"set": {"tone": "#EEEEEE"}})),
        )
        .expect("a part");
    draft
        .update(&path("use00002"), &map(&json!({"set": {"tone": null}})))
        .expect("back to how it was");
    assert_eq!(get(draft.doc(), id("use00002"), Key::Set), Json::Null);
    // Saying it for the use itself is the same as saying it by its name, so
    // whoever says it last is heard.
    for (keys, set) in [
        (json!({"fill": "#111111"}), json!({"tone": "#111111"})),
        (
            json!({"set": {"tone": "#222222"}}),
            json!({"tone": "#222222"}),
        ),
        (json!({"fill": "#333333"}), json!({"tone": "#333333"})),
        (json!({"fill": null}), Json::Null),
    ] {
        draft
            .update(&path("use00002"), &map(&keys))
            .expect("a fill");
        assert_eq!(get(draft.doc(), id("use00002"), Key::Set), set, "{keys}");
        assert_eq!(get(draft.doc(), id("use00002"), Key::Fill), Json::Null);
    }
    assert_eq!(
        draft.find("use00002/card0001"),
        Ok(path("use00002")),
        "a component's outermost layer is the use itself"
    );
}

#[test]
fn a_theme_that_is_not_there_is_mentioned() {
    let mut draft = Draft::new(&design(&[
        json!({"id": "card0001", "type": "frame", "name": "Card"}),
    ]));
    let card = path("card0001");
    let warned = |draft: &mut Draft, theme: Json| {
        draft.forget_warnings();
        draft.update(&card, &map(&json!({"theme": theme}))).unwrap();
        draft.review();
        draft.warnings().to_vec()
    };
    assert_eq!(
        warned(&mut draft, json!({"mode": "dark"})),
        [
            "frame \"Card\" (card0001): there is no theme `mode: dark`. This file has no themes \
             yet. `setAxes` adds one"
        ]
    );
    draft
        .set_axes(&map(&json!({"mode": ["light", "dark"]})))
        .unwrap();
    assert!(warned(&mut draft, json!({"mode": "light"})).is_empty());
    let odd = warned(&mut draft, json!({"mode": "dusk"}));
    assert_eq!(
        odd,
        ["frame \"Card\" (card0001): there is no theme `mode: dusk`. `mode` is light or dark"]
    );
    let odd = warned(&mut draft, json!({"size": "big"}));
    assert_eq!(
        odd,
        ["frame \"Card\" (card0001): there is no theme `size: big`. There are themes for mode"]
    );
}

#[test]
fn a_layer_described_in_json_takes_the_place_of_another() {
    let row = json!({
        "id": "row00001", "type": "frame", "name": "Row", "layout": "row", "w": 200, "children": [
            {"id": "rent0001", "type": "text", "name": "Rent", "text": "Rent"},
            {"id": "gas00001", "type": "text", "name": "Gas", "text": "Gas"},
        ],
    });
    let mut draft = Draft::new(&design(&[row]));
    // In a row `grow` means to fill, which only makes sense in there.
    let new = json!({"type": "frame", "name": "Rent row", "flexGrow": 1, "children": [{"type": "text", "text": "R7,500"}]});
    let id = draft.replace_json(&path("rent0001"), &new).unwrap();
    assert_eq!(id.to_string(), "rent0001");
    let doc = draft.doc();
    let children = doc.children(&path("row00001"));
    assert_eq!(
        children,
        ["rent0001", "gas00001"].map(|id| id.parse().unwrap())
    );
    let made = doc.layer(id).unwrap().to_json();
    assert_eq!(
        (&made["name"], &made["w"]),
        (&json!("Rent row"), &json!("fill"))
    );
    assert_eq!(doc.children(&id.into()).len(), 1);
    let wrong = draft.replace_json(&path("gas00001"), &json!({"type": "sofa"}));
    assert!(wrong.is_err());
    let gone = draft.replace_json(&path("gone0001"), &json!({"type": "rect"}));
    assert!(gone.is_err());
}

#[test]
fn variables_can_be_given_in_any_order() {
    let mut draft = Draft::new(&blank());
    draft
        .set_vars(&map(&json!({
            "button": {"light": "$brand", "dark": "$soft"},
            "$brand": "$green",
            "soft": "#7FE0C4",
            "green": "#2F9E80",
        })))
        .unwrap();
    let names: Vec<_> = draft
        .doc()
        .vars()
        .iter()
        .map(|var| var.name.to_string())
        .collect();
    assert_eq!(names, ["button", "brand", "soft", "green"]);
    // A ring can't be read, and says so.
    let ring = json!({"one": "$two", "two": "$one"});
    let error = draft.set_vars(&map(&ring)).unwrap_err();
    assert!(
        error.to_string().contains("there is no variable `two`"),
        "{error}"
    );
}

/// A use of [`row`] with something changed in every way there is.
fn changed_use() -> Document {
    let doc = design(&[
        row(),
        json!({"id": "use00001", "type": "use", "of": "Row", "name": "Mine", "x": 10, "y": 20, "w": 400, "fill": "#FF0000", "locked": true, "set": {"label": "Gas"}, "override": {"Label": {"fill": "#FF0000"}, "Icon": {"fill": "#00FF00"}}}),
    ]);
    let mut draft = draft(&doc);
    draft
        .insert_json(
            &path("use00001/sl0t0001"),
            At::End,
            &json!({"id": "fill0001", "type": "text", "text": "Extra"}),
        )
        .unwrap();
    draft
        .replace(&path("use00001/ic0n0001"), &Spec::new(Kind::Ellipse))
        .unwrap();
    draft.finish().0
}

#[test]
fn a_use_goes_back_to_its_component() {
    let doc = changed_use();
    let before = doc.layer_count();
    let mut draft = draft(&doc);
    draft.reset(&path("use00001")).unwrap();
    let mut now = draft.doc().layer(id("use00001")).unwrap().to_json();
    now.shift_remove("in");
    assert_eq!(
        Json::Object(now),
        json!({"layer": "use00001", "type": "use", "name": "Mine", "x": 10, "y": 20, "of": "r0w00001", "locked": true})
    );
    assert_eq!(draft.doc().layer_count(), before - 2);
    draft.doc().check().unwrap();
}

#[test]
fn a_part_goes_back_to_its_component() {
    let doc = changed_use();
    let mut draft = draft(&doc);
    draft.reset(&path("use00001/lab00001")).unwrap();
    let user = id("use00001");
    assert_eq!(get(draft.doc(), user, Key::Set), Json::Null);
    assert_eq!(get(draft.doc(), user, Key::Fill), json!("#FF0000"));
    assert!(draft.doc().layer(id("fill0001")).is_some());
    draft.reset(&path("use00001/sl0t0001")).unwrap();
    assert!(draft.doc().layer(id("fill0001")).is_none());
    assert_eq!(draft.doc().children(&path("use00001")).len(), 1);
    draft.reset(&path("use00001/ic0n0001")).unwrap();
    assert!(draft.doc().children(&path("use00001")).is_empty());
    assert_eq!(get(draft.doc(), user, Key::Override), Json::Null);
    draft.doc().check().unwrap();
    let error = draft.reset(&path("r0w00001")).unwrap_err();
    assert!(
        error.what.contains("there is nothing to go back to"),
        "{error}"
    );
}

#[test]
fn what_only_a_library_has_comes_along() {
    let photo = Asset::text("photo", "image/svg+xml", "<svg/>");
    let id_of = photo.id.clone();
    let mut kit = crate::testing::design_with(
        &[photo],
        &[
            json!({"id": "card0001", "type": "frame", "component": true, "children": [
                {"id": "pic00001", "type": "rect", "w": 10, "h": 10,
                    "fill": {"paint": "image", "asset": id_of.as_str()}},
            ]}),
        ],
    );
    // The library's library has another one.
    let deep = Asset::text("deep", "image/svg+xml", "<svg id='deep'/>");
    let base = crate::testing::design_with(std::slice::from_ref(&deep), &[]);
    kit.link(std::sync::Arc::new(
        [("base".into(), std::sync::Arc::new(base))].into(),
    ));
    let mut draft = draft(&blank());
    draft.link(std::sync::Arc::new(
        [("kit".into(), std::sync::Arc::new(kit))].into(),
    ));
    let user = draft
        .insert_json(
            &path(PAGE),
            At::End,
            &json!({"type": "use", "of": "kit:card0001"}),
        )
        .unwrap();
    let part = Path::from(user).join(id("pic00001"));
    let faint = json!({"paint": "image", "asset": id_of.as_str(), "opacity": 0.5});
    draft.update(&part, &map(&json!({"fill": faint}))).unwrap();
    assert!(draft.doc().asset(&id_of).is_none());
    draft.bring_assets(user);
    assert!(draft.doc().asset(&id_of).is_some());
    let own = json!({"paint": "image", "asset": deep.id.as_str()});
    draft.update(&part, &map(&json!({"fill": own}))).unwrap();
    draft.bring_assets(user);
    assert!(draft.doc().asset(&deep.id).is_some());
    // Where there are no libraries, there is nothing to look for.
    let mut plain = Draft::new(&blank());
    plain.bring_assets(user);
    assert_eq!(plain.doc().assets().count(), 0);
}

#[test]
fn a_path_without_a_place_stands_where_its_data_says() {
    let mut draft = Draft::new(&blank());
    let mut measured = Vec::new();
    let layer = json!({"type": "frame", "id": "fig00001", "w": 200, "h": 100, "children": [
        {"type": "path", "id": "line0001", "d": "M20 30L60 70"},
        {"type": "path", "id": "line0002", "d": "M20 30L60 70", "x": 0},
        {"type": "path", "id": "line0003", "d": "M20 30L60 70", "w": 10, "h": 10},
        {"type": "path", "id": "line0004", "d": "M20 30L60 70", "viewBox": "0 0 80 80"},
        {"type": "path", "id": "line0005", "d": "nothing"},
        {"type": "row", "id": "row00001", "children": [
            {"type": "path", "id": "line0006", "d": "M20 30L60 70"},
            {"type": "path", "id": "line0007", "d": "M20 30L60 70", "place": "free"},
        ]},
    ]});
    let mut outline = |data: &str| {
        measured.push(data.to_owned());
        data.starts_with('M').then_some(Rect {
            x: 20.0,
            y: 30.0,
            w: 40.0,
            h: 40.0,
        })
    };
    let into = path(PAGE);
    draft
        .insert_drawn(&into, At::End, &layer, &mut outline)
        .unwrap();
    let at = |name: &str| {
        let layer = draft.doc().layer(id(name)).unwrap();
        [Key::X, Key::Y].map(|key| layer.to_json().get(key.name())?.as_f64())
    };
    let there = [Some(20.0), Some(30.0)];
    assert_eq!((at("line0001"), at("line0007")), (there, there));
    for name in ["line0002", "line0003", "line0004", "line0005", "line0006"] {
        assert_ne!(at(name), there, "{name}");
    }
    assert_eq!(measured.len(), 3, "only where it matters");
}
