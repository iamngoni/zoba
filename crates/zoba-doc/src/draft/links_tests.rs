//
//  Zoba
//  links_tests.rs
//
//  Created by Ngonidzashe Mangudya on 02/01/2027.
//  Copyright (c) 2027 Codecraft Solutions.
//

//! Checks where clicks lead, and that copies lead to copies.

use std::sync::Arc;

use proptest::prelude::*;
use serde_json::{Value as Json, json};
use zoba_file::{Id, JsonMap, Key};

use crate::{
    At, Document, Draft, Resolver, Users,
    testing::{PAGE, design, id, map, path},
};

fn screen(own: &str, name: &str, button: &str) -> Json {
    json!({"id": own, "type": "frame", "name": name, "w": 390, "h": 844, "children": [
        {"id": button, "type": "rect", "name": "Button", "w": 90, "h": 40},
    ]})
}

fn app() -> Document {
    design(&[
        screen("h0me0001", "Home", "butt0n01"),
        screen("pay00001", "Pay", "butt0n02"),
        screen("d0ne0001", "Done", "butt0n03"),
    ])
}

fn go(doc: &Document, of: Id) -> Option<Json> {
    Some(doc.layer(of)?.get(Key::Go)?.to_json())
}

fn linked(doc: &Document, from: &str, to: &Json) -> Document {
    let mut draft = Draft::new(doc);
    draft.update(&path(from), &map(&json!({"go": to}))).unwrap();
    draft.finish().0
}

#[test]
fn a_screen_is_linked_by_its_name_or_id() {
    for (to, says) in [
        (json!("Pay"), json!("pay00001")),
        (json!(" pay "), json!("pay00001")),
        (json!("pay00001"), json!("pay00001")),
        (json!("back"), json!("back")),
        (
            json!({"to": "next", "move": "push"}),
            json!({"to": "next", "move": "push"}),
        ),
        (
            json!({"to": "Done", "as": "over", "move": "up"}),
            json!({"to": "d0ne0001", "as": "over", "move": "up"}),
        ),
        (
            json!({"show": {"state": "on"}}),
            json!({"show": {"state": "on"}}),
        ),
    ] {
        let doc = linked(&app(), "butt0n01", &to);
        assert_eq!(go(&doc, id("butt0n01")), Some(says));
    }
    let doc = linked(
        &linked(&app(), "butt0n01", &json!("Pay")),
        "butt0n01",
        &Json::Null,
    );
    assert_eq!(go(&doc, id("butt0n01")), None);
}

#[test]
fn says_what_a_click_cannot_lead_to() {
    let mut all = Draft::new(&app());
    all.insert_json(
        &path(PAGE),
        At::End,
        &json!({"type": "frame", "name": "Pay"}),
    )
    .unwrap();
    for (to, says) in [
        (json!("butt0n02"), "isn't a screen"),
        (json!("Dome"), "Did you mean `Done`"),
        (
            json!("Zebra crossing"),
            "there is no screen `Zebra crossing`.",
        ),
        (json!("Pay"), "2 screens are called"),
        (json!("https://zoba.dev"), "set `link` on a text"),
        (json!({"to": "Done", "move": "spin"}), "move"),
        (json!(7), "expected"),
    ] {
        let error = all.update(&path("butt0n01"), &map(&json!({"go": to})));
        let error = error.unwrap_err().to_string();
        assert!(error.contains(says), "{error}");
    }
}

#[test]
fn screens_made_together_can_link_to_each_other() {
    let mut draft = Draft::new(&app());
    let new = json!({"type": "frame", "name": "More", "children": [
        {"type": "text", "text": "Pay", "go": "Pay"},
    ]});
    let new = draft.insert_json(&path(PAGE), At::End, &new).unwrap();
    let inside = draft.doc().children(&new.into())[0];
    assert_eq!(go(draft.doc(), inside), Some(json!("pay00001")));
}

/// A tab bar that leads somewhere, used twice.
fn tabs() -> Document {
    design(&[
        screen("h0me0001", "Home", "butt0n01"),
        screen("pay00001", "Pay", "butt0n02"),
        json!({"id": "tabs0001", "type": "frame", "name": "Tabs", "component": true, "stay": true, "children": [
            {"id": "tab00001", "type": "rect", "name": "First", "go": "h0me0001"},
            {"id": "tab00002", "type": "rect", "name": "Second"},
        ]}),
        json!({"id": "use00001", "type": "use", "of": "tabs0001"}),
    ])
}

fn shown(doc: &Document, of: &str) -> Vec<Option<String>> {
    let whole = Resolver::new(doc).resolve(id("use00001")).unwrap();
    let own = whole.find(&path(of)).unwrap();
    vec![
        own.go
            .as_ref()
            .and_then(|go| go.screen())
            .map(|id| id.to_string()),
    ]
}

#[test]
fn a_link_in_a_component_works_in_every_use() {
    let doc = tabs();
    assert!(Resolver::new(&doc).resolve(id("use00001")).unwrap().stays);
    assert_eq!(shown(&doc, "use00001/tab00001"), [Some("h0me0001".into())]);
    let doc = linked(&doc, "use00001/tab00001", &json!("Pay"));
    let doc = linked(&doc, "use00001/tab00002", &json!("Home"));
    assert_eq!(shown(&doc, "use00001/tab00001"), [Some("pay00001".into())]);
    assert_eq!(shown(&doc, "use00001/tab00002"), [Some("h0me0001".into())]);
    // Older versions find it where they don't trip over it.
    let line = doc.layer(id("use00001")).unwrap().to_json();
    assert_eq!(line.get("override"), None);
    assert_eq!(
        line["parts"],
        json!({"tab00001": {"go": "pay00001"}, "tab00002": {"go": "h0me0001"}})
    );
    // And it stays when the use is turned into plain layers.
    let mut draft = Draft::new(&doc);
    draft.detach(&path("use00001")).unwrap();
    let inside = draft.doc().children(&path("use00001")).to_vec();
    assert_eq!(go(draft.doc(), inside[0]), Some(json!("pay00001")));
}

#[test]
fn a_component_can_name_where_it_leads() {
    let mut draft = Draft::new(&tabs());
    draft
        .update(
            &path("tabs0001"),
            &map(&json!({"props": {"to": "Second.go"}})),
        )
        .unwrap();
    draft
        .update(&path("use00001"), &map(&json!({"set": {"to": "Pay"}})))
        .unwrap();
    assert_eq!(
        shown(draft.doc(), "use00001/tab00002"),
        [Some("pay00001".into())]
    );
    let odd = draft.update(&path("use00001"), &map(&json!({"set": {"to": "Nowhere"}})));
    assert!(odd.unwrap_err().to_string().contains("no screen"));
}

#[test]
fn a_librarys_screens_are_not_led_to() {
    let mut kit = tabs();
    kit = linked(&kit, "tab00002", &json!("back"));
    let doc = linked(&app(), "butt0n01", &json!("Pay"));
    let mut draft = Draft::new(&doc);
    draft.add_library("kit", "kit.zob").unwrap();
    draft.link(Arc::new(
        [("kit".into(), Arc::new(kit))].into_iter().collect(),
    ));
    draft
        .insert_json(
            &path(PAGE),
            At::End,
            &json!({"id": "use00001", "type": "use", "of": "kit:tabs0001"}),
        )
        .unwrap();
    let whole = Resolver::new(draft.doc()).resolve(id("use00001")).unwrap();
    assert_eq!(whole.children[0].go, None);
    assert!(whole.children[1].go.is_some());
    // Its own screens can be.
    draft
        .update(&path("use00001/tab00001"), &map(&json!({"go": "Pay"})))
        .unwrap();
    assert_eq!(
        shown(draft.doc(), "use00001/tab00001"),
        [Some("pay00001".into())]
    );
    draft
        .copy(
            &path("use00001/tab00002"),
            &path(PAGE),
            At::End,
            &JsonMap::new(),
        )
        .unwrap();
    draft
        .update(&path("use00001/tab00001"), &map(&json!({"go": null})))
        .unwrap();
    let plain = draft
        .copy(
            &path("use00001/tab00001"),
            &path(PAGE),
            At::End,
            &JsonMap::new(),
        )
        .unwrap();
    assert_eq!(go(draft.doc(), plain), None);
    draft.detach(&path("use00001")).unwrap();
    let inside = draft.doc().children(&path("use00001")).to_vec();
    assert_eq!(go(draft.doc(), inside[0]), None);
    assert_eq!(go(draft.doc(), inside[1]), Some(json!("back")));
}

#[test]
fn copies_lead_to_copies() {
    let doc = linked(&app(), "butt0n01", &json!("Pay"));
    let doc = linked(&doc, "butt0n02", &json!("Pay"));
    let mut draft = Draft::new(&doc);
    // Alone, a screen keeps where it leads, and leads to itself where it did.
    let home = draft
        .copy(&path("h0me0001"), &path(PAGE), At::End, &JsonMap::new())
        .unwrap();
    let pay = draft
        .copy(&path("pay00001"), &path(PAGE), At::End, &JsonMap::new())
        .unwrap();
    let button = |draft: &Draft, of: Id| draft.doc().children(&of.into())[0];
    assert_eq!(
        go(draft.doc(), button(&draft, home)),
        Some(json!("pay00001"))
    );
    assert_eq!(
        go(draft.doc(), button(&draft, pay)),
        Some(json!(pay.as_str()))
    );
    draft.link_copies(&[(id("h0me0001"), home), (id("pay00001"), pay)]);
    assert_eq!(
        go(draft.doc(), button(&draft, home)),
        Some(json!(pay.as_str()))
    );
    // And so do those of a whole page.
    let page = draft.copy_page(id(PAGE), None).unwrap();
    let screens = draft.doc().children(&page.into()).to_vec();
    assert_eq!(
        go(draft.doc(), button(&draft, screens[0])),
        Some(json!(screens[1].as_str()))
    );
}

#[test]
fn what_is_pasted_elsewhere_leads_nowhere_strange() {
    let doc = linked(&tabs(), "butt0n01", &json!("Pay"));
    let doc = linked(&doc, "use00001/tab00002", &json!("Pay"));
    let clip = doc.clip(&[path("h0me0001"), path("use00001")]);
    let mut other = Draft::new(&Document::new("Other", id("other001"), id("page0009")));
    let new = other.paste(&clip, &path("page0009"), At::End).unwrap();
    let button = other.doc().children(&new[0].into())[0];
    assert_eq!(go(other.doc(), button), None);
    assert!(
        other.warnings()[0].contains("2 layers led to screens"),
        "{:?}",
        other.warnings()
    );
    // Together, they still lead to each other.
    let clip = doc.clip(&[path("h0me0001"), path("pay00001")]);
    let mut other = Draft::new(&Document::new("Other", id("other001"), id("page0009")));
    let new = other.paste(&clip, &path("page0009"), At::End).unwrap();
    let button = other.doc().children(&new[0].into())[0];
    assert_eq!(go(other.doc(), button), Some(json!(new[1].as_str())));
    assert!(other.warnings().is_empty());
}

#[test]
fn a_screen_that_is_gone_can_come_back() {
    let doc = linked(&app(), "butt0n01", &json!("Pay"));
    let clip = doc.clip(&[path("h0me0001")]);
    let mut draft = Draft::new(&doc);
    draft.remove(&path("pay00001"), Users::Refuse).unwrap();
    assert_eq!(go(draft.doc(), id("butt0n01")), Some(json!("pay00001")));
    let new = draft.paste(&clip, &path(PAGE), At::End).unwrap();
    let button = draft.doc().children(&new[0].into())[0];
    assert_eq!(go(draft.doc(), button), Some(json!("pay00001")));
}

proptest! {
    #![proptest_config(ProptestConfig { rng_seed: proptest::test_runner::RngSeed::Fixed(52), ..ProptestConfig::with_cases(64) })]

    /// However screens are linked, those of a copied page lead to each other
    /// the way the first ones do.
    #[test]
    fn a_copied_page_is_linked_like_the_first(links in prop::collection::vec((0usize..3, prop::option::of(0usize..3)), 0..6)) {
        let screens = ["h0me0001", "pay00001", "d0ne0001"];
        let buttons = ["butt0n01", "butt0n02", "butt0n03"];
        let mut doc = app();
        for (from, to) in links {
            doc = linked(&doc, buttons[from], &json!(to.map(|to| screens[to])));
        }
        let mut draft = Draft::new(&doc);
        let page = draft.copy_page(id(PAGE), None).unwrap();
        let doc = draft.finish().0;
        let ways = |page: Id| -> Vec<Option<usize>> {
            let all = doc.children(&page.into());
            all.iter().map(|own| {
                let to = go(&doc, doc.children(&(*own).into())[0])?;
                Some(all.iter().position(|other| to == json!(other.as_str())).unwrap())
            }).collect()
        };
        prop_assert_eq!(ways(page), ways(id(PAGE)));
    }
}
