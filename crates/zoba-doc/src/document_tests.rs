//
//  Zoba
//  document_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use serde_json::{Value as Json, json};
use zoba_file::{Asset, Bind, IdMaker, VarValue};

use super::*;
use crate::{
    At, Draft,
    testing::{PAGE, blank, design, id, map, path},
};

fn nested() -> Document {
    design(&[
        json!({"id": "a0000001", "type": "frame", "name": "A", "children": [
            {"id": "a1000001", "type": "frame", "children": [{"id": "a1100001", "type": "text", "text": "Hi"}]},
            {"id": "a2000001", "type": "text"},
        ]}),
        json!({"id": "b0000001", "type": "rect"}),
    ])
}

#[test]
fn opens_what_it_saved() {
    let mut draft = Draft::with_ids(&nested(), IdMaker::seeded(3));
    let kept = draft.add_asset(Asset::text("dots.js", "text/javascript", "// dots"));
    let dropped = draft.add_asset(Asset::text("old.js", "text/javascript", "// old"));
    let (doc, _) = draft.finish();
    let file = doc.to_file(|asset| *asset == kept);
    let again = Document::from_file(file);
    assert!(again.asset(&kept).is_some());
    assert!(again.asset(&dropped).is_none());
    assert_eq!(again.layers, doc.layers);
    assert_eq!(again.children, doc.children);
    assert_eq!(
        (again.id(), again.name(), again.header()),
        (doc.id(), doc.name(), doc.header())
    );
}

#[test]
fn takes_one_more_page_for_a_moment() {
    let mut draft = Draft::with_ids(&nested(), IdMaker::seeded(3));
    draft
        .set_vars(&map(&json!({"ink": "#111111"})))
        .expect("a variable");
    let (doc, _) = draft.finish();
    let page = id("extra001");
    let mut top = Layer::new(id("e0000001"), Path::from(page), Kind::Frame);
    top.set(Key::Name, Value::Text("Drawn".into()));
    let inside = Layer::new(id("e1000001"), Path::from(top.id), Kind::Rect);
    let lines = PageLines {
        page: Page::new(page, "Drawn"),
        layers: vec![top, inside],
        comments: Vec::new(),
    };
    let var = |name: &str, color: &str| {
        let color = color.parse().expect("a colour");
        Var::new(name, VarValue::Color(Bind::Is(color)))
    };
    let more = doc.with_page(
        lines,
        vec![var("ink", "#FFFFFF"), var("ink/half", "#888888")],
    );
    more.check().expect("a whole design");
    assert_eq!(more.children(&page.into()), [id("e0000001")]);
    assert_eq!(more.children(&path("e0000001")), [id("e1000001")]);
    assert_eq!(more.page_of(id("e1000001")), Some(page));
    assert_eq!(more.layer_count(), doc.layer_count() + 2);
    assert_eq!(
        more.var("ink"),
        doc.var("ink"),
        "the design's own comes first"
    );
    assert!(more.var("ink/half").is_some() && doc.var("ink/half").is_none());
    assert_eq!(doc.pages().len() + 1, more.pages().len());
}

#[test]
fn knows_where_layers_are() {
    let doc = nested();
    let above: Vec<Id> = doc.above(id("a1100001")).map(|layer| layer.id).collect();
    assert_eq!(above, [id("a1000001"), id("a0000001")]);
    assert_eq!(doc.top_of(id("a1100001")), Some(id("a0000001")));
    assert_eq!(doc.top_of(id("b0000001")), Some(id("b0000001")));
    assert_eq!(doc.top_of(id("n0where1")), None);
    assert_eq!(doc.page_of(id("a1100001")), Some(id(PAGE)));
    assert_eq!(doc.page_of(id(PAGE)), Some(id(PAGE)));
    assert_eq!(doc.page_of(id("n0where1")), None);
    assert!(doc.is_inside(id("a1100001"), id("a0000001")));
    assert!(doc.is_inside(id("a1100001"), id(PAGE)));
    assert!(!doc.is_inside(id("b0000001"), id("a0000001")));
    assert!(doc.knows(id(PAGE)) && doc.knows(id("a2000001")) && !doc.knows(id("n0where1")));
    assert_eq!(doc.place_in_order(id("a1100001")), [0, 0, 0, 0]);
    assert_eq!(doc.place_in_order(id("a2000001")), [0, 0, 1]);
    assert_eq!(doc.layer_count(), 5);
}

#[test]
fn visits_layers_in_drawing_order() {
    let doc = nested();
    let mut seen = Vec::new();
    doc.walk(&path(PAGE), &mut |layer, depth| {
        seen.push(format!("{}{}", ".".repeat(depth), layer.id));
        layer.id != id("a1000001")
    });
    assert_eq!(
        seen,
        ["a0000001", ".a1000001", ".a2000001", "b0000001"],
        "it goes no further into the one it was told to skip"
    );
}

#[test]
fn gives_layers_a_title() {
    let doc = design(&[
        json!({"id": "r0w00001", "type": "frame", "name": "Row", "component": true}),
        json!({"id": "use00001", "type": "use", "of": "Row"}),
        json!({"id": "use00002", "type": "use", "of": "Row", "name": "Mine"}),
        json!({"id": "text0001", "type": "text", "text": "Rent due"}),
        json!({"id": "text0002", "type": "text", "text": ["Rent ", {"text": "due", "weight": 700}]}),
        json!({"id": "text0003", "type": "text", "text": {"var": "words"}}),
        json!({"id": "b0x00001", "type": "frame"}),
    ]);
    let title = |of: &str| {
        doc.title(doc.layer(id(of)).expect("a layer"))
            .map(std::borrow::Cow::into_owned)
    };
    assert_eq!(title("use00001").as_deref(), Some("Row"));
    assert_eq!(title("use00002").as_deref(), Some("Mine"));
    assert_eq!(title("text0001").as_deref(), Some("Rent due"));
    assert_eq!(title("text0002").as_deref(), Some("Rent due"));
    assert_eq!(title("text0003"), None);
    assert_eq!(title("b0x00001"), None);
}

#[test]
fn lists_components_and_picks_variants() {
    let doc = design(&[
        json!({"id": "plain001", "type": "frame", "name": "Plain", "component": true}),
        json!({"id": "butt0n01", "type": "frame", "name": "Button", "variants": {"tone": ["primary", "danger"], "size": ["md", "lg"]}, "children": [
            {"id": "pr1mary1", "type": "frame", "component": true, "variant": {"tone": "primary"}},
            {"id": "danger01", "type": "frame", "component": true, "variant": {"tone": "danger", "size": "md"}},
            {"id": "danger02", "type": "frame", "component": true, "variant": {"tone": "danger", "size": "lg"}},
            {"id": "n0te0001", "type": "note"},
        ]}),
        json!({"id": "empty001", "type": "frame", "name": "Empty", "variants": {"tone": ["a"]}}),
    ]);
    let names: Vec<&str> = doc.components().iter().map(|layer| layer.name()).collect();
    assert_eq!(names, ["Plain", "Button", "Empty"]);
    assert_eq!(doc.variants(id("butt0n01")).count(), 3);
    let shown = |of: &str, wanted: Json| {
        let wanted: Vec<(Name, Name)> = wanted
            .as_object()
            .expect("an object")
            .iter()
            .map(|(axis, value)| (axis.as_str().into(), value.as_str().expect("a word").into()))
            .collect();
        doc.shown_by(
            &Ref::from(id(of)),
            Some(&Theme(wanted.into_iter().collect())),
        )
        .map(|shown| shown.layer.id.to_string())
    };
    assert_eq!(shown("butt0n01", json!({})).as_deref(), Some("pr1mary1"));
    assert_eq!(
        shown("butt0n01", json!({"tone": "danger"})).as_deref(),
        Some("danger01")
    );
    assert_eq!(
        shown("butt0n01", json!({"tone": "danger", "size": "lg"})).as_deref(),
        Some("danger02")
    );
    assert_eq!(
        shown("butt0n01", json!({"tone": "primary", "size": "lg"})).as_deref(),
        Some("pr1mary1"),
        "a variant that says nothing about size is for every size"
    );
    assert_eq!(
        shown("butt0n01", json!({"tone": "gone"})).as_deref(),
        Some("pr1mary1"),
        "one that isn't there shows the first"
    );
    assert_eq!(shown("empty001", json!({})), None);
    assert_eq!(shown("n0where1", json!({})), None);
}

#[test]
fn reaches_libraries_of_libraries() {
    let base =
        design(&[json!({"id": "base0001", "type": "frame", "name": "Base", "component": true})]);
    let mut kit =
        design(&[json!({"id": "k1t00001", "type": "frame", "name": "Kit", "component": true})]);
    let base = Arc::new(base);
    kit.link(Arc::new([("base".into(), Arc::clone(&base))].into()));
    let kit = Arc::new(kit);
    let mut doc = blank();
    doc.link(Arc::new([("kit".into(), Arc::clone(&kit))].into()));
    let found = |of: &str| {
        doc.component(&of.parse().expect("a reference"))
            .map(|found| found.layer.name().to_owned())
    };
    assert_eq!(found("kit:k1t00001").as_deref(), Some("Kit"));
    assert_eq!(found("kit:base:base0001").as_deref(), Some("Base"));
    assert_eq!(found("kit:n0where1"), None);
    assert_eq!(found("nope:k1t00001"), None);
    assert_eq!(doc.name_for(&kit).as_deref(), Some("kit"));
    assert_eq!(doc.name_for(&base).as_deref(), Some("kit:base"));
    assert_eq!(doc.name_for(&blank()), None);
}

#[test]
fn lists_what_it_refers_to() {
    let doc = design(&[
        json!({"id": "r0w00001", "type": "frame", "name": "Row", "component": true, "fill": "$paper"}),
        json!({"id": "use00001", "type": "use", "of": "Row", "stroke": {"paint": {"paint": "image", "asset": "cat-123456"}, "width": 1}}),
    ]);
    let mut draft = Draft::new(&doc);
    draft
        .set_vars(&map(&json!({"paper": "#FFFFFF", "sheet": "$paper"})))
        .expect("variables");
    draft
        .update_page(id(PAGE), &map(&json!({"background": "$sky"})))
        .expect("a page");
    let found = draft.doc().references();
    let vars: Vec<&str> = found.vars.iter().map(|name| &**name).collect();
    assert_eq!(vars, ["paper", "sky"]);
    assert_eq!(
        found
            .assets
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
        ["cat-123456"]
    );
    assert_eq!(found.components.len(), 1);
}

#[test]
fn notices_contradictions() {
    let broken = |change: &dyn Fn(&mut Document)| {
        let mut doc = nested();
        change(&mut doc);
        doc.check().expect_err("it is broken").0
    };
    assert!(
        broken(&|doc| doc
            .children
            .insert(path("b0000001"), Arc::from([]))
            .map_or((), |_| ()))
        .contains("empty list")
    );
    assert!(
        broken(&|doc| {
            doc.layers.remove(&id("a2000001"));
        })
        .contains("lists a2000001, which isn't there")
    );
    assert!(
        broken(&|doc| {
            doc.children.remove(&path("a1000001"));
        })
        .contains("4 layers are listed, but there are 5")
    );
    assert!(
        broken(&|doc| {
            doc.layers.remove(&id("a1000001"));
        })
        .contains("isn't there")
    );
    assert!(broken(&|doc| doc.list(&path("b0000001"), vec![id("a2000001")])).contains("a2000001"));
    assert!(
        broken(&|doc| {
            let layer = doc.layers[&id("a2000001")].clone();
            doc.layers.insert(id("a1100001"), layer);
        })
        .contains("a1100001")
    );
    // A ring that no page leads to.
    assert!(
        broken(&|doc| {
            doc.unlist(id("a0000001"));
            doc.attach(id("a0000001"), &path("a2000001"), 0);
        })
        .contains("can be reached from a page")
    );
    assert!(broken(&|doc| doc.pages = Arc::default()).contains("isn't there"));
    let mut draft = Draft::new(&nested());
    let first = zoba_file::Reply {
        by: "Claude".into(),
        agent: true,
        at: "2026-12-23T10:00:00Z".into(),
        text: "Hm".into(),
    };
    draft
        .add_comment(crate::NewComment {
            on: id("b0000001"),
            x: 0.0,
            y: 0.0,
            first,
        })
        .expect("a comment");
    let (mut doc, _) = draft.finish();
    doc.unlist(id("b0000001"));
    doc.layers.remove(&id("b0000001"));
    assert!(doc.check().expect_err("it is broken").0.contains("comment"));
    let mut empty = blank();
    empty.pages = Arc::default();
    assert_eq!(
        empty.check().expect_err("it is broken").0,
        "there are no pages"
    );
}

#[test]
fn has_room_only_where_layers_can_be() {
    let doc = design(&[
        json!({"id": "r0w00001", "type": "frame", "name": "Row", "component": true}),
        json!({"id": "use00001", "type": "use", "of": "Row"}),
    ]);
    assert!(
        doc.has_room(&path(PAGE))
            && doc.has_room(&path("r0w00001"))
            && doc.has_room(&path("use00001/r0w00001"))
    );
    assert!(!doc.has_room(&path("n0where1")) && !doc.has_room(&path("r0w00001/use00001")));
    assert_eq!(doc.children(&path("n0where1")), []);
    let mut draft = Draft::new(&doc);
    draft
        .insert_json(&path(PAGE), At::End, &json!({"type": "rect"}))
        .expect("a rect");
    assert_ne!(*draft.doc(), doc);
    assert_eq!(doc, doc.clone());
}

#[test]
fn takes_over_only_the_assets_it_needs() {
    let asset = |name: &str| Asset::text(name, "text/javascript", name);
    let (dots, lines, more) = (asset("dots.js"), asset("lines.js"), asset("more.js"));
    let script = |id: &str, of: &Asset| json!({"id": id, "type": "script", "asset": of.id.as_str(), "w": 10, "h": 10});
    let all = crate::testing::design_with(
        &[dots.clone(), lines.clone(), more],
        &[script("d0ts0001", &dots), script("l1nes001", &lines)],
    );
    let file = all.to_file(|id| *id == lines.id);
    let mut doc = Document::from_file(file);
    assert_eq!(doc.assets().count(), 1);
    doc.borrow_assets(&blank());
    assert_eq!(doc.assets().count(), 1);
    doc.borrow_assets(&all);
    assert_eq!(doc.assets().count(), 2);
    assert_eq!(doc.asset(&dots.id), all.asset(&dots.id));
}
