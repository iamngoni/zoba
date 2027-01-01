//
//  Zoba
//  flow_tests.rs
//
//  Created by Ngonidzashe Mangudya on 02/01/2027.
//  Copyright (c) 2027 Codecraft Solutions.
//

use proptest::{prelude::*, sample::select, test_runner::RngSeed};
use rquickjs::{Context, Runtime};
use serde_json::{Value as Json, json};
use zoba_doc::{
    Document,
    testing::{PAGE, design, design_with, path},
};
use zoba_hand::Play;

use super::*;
use crate::testing::{look_at, paths, red};

fn screen(id: &str, name: &str, x: i32, children: &Json) -> Json {
    json!({"id": id, "type": "frame", "name": name, "x": x, "w": 400, "h": 300, "fill": "#FFFFFF", "children": children})
}

fn button(id: &str, y: i32, go: &Json) -> Json {
    json!({"id": id, "type": "rect", "name": id, "x": 20, "y": y, "w": 100, "h": 40, "fill": "#17231F", "go": go})
}

fn page(doc: &Document, layers: &[&str]) -> Flow {
    let view = look_at(doc);
    flow(&view, &paths(layers), "Bills", &Look::default()).unwrap()
}

/// The start of the element that is some layer, which is called like its ID.
fn tag<'t>(text: &'t str, class: &str) -> &'t str {
    let start = text
        .find(&format!("class=\"{class}\""))
        .unwrap_or_else(|| panic!("no {class} in {text}"));
    text[start..].split('>').next().unwrap()
}

/// A switch in two variants, each of which leads to the other.
fn switch() -> Json {
    let variant = |id: &str, state: &str, to: &str| {
        json!({"id": id, "type": "frame", "name": state, "component": true, "variant": {"state": state},
            "w": 50, "h": 30, "fill": if state == "on" { "#2F9E80" } else { "#CCCCCC" }, "go": {"show": {"state": to}}})
    };
    json!({"id": "set00001", "type": "frame", "name": "Switch", "locked": true, "x": 3000, "w": 200, "h": 100,
        "variants": {"state": ["off", "on"]},
        "children": [variant("off00001", "off", "on"), variant("on000001", "on", "off")]})
}

#[test]
fn all_screens_that_links_lead_to_are_in_it() {
    let doc = design(&[
        screen(
            "list0001",
            "Bills",
            0,
            &json!([
                button("tobill01", 20, &json!({"to": "bill0001", "move": "push"})),
                button(
                    "tosheet1",
                    80,
                    &json!({"to": "sheet001", "as": "over", "move": "up"})
                ),
                button("tonone01", 140, &json!("gone0001")),
            ]),
        ),
        screen(
            "bill0001",
            "Bill",
            500,
            &json!([button("goback01", 20, &json!("back"))]),
        ),
        json!({"id": "sheet001", "type": "frame", "name": "Sheet", "x": 1000, "w": 400, "h": 200, "locked": true,
            "children": [button("gonext01", 20, &json!("next"))]}),
        screen(
            "gone0001",
            "Gone",
            1500,
            &json!([button("nothing1", 20, &Json::Null)]),
        ),
    ]);
    let mut draft = zoba_doc::Draft::new(&doc);
    draft
        .remove(&path("gone0001"), zoba_doc::Users::Refuse)
        .unwrap();
    let own = page(&draft.finish().0, &["list0001"]);
    assert_eq!(own.count, 3);
    let text = &own.text;
    assert!(text.contains("data-start=\"list0001\""));
    assert!(text.contains("<title>Bills</title>"));
    assert!(
        tag(text, "tobill01")
            .ends_with("data-go=\"bill0001\" data-move=\"push\" role=\"link\" tabindex=\"0\""),
        "{}",
        tag(text, "tobill01")
    );
    assert!(tag(text, "tosheet1").contains("data-go=\"sheet001\" data-over data-move=\"up\""));
    assert!(!tag(text, "tonone01").contains("data-go"));
    assert!(tag(text, "goback01").contains("data-go=\"back\""));
    assert!(tag(text, "gonext01").contains("data-go=\"next\""));
    // Only the sheet isn't one of those that come one after another.
    assert_eq!(text.matches(" data-apart").count(), 1);
    assert!(
        !text.contains(LAYER) && !text.contains("Codecraft"),
        "{text}"
    );
    assert!(own.notes.is_empty(), "{:?}", own.notes);
}

#[test]
fn it_begins_where_somebody_chose() {
    let doc = design(&[
        screen(
            "list0001",
            "Bills",
            0,
            &json!([button("nothing1", 20, &Json::Null)]),
        ),
        screen(
            "bill0001",
            "Bill",
            500,
            &json!([button("nothing2", 20, &Json::Null)]),
        ),
        json!({"id": "dot00001", "type": "ellipse", "x": 1000, "w": 10, "h": 10}),
    ]);
    let start = |layers: &[&str]| {
        let text = page(&doc, layers).text;
        text.split("data-start=\"").nth(1).unwrap()[..8].to_owned()
    };
    assert_eq!(start(&["nothing2"]), "bill0001");
    assert_eq!(start(&["bill0001", "list0001"]), "list0001");
    let only_dots =
        design(&[json!({"id": "dot00001", "type": "note", "text": "Hi", "hidden": true})]);
    let none = flow(
        &look_at(&only_dots),
        &paths(&["dot00001"]),
        "",
        &Look::default(),
    );
    assert_eq!(none, Err(CantMake::NoScreens));
}

#[test]
fn a_switch_has_all_it_can_show() {
    let doc = design(&[
        switch(),
        screen(
            "list0001",
            "Bills",
            0,
            &json!([
                {"id": "use00001", "type": "use", "of": "off00001", "x": 10, "y": 10},
                {"id": "use00002", "type": "use", "of": "on000001", "x": 10, "y": 60},
            ]),
        ),
    ]);
    let own = page(&doc, &["list0001"]);
    assert_eq!(own.count, 1);
    let uses: Vec<&str> = own
        .text
        .lines()
        .filter(|line| line.contains("data-use="))
        .collect();
    assert_eq!(uses.len(), 4, "{uses:#?}");
    // Each leads to the other, and the second isn't seen at first.
    for (at, line) in uses.iter().enumerate() {
        assert!(
            line.contains(&format!("data-state=\"{}\"", at % 2)),
            "{line}"
        );
        assert!(
            line.contains(&format!("data-turn=\"{}\"", 1 - at % 2)),
            "{line}"
        );
        assert_eq!(line.contains(" hidden"), at % 2 == 1, "{line}");
        assert!(line.contains("role=\"button\""));
    }
}

#[test]
fn what_changes_inside_what_changes_is_there_too() {
    let mut holder = switch();
    holder["id"] = json!("set00002");
    for (at, (id, state, to)) in [("shut0001", "shut", "open"), ("open0001", "open", "shut")]
        .into_iter()
        .enumerate()
    {
        holder["children"][at] = json!({"id": id, "type": "frame", "name": state, "component": true, "variant": {"state": state},
        "w": 200, "h": 80, "children": [
            {"id": format!("head{at}001"), "type": "rect", "w": 200, "h": 20, "go": {"show": {"state": to}}},
            {"id": format!("turn{at}001"), "type": "use", "of": "off00001", "y": 40},
        ]});
    }
    holder["variants"] = json!({"state": ["shut", "open"]});
    let doc = design(&[
        switch(),
        holder,
        screen(
            "list0001",
            "Bills",
            0,
            &json!([{"id": "use00001", "type": "use", "of": "shut0001"}]),
        ),
    ]);
    let own = page(&doc, &["list0001"]);
    // Two states, with two states of a switch in each.
    assert_eq!(own.text.matches(" data-use=").count(), 6);
    assert_eq!(own.text.matches(" data-turn=").count(), 6);
}

#[test]
fn too_many_variants_are_left_out_and_it_says_so() {
    let values: Vec<String> = (0..MOST_STATES + 8).map(|at| format!("v{at}")).collect();
    let variants: Vec<Json> = values.iter().enumerate().map(|(at, value)| {
        let next = &values[(at + 1) % values.len()];
        json!({"id": format!("var{at:05}"), "type": "frame", "component": true, "variant": {"step": value},
            "w": 10, "h": 10, "fill": "#000000", "go": {"show": {"step": next}}})
    }).collect();
    let doc = design(&[
        json!({"id": "set00001", "type": "frame", "locked": true, "x": 2000, "variants": {"step": values}, "children": variants}),
        screen(
            "list0001",
            "Bills",
            0,
            &json!([{"id": "use00001", "type": "use", "of": "var00000"}]),
        ),
    ]);
    let own = page(&doc, &["list0001"]);
    assert_eq!(own.text.matches(" data-use=").count(), MOST_STATES);
    assert_eq!(own.notes.len(), 1);
}

#[test]
fn bars_that_stay_are_beside_what_scrolls() {
    let doc = design(&[json!({
        "id": "long0001", "type": "frame", "name": "Long", "w": 400, "h": 2000, "layout": "column", "children": [
            {"id": "head0001", "type": "frame", "name": "Top", "w": "fill", "h": 60, "fill": "#FF0000", "stay": true},
            {"id": "body0001", "type": "frame", "name": "Body", "w": "fill", "h": "fill", "fill": "#00FF00"},
            {"id": "tabs0001", "type": "rect", "name": "Tabs", "place": "free", "x": 0, "y": 1920, "w": 400, "h": 80, "fill": "#0000FF", "stay": true, "go": "next"},
        ],
    })]);
    let text = page(&doc, &["long0001"]).text;
    let bars: Vec<&str> = text
        .lines()
        .filter(|line| line.contains("data-bar data-above"))
        .collect();
    assert_eq!(bars.len(), 2);
    assert!(
        bars[0].contains("data-above=\"0\" data-under=\"1940\" data-high=\"60\""),
        "{}",
        bars[0]
    );
    assert!(
        bars[1].contains("data-above=\"1920\" data-under=\"0\" data-high=\"80\""),
        "{}",
        bars[1]
    );
    // The one in the column leaves its room behind, and the free one has none.
    assert_eq!(
        text.matches(" inert").count(),
        1 + without_header(PLAYER).matches(" inert").count()
    );
    assert_eq!(text.matches("data-go=\"next\"").count(), 1);
}

#[test]
fn pictures_are_in_it_once() {
    let asset = red();
    let fill = json!({"paint": "image", "asset": asset.id.as_str()});
    let picture = |id: &str, y: i32, more: &Json| {
        let mut own =
            json!({"id": id, "type": "rect", "x": 0, "y": y, "w": 40, "h": 20, "fill": fill});
        if !more.is_null() {
            own["fill"] = more.clone();
        }
        own
    };
    let tiled = json!({"paint": "image", "asset": asset.id.as_str(), "fit": "tile"});
    let doc = design_with(
        &[asset],
        &[screen(
            "list0001",
            "Bills",
            0,
            &json!([
                picture("one00001", 0, &Json::Null),
                picture("two00001", 40, &Json::Null),
                picture("six00001", 80, &tiled),
            ]),
        )],
    );
    let text = page(&doc, &["list0001"]).text;
    assert_eq!(text.matches("data-picture=\"0\"").count(), 2);
    assert_eq!(text.matches("var(--picture-0)").count(), 1);
    assert_eq!(text.matches("data:image/png;base64,").count(), 2);
    assert!(!text.contains("assets/"));
}

#[test]
fn files_are_read_without_what_is_over_them() {
    assert_eq!(
        without_header("// a\n\n  // b\nfunction x() {}\n// c\n"),
        "function x() {}\n// c\n"
    );
    assert!(without_header(STYLES).starts_with("[hidden]"));
    assert!(inline("a.jpg", b"x").starts_with("data:image/jpeg;"));
    assert!(inline("a.svg", b"x").starts_with("data:image/svg+xml;"));
}

/// What somebody does while a page is played.
#[derive(Clone, Copy, Debug)]
enum Does {
    Clicks(usize),
    Steps(isize),
    Back,
    First,
    Last,
    Closes,
}

fn does() -> impl Strategy<Value = Does> {
    prop_oneof![
        6 => (0..2_usize).prop_map(Does::Clicks),
        2 => select(vec![-1_isize, 1]).prop_map(Does::Steps),
        2 => Just(Does::Back),
        1 => Just(Does::First),
        1 => Just(Does::Last),
        2 => Just(Does::Closes),
    ]
}

const IDS: [&str; 5] = ["scr00000", "scr00001", "scr00002", "scr00003", "scr00004"];

fn goes() -> impl Strategy<Value = Json> {
    let moves = select(vec!["none", "fade", "push", "up"]);
    prop_oneof![
        1 => Just(json!("back")),
        1 => moves.clone().prop_map(|own| json!({"to": "next", "move": own})),
        3 => (select(IDS.to_vec()), moves.clone()).prop_map(|(to, own)| json!({"to": to, "move": own})),
        3 => (select(IDS.to_vec()), moves).prop_map(|(to, own)| json!({"to": to, "as": "over", "move": own})),
    ]
}

/// Where the button of the topmost screen is in the window.
fn place(play: &Play, button: &str) -> (f64, f64) {
    let cast = play.cast();
    let all = cast.tops.iter().zip(&cast.shifts).rev();
    let mut found = all.filter_map(|(laid, shift)| {
        let links = laid.links();
        let link = links.iter().find(|own| own.path.to_string() == button)?;
        Some(link.area.moved(shift.0, shift.1))
    });
    play.camera().on_canvas(&found.next().unwrap()).center()
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 40,
        rng_seed: RngSeed::Fixed(0x0F10),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// Whatever somebody does in a web page, they are where they would be in
    /// Zoba, and always on a screen that is there.
    #[test]
    fn a_page_leads_where_zoba_does(
        links in prop::collection::vec(goes(), 10),
        all in prop::collection::vec(does(), 1..24),
    ) {
        let layers: Vec<Json> = IDS.iter().enumerate().map(|(at, id)| {
            let buttons: Vec<Json> = (0..2).map(|own| {
                button(&format!("go0{own}000{at}"), 20 + 60 * i32::try_from(own).unwrap(), &links[at * 2 + own])
            }).collect();
            let mut layer = screen(id, id, i32::try_from(at).unwrap() * 500, &json!(buttons));
            // One lies beside those that come one after another.
            layer["locked"] = json!(at == 4);
            layer
        }).collect();
        let doc = design(&layers);
        let view = look_at(&doc);
        let text = flow(&view, &[path(PAGE)], "", &Look::default());
        // A page isn't a layer, so there is nothing to begin with.
        prop_assert_eq!(text.err(), Some(CantMake::NoScreens));
        let text = flow(&view, &paths(&IDS), "", &Look::default()).unwrap().text;

        let mut play = Play::new(&view, path(PAGE).first(), None).unwrap();
        play.resize((800.0, 700.0));
        play.calm(true);
        let runtime = Runtime::new().unwrap();
        let context = Context::full(&runtime).unwrap();
        context.with(|js| {
            let screens: Vec<Json> = IDS.iter().enumerate()
                .map(|(at, id)| json!({"id": id, "page": PAGE, "isInOrder": at != 4}))
                .collect();
            js.eval::<(), _>(format!("{JOURNEY}\nconst trip = journey({}, '{}');", json!(screens), IDS[0])).unwrap();
            for own in all {
                let code = match own {
                    Does::Clicks(own) => {
                        let at = play.name().chars().last().unwrap();
                        let id = format!("go0{own}000{at}");
                        play.click(place(&play, &id));
                        let tag = tag(&text, &crate::page::names::class_for(&id));
                        let said = |name: &str| tag.split(&format!("{name}=\"")).nth(1).and_then(|own| own.split('"').next());
                        let link = json!({
                            "to": said("data-go"),
                            "isOver": tag.contains(" data-over"),
                            "move": said("data-move").unwrap_or("none"),
                        });
                        format!("trip.follow({link})")
                    }
                    Does::Steps(by) => {
                        play.step(by);
                        format!("trip.step({by})")
                    }
                    Does::Back => {
                        play.back();
                        "trip.back()".to_owned()
                    }
                    Does::First => {
                        play.go_to_first();
                        "trip.goToEnd(false)".to_owned()
                    }
                    Does::Last => {
                        play.go_to_last();
                        "trip.goToEnd(true)".to_owned()
                    }
                    Does::Closes => {
                        // Beside all screens. Without one on top, nothing happens.
                        play.click((1.0, 1.0));
                        "trip.close()".to_owned()
                    }
                };
                js.eval::<(), _>(format!("{code}; undefined")).unwrap();
                let (base, top): (String, String) = (
                    js.eval("trip.now().base.id").unwrap(),
                    js.eval("(trip.now().over.at(-1) ?? trip.now().base).id").unwrap(),
                );
                prop_assert_eq!(&base, &play.now().to_string(), "after {:?}", own);
                prop_assert_eq!(&top, &play.name(), "after {:?}", own);
                prop_assert!(IDS.contains(&&*top));
            }
            Ok(())
        })?;
    }
}

/// `ZOBA_FLOW=/tmp/flow.html` keeps it, to try it in a browser.
#[test]
fn a_whole_flow_is_one_file() {
    let words = |id: &str, text: &str, more: &Json| {
        let mut own = json!({"id": id, "type": "text", "text": text, "font": "Inter", "size": 20});
        for (key, value) in zoba_doc::testing::map(more) {
            own[&key] = value;
        }
        own
    };
    let phone = |id: &str, name: &str, x: i32, h: i32, fill: &str, children: &Json| {
        json!({"id": id, "type": "frame", "name": name, "x": x, "w": 402, "h": h, "fill": fill, "clip": true,
            "layout": "column", "gap": 16, "padding": [72, 20, 0, 20], "children": children})
    };
    let wide = |id: &str, name: &str, fill: &str, go: &Json| {
        json!({"id": id, "type": "frame", "name": name, "w": "fill", "h": 52, "radius": 14, "fill": fill,
            "layout": "row", "justify": "center", "align": "center", "go": go,
            "children": [words(&format!("t{}", &id[1..]), name, &json!({"fill": "#FFFFFF"}))]})
    };
    let mut list = vec![
        json!({"id": "headbar1", "type": "frame", "name": "Head", "place": "free", "x": 0, "y": 0, "w": 402, "h": 56,
            "fill": "#17231F", "stay": true, "padding": 16, "layout": "row", "children": [words("headtxt1", "Bills", &json!({"fill": "#FFFFFF"}))]}),
        wide(
            "bpay0001",
            "Pay rent",
            "#2F9E80",
            &json!({"to": "pay00001", "move": "push"}),
        ),
        wide(
            "bbank001",
            "Choose bank",
            "#1746A2",
            &json!({"to": "sheet001", "as": "over", "move": "up"}),
        ),
        json!({"id": "use00001", "type": "use", "of": "off00001"}),
    ];
    for at in 0..24 {
        list.push(words(
            &format!("row{at:05}"),
            &format!("Bill {at}"),
            &json!({}),
        ));
    }
    list.push(json!({"id": "tabs0001", "type": "frame", "name": "Tabs", "place": "free", "x": 0, "y": 1720, "w": 402, "h": 80,
        "fill": "#DFF2EC", "stay": true, "children": [words("tabstxt1", "Tabs", &json!({"x": 20, "y": 20}))]}));
    let doc = design(&[
        switch(),
        phone("list0001", "Bills", 0, 1800, "#FFFFFF", &json!(list)),
        phone(
            "pay00001",
            "Pay",
            500,
            874,
            "#DFF2EC",
            &json!([
                words("paytext1", "Pay $420", &json!({"size": 32})),
                wide("bback001", "Go back", "#17231F", &json!("back")),
            ]),
        ),
        json!({"id": "sheet001", "type": "frame", "name": "Banks", "x": 1000, "w": 402, "h": 300, "fill": "#F2A65A", "locked": true,
            "layout": "column", "padding": 20, "children": [wide("bclose01", "Steward Bank", "#17231F", &json!("back"))]}),
    ]);
    let own = page(&doc, &["list0001"]);
    assert_eq!(own.count, 3);
    assert_eq!(own.text.matches("<html").count(), 1);
    assert_eq!(own.notes.len(), 1, "{:?}", own.notes);
    if let Some(to) = std::env::var_os("ZOBA_FLOW") {
        std::fs::write(to, own.text).unwrap();
    }
}
