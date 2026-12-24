//
//  Zoba
//  clip_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use serde_json::{Value as Json, json};
use zoba_file::Asset;

use super::*;
use crate::{
    Node, Resolver, Users,
    testing::{PAGE, design, design_with, id, map, path},
};

/// A design with a button, a screen that uses it, variables and a picture.
fn source() -> Document {
    let picture = Asset::from_picture("photo", PIXEL.to_vec()).unwrap();
    let doc = design_with(
        std::slice::from_ref(&picture),
        &[
            json!({"id": "button00", "type": "frame", "component": true, "name": "Button",
                "props": {"label": {"layer": "label000", "key": "text"}},
                "fill": "$brand", "children": [
                    {"id": "label000", "type": "text", "name": "Label", "text": "Pay"}]}),
            json!({"id": "screen00", "type": "frame", "name": "Home", "w": 100, "h": 100,
            "children": [
                {"id": "photo000", "type": "rect", "w": 10, "h": 10,
                 "fill": {"paint": "image", "asset": picture.id.as_str()}},
                {"id": "use00000", "type": "use", "of": "button00",
                 "set": {"label": "Pay now"}},
            ]}),
        ],
    );
    let mut draft = Draft::new(&doc);
    draft
        .set_axes(&map(
            &json!({"mode": ["light", "dark"], "size": ["s", "l"]}),
        ))
        .unwrap();
    draft
        .set_vars(&map(&json!({
            "brand": "$green", "green": {"light": "#2F9E80", "dark": "#7FE0C4"},
            "unused": "#FF0000"})))
        .unwrap();
    draft.finish().0
}

/// The smallest picture there is.
const PIXEL: [u8; 67] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

fn other(layers: &[Json]) -> Document {
    let mut doc = design(layers);
    let page = doc.pages()[0].id;
    let mut own = Document::new("Other", id("other000"), page);
    std::mem::swap(&mut own.layers, &mut doc.layers);
    std::mem::swap(&mut own.children, &mut doc.children);
    own
}

/// A layer the way it looks, whatever its ID is.
fn look(doc: &Document, layer: Id) -> String {
    fn plain(node: &mut Node) {
        node.path = path("AAAAAAAA");
        node.of = None;
        for child in &mut node.children {
            plain(child);
        }
    }
    let mut node = Resolver::new(doc).resolve(layer).unwrap();
    plain(&mut node);
    format!("{node:?}")
}

fn paste(into: &Document, clip: &Document) -> (Document, Vec<Id>) {
    // The clipboard only holds text.
    let text = zoba_file::write(&clip.to_file(|_| true));
    let mut again = Document::from_file(zoba_file::read(&text).unwrap().file);
    again.link(Arc::clone(&clip.linked));
    let mut draft = Draft::new(into);
    let new = draft.paste(&again, &path(PAGE), At::End).unwrap();
    let doc = draft.finish().0;
    doc.check().unwrap();
    (doc, new)
}

#[test]
fn a_clip_has_what_its_layers_need() {
    let doc = source();
    let clip = doc.clip(&[path("screen00"), path("use00000")]);
    clip.check().unwrap();
    assert_eq!(clip.id(), doc.id());
    let page = clip.pages()[0].id;
    assert_eq!(clip.children(&page.into()), [id("screen00")]);
    assert_eq!(clip.pages()[1].name.as_ref(), "Components");
    assert_eq!(clip.children(&clip.pages()[1].id.into()), [id("button00")]);
    let vars: Vec<&str> = clip.vars().iter().map(|var| &*var.name).collect();
    assert_eq!(vars, ["brand", "green"]);
    let axes: Vec<&str> = clip.axes().iter().map(|axis| &*axis.name).collect();
    assert_eq!(axes, ["mode"]);
    assert_eq!(clip.assets().count(), 1);
    assert_eq!(doc.clip(&[path("n0where1")]).layer_count(), 0);
}

#[test]
fn in_the_same_design_uses_stay_uses() {
    let doc = source();
    let (now, new) = paste(&doc, &doc.clip(&[path("screen00")]));
    assert_eq!(new.len(), 1);
    assert_ne!(new[0], id("screen00"));
    assert_eq!(look(&now, new[0]), look(&doc, id("screen00")));
    assert_eq!(now.uses_of(id("button00")).len(), 2);
    assert_eq!(now.pages().len(), 1);
    // A component that is still there gets one more use.
    let (now, new) = paste(&doc, &doc.clip(&[path("button00")]));
    assert_eq!(now.layer(new[0]).unwrap().kind, Kind::Use);
    assert_eq!(look(&now, new[0]), look(&doc, id("button00")));
}

#[test]
fn what_was_cut_comes_back_as_it_was() {
    let doc = source();
    let clip = doc.clip(&[path("button00"), path("screen00")]);
    let mut draft = Draft::new(&doc);
    draft.remove(&path("screen00"), Users::Refuse).unwrap();
    draft.remove(&path("button00"), Users::Refuse).unwrap();
    let (now, new) = paste(&draft.finish().0, &clip);
    assert_eq!(new, [id("button00"), id("screen00")]);
    assert!(now.layer(id("button00")).unwrap().is_component());
    assert_eq!(now.uses_of(id("button00")), [id("use00000")]);
    let same = |doc: &Document| zoba_file::write(&doc.to_file(|_| true));
    assert_eq!(same(&now), same(&doc));
}

#[test]
fn in_another_design_it_looks_the_same() {
    let doc = source();
    let target = other(&[json!({"id": "screen00", "type": "rect", "w": 5, "h": 5})]);
    let (now, new) = paste(&target, &doc.clip(&[path("screen00")]));
    assert_ne!(new[0], id("screen00"), "that ID is taken");
    let own = |doc: &Document, id| look(doc, id).replace("Pay now", "").replace("Pay", "");
    assert_eq!(own(&now, new[0]), own(&doc, id("screen00")));
    // Its button isn't here, so it is plain layers now.
    assert!(now.uses_of(id("button00")).is_empty());
    assert_eq!(now.vars().len(), 2);
    assert_eq!(now.axes().len(), 1);
    assert_eq!(now.assets().count(), 1);
    // With its component it stays a use.
    let (now, new) = paste(&target, &doc.clip(&[path("screen00"), path("button00")]));
    assert_eq!(new.len(), 2);
    assert_eq!(now.uses_of(id("button00")), [id("use00000")]);
}

#[test]
fn variables_that_are_here_keep_their_value() {
    let doc = source();
    let mut draft = Draft::new(&other(&[]));
    draft.set_axes(&map(&json!({"mode": ["light"]}))).unwrap();
    draft.set_vars(&map(&json!({"green": "#0000FF"}))).unwrap();
    let (now, _) = paste(&draft.finish().0, &doc.clip(&[path("button00")]));
    let green = now.var("green").unwrap();
    assert_eq!(green.value.to_json(), json!("#0000FF"));
    assert!(now.var("brand").is_some());
    let mode = now
        .axes()
        .iter()
        .find(|axis| &*axis.name == "mode")
        .unwrap();
    assert_eq!(mode.values.len(), 2);
}

#[test]
fn a_part_of_a_use_becomes_plain_layers() {
    let doc = source();
    let clip = doc.clip(&[path("use00000/label000")]);
    let (now, new) = paste(&doc, &clip);
    let layer = now.layer(new[0]).unwrap();
    assert_eq!(layer.kind, Kind::Text);
    assert_eq!(layer.to_json()["text"], json!("Pay now"));
    // Not twice when what it is in comes too.
    let clip = doc.clip(&[path("use00000/label000"), path("use00000")]);
    let page = clip.pages()[0].id;
    assert_eq!(clip.children(&page.into()), [id("use00000")]);
}

#[test]
fn slots_and_swaps_come_along() {
    let doc = design(&[
        json!({"id": "sheet000", "type": "frame", "component": true, "children": [
            {"id": "slot0000", "type": "frame", "slot": true},
            {"id": "head0000", "type": "text", "name": "Head", "text": "Title"}]}),
        json!({"id": "use00000", "type": "use", "of": "sheet000"}),
    ]);
    let mut draft = Draft::new(&doc);
    let dot = json!({"id": "dot00000", "type": "rect", "w": 5, "h": 5});
    draft
        .insert_json(&path("use00000/slot0000"), At::End, &dot)
        .unwrap();
    let star = json!({"type": "ellipse", "w": 9, "h": 9});
    draft
        .replace_json(&path("use00000/head0000"), &star)
        .unwrap();
    let doc = draft.finish().0;
    let (now, new) = paste(&doc, &doc.clip(&[path("use00000")]));
    assert_eq!(look(&now, new[0]), look(&doc, id("use00000")));
    let (now, new) = paste(
        &other(&[]),
        &doc.clip(&[path("use00000"), path("sheet000")]),
    );
    assert_eq!(look(&now, new[1]), look(&doc, id("use00000")));
    let (now, new) = paste(&other(&[]), &doc.clip(&[path("use00000")]));
    assert_eq!(now.layer(new[0]).unwrap().kind, Kind::Frame);
}

#[test]
fn a_set_comes_with_all_its_variants() {
    let doc = design(&[
        json!({"id": "set00000", "type": "frame", "variants": {"size": ["s", "l"]}, "children": [
            {"id": "small000", "type": "rect", "component": true, "variant": {"size": "s"},
             "w": 5, "h": 5},
            {"id": "large000", "type": "rect", "component": true, "variant": {"size": "l"},
             "w": 9, "h": 9}]}),
        json!({"id": "use00000", "type": "use", "of": "set00000", "variant": {"size": "l"}}),
        json!({"id": "deep0000", "type": "frame", "children": [
            {"id": "inner000", "type": "rect", "component": true, "w": 3, "h": 3}]}),
        json!({"id": "use00001", "type": "use", "of": "inner000"}),
    ]);
    let clip = doc.clip(&[path("use00000"), path("use00001")]);
    assert_eq!(
        clip.layer_count(),
        6,
        "the set with both, and the other one alone"
    );
    let (now, new) = paste(&other(&[]), &clip);
    assert_eq!(look(&now, new[0]), look(&doc, id("use00000")));
    // One inside what is copied stays the only one.
    let (now, new) = paste(&doc, &doc.clip(&[path("deep0000")]));
    let inner = now.children(&new[0].into())[0];
    assert_eq!(now.layer(inner).unwrap().kind, Kind::Use);
}

#[test]
fn libraries_come_with_what_uses_them() {
    let mut kit = Draft::new(&other(&[
        json!({"id": "chip0000", "type": "rect", "component": true,
        "w": 7, "h": 7, "fill": "$tint"}),
    ]));
    kit.set_vars(&map(&json!({"tint": "#ABCDEF"}))).unwrap();
    let kit = Arc::new(kit.finish().0);
    let mut draft = Draft::new(&design(&[]));
    draft.add_library("kit", "../kit.zob").unwrap();
    draft.add_library("spare", "../spare.zob").unwrap();
    let mut linked = draft.doc().linked().clone();
    linked.insert("kit".into(), Arc::clone(&kit));
    draft.link(linked.into());
    let layers = [
        json!({"id": "use00000", "type": "use", "of": "kit:chip0000"}),
        json!({"id": "dot00000", "type": "rect", "w": 5, "h": 5, "fill": "$kit:tint"}),
    ];
    for layer in &layers {
        draft.insert_json(&path(PAGE), At::End, layer).unwrap();
    }
    let doc = draft.finish().0;
    let clip = doc.clip(&[path("use00000"), path("dot00000")]);
    assert_eq!(clip.libraries().len(), 1);
    let (now, new) = paste(&other(&[]), &clip);
    assert_eq!(look(&now, new[0]), look(&doc, id("use00000")));
    assert_eq!(look(&now, new[1]), look(&doc, id("dot00000")));
    // The name can mean something else over there.
    let mut draft = Draft::new(&other(&[]));
    draft.add_library("kit", "elsewhere.zob").unwrap();
    let (now, new) = paste(&draft.finish().0, &clip);
    assert_eq!(&*now.libraries()[1].name, "kit-2");
    assert_eq!(look(&now, new[0]), look(&doc, id("use00000")));
    assert_eq!(
        now.layer(new[1]).unwrap().to_json()["fill"],
        json!("$kit-2:tint")
    );
    // Or the same file has another name.
    let mut draft = Draft::new(&other(&[]));
    draft.add_library("ui", "../kit.zob").unwrap();
    let (now, new) = paste(&draft.finish().0, &clip);
    assert_eq!(now.libraries().len(), 1);
    assert_eq!(
        now.layer(new[0]).unwrap().to_json()["of"],
        json!("ui:chip0000")
    );
}

#[test]
fn it_only_goes_where_layers_can_be() {
    let doc = source();
    let clip = doc.clip(&[path("photo000")]);
    let mut draft = Draft::new(&doc);
    assert!(draft.paste(&clip, &path("label000"), At::End).is_err());
    let new = draft.paste(&clip, &path("screen00"), At::Start).unwrap();
    assert_eq!(draft.doc().children(&path("screen00"))[0], new[0]);
    let mut empty = Document::new("Empty", id("other000"), id("page0000"));
    empty.pages = Arc::default();
    assert_eq!(
        draft.paste(&empty, &path("screen00"), At::Start).unwrap(),
        []
    );
}
