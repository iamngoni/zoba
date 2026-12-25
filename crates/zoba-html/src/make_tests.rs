//
//  Zoba
//  make_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what the styles of an element say about where it is, and for
//! what stands for it.

use std::collections::HashMap;

use serde_json::json;

use super::*;
use crate::testing::{element, gallery, kids, near, turned};

fn spec(own: &mut Element, said: &[(&str, &str)]) {
    let said = said.iter();
    let said = said.map(|(name, value)| ((*name).to_owned(), (*value).to_owned()));
    own.extra.said = said.collect::<HashMap<_, _>>();
}

const BOX: [f64; 4] = [0.0, 0.0, 200.0, 100.0];

#[test]
fn things_follow_each_other_as_styles_say() {
    let flow = |styles: &[(&str, &str)]| flow(&element("div", BOX, styles));
    assert_eq!(flow(&[("display", "block")]), Flow::Block);
    for (word, justify) in [
        ("normal", Justify::Start),
        ("center", Justify::Center),
        ("flex-end", Justify::End),
        ("right", Justify::End),
        ("space-between", Justify::Between),
        ("space-around", Justify::Around),
        ("space-evenly", Justify::Evenly),
    ] {
        let row = flow(&[("display", "flex"), ("justify-content", word)]);
        assert_eq!(
            row,
            Flow::Row {
                wraps: false,
                justify
            },
            "{word}"
        );
    }
    let column = flow(&[
        ("display", "inline-flex"),
        ("flex-direction", "column-reverse"),
    ]);
    assert_eq!(
        column,
        Flow::Column {
            justify: Justify::Start
        }
    );
    let wraps = flow(&[("display", "flex"), ("flex-wrap", "wrap")]);
    assert_eq!(
        wraps,
        Flow::Row {
            wraps: true,
            justify: Justify::Start
        }
    );
}

#[test]
fn columns_are_as_wide_as_they_were_told_to_be() {
    let tracks = |used: &str, told: &str| {
        let styles = [
            ("display", "grid"),
            ("grid-template-columns", used),
            ("column-gap", "12px"),
        ];
        let mut own = element("div", BOX, &styles);
        spec(&mut own, &[("grid-template-columns", told)]);
        let Flow::Grid { columns, gap } = flow(&own) else {
            panic!("a grid");
        };
        assert_eq!(gap.to_bits(), 12.0_f64.to_bits());
        columns
            .into_iter()
            .map(|(track, _)| track)
            .collect::<Vec<_>>()
    };
    let (one, is) = (Track::Share(1.0), Track::Is);
    assert_eq!(tracks("60px 60px", "1fr 1fr"), [one, one]);
    assert_eq!(
        tracks("80px 40px 40px", "80px repeat(2, 1fr)"),
        [is(80.0), one, one]
    );
    assert_eq!(
        tracks("60px 60px", "repeat(auto-fill, minmax(50px, 1fr))"),
        [one, one]
    );
    assert_eq!(
        tracks("30px 90px", "max-content minmax(0, 2fr)"),
        [Track::Hug, Track::Share(2.0)]
    );
    assert_eq!(tracks("30px 90px", "auto 90px"), [one, is(90.0)]);
    // What a page says in other words is as wide as it came out.
    assert_eq!(tracks("30px 90px", "subgrid"), [is(30.0), is(90.0)]);
    assert_eq!(tracks("60px 60px", "calc(50% - 6px) 1fr"), [one, one]);
}

#[test]
fn things_in_a_grid_take_the_columns_they_ask_for() {
    let span = |start: &str, end: &str| {
        let own = element(
            "div",
            BOX,
            &[("grid-column-start", start), ("grid-column-end", end)],
        );
        super::span(&own.style, "column")
    };
    assert_eq!(span("auto", "auto"), 1);
    assert_eq!(span("span 3", "auto"), 3);
    assert_eq!(span("2", "span 2"), 2);
    assert_eq!(span("1", "4"), 3);
    assert_eq!(span("1", "-1"), 1);
}

#[test]
fn sizes_come_from_what_was_said_about_them() {
    let hint = |own: &[(&str, &str)], said: &[(&str, &str)], holder: &[(&str, &str)]| {
        let mut own = element("div", BOX, own);
        spec(&mut own, said);
        super::hint(&own, Some(&element("div", BOX, holder)), 1.0)
    };
    let sides = |own: &Hint| (own.w, own.h);
    let block = [("display", "block"), ("float", "none")];
    assert_eq!(sides(&hint(&block, &[], &block)), (Side::Fill, Side::Hug));
    for (said, wanted) in [
        ("100%", Side::Fill),
        ("fit-content", Side::Hug),
        ("50%", Side::Is),
        ("12rem", Side::Is),
    ] {
        assert_eq!(hint(&block, &[("width", said)], &block).w, wanted, "{said}");
    }
    // In a row what grows fills it, and across it everything does that isn't
    // told otherwise.
    let flex = [("display", "flex"), ("align-items", "normal")];
    let grows = [
        ("flex-grow", "1"),
        ("float", "none"),
        ("align-self", "auto"),
    ];
    assert_eq!(sides(&hint(&grows, &[], &flex)), (Side::Fill, Side::Fill));
    let middle = [("float", "none"), ("align-self", "center")];
    assert_eq!(sides(&hint(&middle, &[], &flex)), (Side::Hug, Side::Hug));
    let down = [
        ("display", "flex"),
        ("flex-direction", "column"),
        ("align-items", "center"),
    ];
    assert_eq!(sides(&hint(&grows, &[], &down)), (Side::Hug, Side::Fill));
    let grid = [("display", "grid"), ("justify-items", "start")];
    assert_eq!(sides(&hint(&middle, &[], &grid)), (Side::Hug, Side::Hug));
    // What is held at both sides is as wide as there is room.
    let free = [("position", "absolute")];
    let held = hint(
        &free,
        &[("left", "0px"), ("right", "0px"), ("bottom", "4px")],
        &block,
    );
    assert_eq!(
        (sides(&held), held.ends),
        ((Side::Fill, Side::Hug), (false, true))
    );
    let limits = [("max-width", "200px"), ("min-height", "80px")];
    let limited = hint(&block, &limits, &block);
    assert_eq!(
        (limited.most, limited.least),
        (Some(200.0), None),
        "only what it came to"
    );
}

#[test]
fn letters_of_a_font_of_icons_are_icons() {
    let own = turned(
        "<style>i{font:normal 24px/1 'Material Symbols Rounded';color:#C8562F;display:block;opacity:.5}</style>
         <div style='padding:20px'><i>home</i></div>",
    );
    let icon = own.all(&|own| own["type"] == "icon");
    assert_eq!(icon.len(), 1, "{:?}", own.names());
    assert_eq!(
        (&icon[0]["icon"], &icon[0]["fill"]),
        (&json!("home"), &json!("#C8562F"))
    );
    assert_eq!(
        (&icon[0]["w"], &icon[0]["opacity"]),
        (&json!(24), &json!(0.5))
    );
}

#[test]
fn what_lies_under_the_box_it_is_in_comes_before_it() {
    let own = turned(
        "<div style='padding:40px;position:relative;z-index:0'>
           <div style='position:relative;width:200px;height:80px;background:#FFFFFF80'>
             <b style='position:absolute;z-index:-1;left:-20px;top:-20px;width:80px;height:60px;background:#C8562F'></b>
             <p style='margin:0'>Over it</p></div></div>",
    );
    own.is_like("under", 0.01);
    let fills = own.all(&|own| own["fill"] == "#C8562F" || own["fill"] == "#FFFFFF80");
    assert_eq!(fills[0]["fill"], "#C8562F", "it is painted first");
    // A solid box hides it, where it lets nothing stick out.
    let hidden = turned(
        "<div style='position:relative;z-index:0;padding:40px'>
           <div style='overflow:hidden;width:200px;height:80px;background:#fff'>
             <b style='position:relative;z-index:-1;display:block;margin:-20px;width:80px;height:60px;background:#C8562F'></b></div></div>",
    );
    hidden.is_like("hidden-under", 0.001);
    assert!(kids(&hidden.layers.layer).is_empty() || hidden.apart() < 0.001);
}

#[test]
fn what_styles_add_is_turned_too() {
    gallery("arrows", |own| {
        let turns = |degrees: f64| {
            own.all(&|own| own["rotate"].as_f64().is_some_and(|own| near(own, degrees)))
        };
        // Two slanted lines between the places, one tip, and two arrows that
        // are two sides of a box: one in a custom element, whose own styles
        // say that they matter most.
        assert_eq!(turns(15.0).len(), 2);
        let turned = turns(45.0);
        assert_eq!(turned.len(), 3, "{:?}", own.names());
        let sided: Vec<&Json> = turned
            .iter()
            .filter(|own| !own["stroke"].is_null())
            .map(|own| &own["stroke"]["paint"])
            .collect();
        assert_eq!(sided, [&json!("#2D6BFF"), &json!("#E08A66")]);
        // Letters that are larger as well are as large as they look.
        let mark = turns(-10.0);
        assert_eq!(mark.len(), 1);
        assert_eq!(own.at("“")["size"], 60);
        // What only goes along in a line can't be turned, whatever styles say.
        assert_eq!(own.all(&|own| !own["rotate"].is_null()).len(), 6);
        let line = own.at("What goes along in a line as it is stays");
        assert_eq!(line["type"], "text");
        // Turned in space it is a picture, as is what a script draws in the
        // custom element.
        let pictures = own.all(&|own| own["fill"]["paint"] == "image");
        assert_eq!(pictures.len(), 2);
    });
}
