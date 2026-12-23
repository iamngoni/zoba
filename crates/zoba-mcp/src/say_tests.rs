//
//  Zoba
//  say_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for putting layers into JSON and words.

use proptest::prelude::*;
use zoba_doc::{
    Draft,
    testing::{PAGE, blank, design, edits, map, path, play},
};
use zoba_view::Views;

use super::*;
use crate::testing::{Office, button, screen};

fn read(show: Show, layers: &[Json], wanted: &str) -> Json {
    let doc = design(layers);
    show.read(&doc, &path(wanted)).map(Json::Object).unwrap()
}

fn deep(depth: usize) -> Show {
    Show {
        depth: Some(depth),
        ..Show::default()
    }
}

#[test]
fn a_layer_is_read_the_way_it_is_written() {
    let mut whole = screen();
    assert_eq!(read(Show::default(), &[screen()], "screen01"), {
        // Defaults aren't written down.
        whole.as_object_mut().unwrap().shift_remove("x");
        whole.as_object_mut().unwrap().shift_remove("y");
        whole.clone()
    });
    let page = read(Show::default(), &[screen()], PAGE);
    assert_eq!(
        page,
        json!({"id": PAGE, "type": "page", "name": "Page 1", "children": [whole]})
    );
}

#[test]
fn what_is_too_deep_is_only_listed() {
    let shallow = read(deep(0), &[screen()], "screen01");
    assert_eq!(shallow["children"], json!(["heading1", "card0001"]));
    let page = read(deep(0), &[screen()], PAGE);
    assert_eq!(page["children"], json!(["screen01"]));
    let one = read(deep(1), &[screen()], "screen01");
    assert_eq!(
        one["children"][1]["children"],
        json!(["rent0001", "fibre001"])
    );
    assert_eq!(one["children"][0]["text"], "Bills");
    assert!(
        read(deep(0), &[screen()], "rent0001")
            .get("children")
            .is_none()
    );
}

#[test]
fn a_use_can_show_what_it_is_made_of() {
    let layers = button();
    let plain = read(Show::default(), &layers, "use00001");
    assert_eq!(plain["set"], json!({"label": "Pay rent"}));
    assert!(plain.get("children").is_none());
    let inside = Show {
        inside: true,
        ..Show::default()
    };
    let shown = read(inside, &layers, "use00001");
    assert_eq!(shown["of"], "button01");
    let label = &shown["children"][0];
    assert_eq!(label["id"], "use00001/label001");
    assert_eq!(label["text"], "Pay rent");
    // A part is read that way by itself.
    assert_eq!(read(Show::default(), &layers, "use00001/label001"), *label);
    let listed = Show {
        inside: true,
        ..deep(0)
    };
    assert_eq!(
        read(listed, &layers, "use00001")["children"],
        json!(["use00001/label001"])
    );
    // On a page, uses show their parts too.
    let page = read(inside, &layers, PAGE);
    assert_eq!(page["children"][1]["children"][0], *label);
}

#[test]
fn what_fills_a_use_says_where_it_is() {
    let layers = [
        json!({"id": "card0001", "type": "frame", "name": "Card", "component": true, "w": 100, "h": 100,
               "children": [{"id": "slot0001", "type": "frame", "name": "Body", "slot": true, "w": 50, "h": 50}]}),
        json!({"id": "use00001", "type": "use", "of": "card0001"}),
    ];
    let mut draft = Draft::new(&design(&layers));
    let text = json!({"type": "text", "id": "words001", "text": "Hi"});
    let into = path("use00001/slot0001");
    draft.insert_json(&into, zoba_doc::At::End, &text).unwrap();
    let doc = draft.finish().0;
    let read = Show::default().read(&doc, &path("use00001")).unwrap();
    assert_eq!(
        read["children"],
        json!([{"id": "words001", "type": "text", "text": "Hi", "in": "use00001/slot0001"}])
    );
}

#[test]
fn variables_can_be_what_they_stand_for() {
    let mut draft = Draft::new(&blank());
    draft
        .set_vars(&map(&json!({
            "paper": {"light": "#FFFFFF", "dark": "#111111"}, "gap": 12, "due": "Friday",
        })))
        .unwrap();
    let card = json!({
        "id": "card0001", "type": "frame", "name": "$paper", "theme": {"mode": "dark"},
        "fill": "$paper", "layout": "row", "gap": "$gap", "children": [
            {"id": "words001", "type": "text", "text": {"var": "due"},
             "fill": {"paint": "linear", "stops": [["$paper", 0], ["#000000", 1]]}},
            {"id": "light001", "type": "rect", "theme": {"mode": "light"}, "fill": "$paper"},
        ],
    });
    draft
        .insert_json(&path(PAGE), zoba_doc::At::End, &card)
        .unwrap();
    let doc = draft.finish().0;
    let values = Show {
        values: true,
        ..Show::default()
    };
    let read =
        |show: &Show, wanted: &str| show.read(&doc, &path(wanted)).map(Json::Object).unwrap();
    let names = read(&Show::default(), "card0001");
    assert_eq!(names["fill"], "$paper");
    assert_eq!(names["gap"], "$gap");
    let shown = read(&values, "card0001");
    assert_eq!(shown["fill"], "#111111");
    assert_eq!(shown["gap"], 12);
    // A name isn't a value.
    assert_eq!(shown["name"], "$paper");
    assert_eq!(shown["children"][0]["text"], "Friday");
    assert_eq!(shown["children"][0]["fill"]["stops"][0][0], "#111111");
    assert_eq!(shown["children"][1]["fill"], "#FFFFFF");
    // The theme around a layer counts when it is read alone.
    assert_eq!(read(&values, "words001")["fill"]["stops"][0][0], "#111111");
}

#[test]
fn what_is_not_there_is_said() {
    let doc = design(&[screen()]);
    for wanted in ["gone0001", "screen01/heading1"] {
        assert_eq!(
            Show::default().read(&doc, &path(wanted)).unwrap_err(),
            format!("`{wanted}` isn't there")
        );
    }
}

#[test]
fn a_page_says_what_is_behind_it() {
    let mut draft = Draft::new(&blank());
    draft.set_vars(&map(&json!({"wall": "#EEEEEE"}))).unwrap();
    let page = PAGE.parse().unwrap();
    let mut behind = |value: Json| {
        draft
            .update_page(page, &map(&json!({"background": value})))
            .unwrap();
        Show::default().read(draft.doc(), &path(PAGE)).unwrap()["background"].clone()
    };
    assert_eq!(behind(json!("#102030")), "#102030");
    assert_eq!(behind(json!("$wall")), "$wall");
}

#[test]
fn boxes_say_where_layers_are_in_two_ways() {
    let office = Office::new();
    let mut moved = screen();
    moved["x"] = json!(1000);
    let views = Views::new(office.desk.studio());
    let view = views.of(&design(&[moved, button()[0].clone()]));
    let boxes = Boxes::in_view(&view, &[path("rent0001")]);
    let card = boxes.get(&path("card0001")).unwrap();
    assert_eq!((card.own.x, card.own.w), (20.0, 260.0));
    assert_eq!(card.page.x, 1020.0);
    let json = box_json(&card);
    assert_eq!(json["x"], 20.0);
    assert_eq!(json["pageX"], 1020.0);
    // Only what it is asked about is looked at.
    assert_eq!(boxes.get(&path("button01")), None);
    let page = Boxes::in_view(&view, &[path(PAGE)]);
    assert!(page.get(&path("button01")).is_some());
    assert_eq!(page.iter().count(), 7);
    assert_eq!(
        box_text(&Rect::new(-0.01, 2.25, 10.0, 3.333)),
        "at 0,2.3 size 10×3.3"
    );
}

#[test]
fn lines_have_what_helps_to_know() {
    let office = Office::new();
    let doc = design(&[screen(), button()[0].clone(), button()[1].clone()]);
    let views = Views::new(office.desk.studio());
    let boxes = Boxes::in_view(&views.of(&doc), &[path(PAGE)]);
    let mut lines = Lines::new(&doc, Some(&boxes), 4);
    lines.add(deep(1).read(&doc, &path("screen01")).unwrap(), 0);
    lines.add(deep(0).read(&doc, &path("use00001")).unwrap(), 0);
    lines.add(deep(0).read(&doc, &path("rent0001")).unwrap(), 0);
    let lines = lines.finish();
    assert_eq!(lines.len(), 5);
    assert!(lines[0].starts_with("{\"id\":\"screen01\",\"type\":\"frame\",\"name\":\"Home\""));
    assert!(
        lines[0].ends_with("}  // at 0,0 size 300×400"),
        "{}",
        lines[0]
    );
    assert!(lines[2].starts_with("  {\"id\":\"card0001\""));
    assert!(
        lines[2].ends_with(", 2 layers in it, not shown"),
        "{}",
        lines[2]
    );
    assert!(lines[3].ends_with(", shows \"Button\""), "{}", lines[3]);
    assert_eq!(lines[4], "… 1 more layers were left out");
    // Without boxes there may be nothing to add.
    let mut bare = Lines::new(&doc, None, 9);
    bare.add(Show::default().read(&doc, &path("rent0001")).unwrap(), 0);
    let mut one = deep(0).read(&doc, &path("card0001")).unwrap();
    one["children"].as_array_mut().unwrap().pop();
    bare.add(one, 0);
    let bare = bare.finish();
    assert_eq!(
        bare[0],
        "{\"id\":\"rent0001\",\"type\":\"text\",\"name\":\"Rent\",\"text\":\"Rent\"}"
    );
    assert!(bare[1].ends_with("}  // 1 layer in it, not shown"));
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 96,
        rng_seed: proptest::test_runner::RngSeed::Fixed(20_261_224),
        ..ProptestConfig::default()
    })]

    /// Whatever is read can be put in again, and is the same then.
    #[test]
    fn what_is_read_can_be_written(all in edits(16), seed in any::<u64>()) {
        let mut doc = design(&[screen(), button()[0].clone(), button()[1].clone()]);
        for (at, edit) in (0..).zip(&all) {
            if let Some((next, _)) = play(&doc, edit, seed.wrapping_add(at)) {
                doc = next;
            }
        }
        let tops = doc.pages().iter().flat_map(|page| doc.children(&page.id.into()).to_vec());
        for top in tops.collect::<Vec<_>>() {
            let map = Show::default().read(&doc, &top.into()).unwrap();
            // What fills a use has to be put in by itself.
            if serde_json::to_string(&map).unwrap().contains("\"in\":") {
                continue;
            }
            let mut draft = Draft::new(&doc);
            if draft.remove(&top.into(), zoba_doc::Users::Refuse).is_err() {
                continue;
            }
            let again = draft.insert_json(&path(PAGE), zoba_doc::At::End, &Json::Object(map.clone()));
            // A use of something that has changed since can't be made as it
            // was, and says so.
            let Ok(again) = again else { continue };
            if !draft.warnings().is_empty() {
                continue;
            }
            prop_assert_eq!(Json::Object(Show::default().read(draft.doc(), &again.into()).unwrap()), Json::Object(map));
        }
    }
}
