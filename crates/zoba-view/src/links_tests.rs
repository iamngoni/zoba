//
//  Zoba
//  links_tests.rs
//
//  Created by Ngonidzashe Mangudya on 02/01/2027.
//  Copyright (c) 2027 Codecraft Solutions.
//

//! Checks that links are found, and what is said about those that lead
//! nowhere.

use serde_json::{Value as Json, json};
use zoba_doc::testing::{design, id, path};
use zoba_file::Id;

use crate::testing::{changed, page, studio, view, wrong};

fn screen(own: &str, name: &str, x: i32, go: &Json) -> Json {
    json!({"id": own, "type": "frame", "name": name, "x": x, "w": 200, "h": 300, "children": [
        {"id": format!("b{}", &own[1..]), "type": "rect", "name": "Button", "x": 10, "y": 20, "w": 80, "h": 30, "fill": "#17231F", "go": go},
    ]})
}

/// The screens lie the other way round than they were made.
fn flow() -> Vec<Json> {
    vec![
        screen("sdone001", "Done", 600, &json!("back")),
        screen("spay0001", "Pay", 300, &json!("sdone001")),
        screen(
            "shome001",
            "Home",
            0,
            &json!({"to": "next", "move": "push"}),
        ),
    ]
}

#[test]
fn screens_come_in_the_order_one_reads_them() {
    let mut all = flow();
    let mut part = screen("spart001", "Part", 900, &Json::Null);
    part["component"] = json!(true);
    all.push(part);
    all.push(json!({"id": "label001", "type": "text", "text": "Draft"}));
    let view = view(&all);
    let ids: Vec<Id> = ["shome001", "spay0001", "sdone001"].map(id).into();
    assert_eq!(view.screens(page()), ids);
    assert!(view.can_show(id("label001")) && !view.can_show(id("bpay0001")));
}

#[test]
fn what_can_be_clicked_is_found() {
    let view = view(&flow());
    let links = view.top(id("spay0001")).unwrap().links();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].path, path("bpay0001"));
    assert_eq!(links[0].go.screen(), Some(id("sdone001")));
    assert_eq!((links[0].area.x, links[0].area.y), (310.0, 20.0));
}

#[test]
fn a_flow_that_is_whole_is_right() {
    assert_eq!(wrong(&flow()), [] as [String; 0]);
    // And so are screens that nobody links.
    let plain = [
        screen("shome001", "Home", 0, &Json::Null),
        screen("spay0001", "Pay", 300, &Json::Null),
    ];
    assert_eq!(wrong(&plain), [] as [String; 0]);
}

#[test]
fn links_that_lead_nowhere_are_found() {
    let doc = changed(&design(&flow()), |draft| {
        draft.remove(&path("sdone001"), zoba_doc::Users::Refuse)
    });
    let view = crate::Views::new(&studio()).of(&doc);
    let tops = [id("shome001"), id("spay0001")];
    let found = view.check(&tops, &zoba_draw::Look::default());
    let found: Vec<String> = found.iter().map(ToString::to_string).collect();
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(
        found[0].contains("\"Button\" (`bpay0001`)") && found[0].contains("`sdone001`"),
        "{found:?}"
    );
    assert!(
        found[1].contains("\"Pay\"") && found[1].contains("no way out"),
        "{found:?}"
    );
}

#[test]
fn a_screen_nobody_gets_to_is_found() {
    let mut all = flow();
    all.push(screen("slost001", "Lost", 900, &json!("back")));
    let found = wrong(&all);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("\"Lost\"") && found[0].contains("nothing leads"),
        "{found:?}"
    );
}

#[test]
fn only_what_is_in_a_use_can_show_a_variant() {
    let turn = json!({"show": {"state": "on"}});
    let all = [
        json!({"id": "switch01", "type": "frame", "name": "Switch", "variants": {"state": ["off", "on"]}, "children": [
            {"id": "switch02", "type": "frame", "component": true, "variant": {"state": "off"}, "w": 40, "h": 20, "fill": "#DDDDDD", "children": [
                {"id": "knob0001", "type": "rect", "w": 20, "h": 20, "fill": "#17231F", "go": turn},
            ]},
            {"id": "switch03", "type": "frame", "component": true, "variant": {"state": "on"}, "w": 40, "h": 20, "fill": "#2F9E80"},
        ]}),
        json!({"id": "shome001", "type": "frame", "name": "Home", "x": 300, "w": 200, "h": 300, "children": [
            {"id": "use00001", "type": "use", "of": "switch01"},
        ]}),
    ];
    let view = view(&all);
    let laid = view.top(id("shome001")).unwrap();
    assert_eq!(
        laid.use_around(&path("use00001/knob0001")),
        Some(path("use00001"))
    );
    assert_eq!(laid.use_around(&path("use00001")), Some(path("use00001")));
    assert_eq!(laid.use_around(&path("shome001")), None);
    let check = |tops: &[Id]| view.check(tops, &zoba_draw::Look::default());
    assert!(check(&[id("shome001")]).is_empty());
    let found = wrong(&[screen("shome001", "Home", 0, &turn)]);
    assert!(
        found[0].contains("isn't in a use of a component"),
        "{found:?}"
    );
}
