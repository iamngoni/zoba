//
//  Zoba
//  place_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for where layers say they are.

use serde_json::{Value as Json, json};

use super::*;
use crate::testing::{Site, home, it, look_at, themed};

/// What is said about three boxes that are in a frame like this.
fn three(keys: &Json, width: &Json) -> [String; 3] {
    let layers =
        ["A", "B", "C"].map(|name| json!({"type": "rect", "name": name, "w": width, "h": 10}));
    let page = Site::of(&[home(keys, &layers)]);
    [".a", ".b", ".c"].map(|class| page.rule(class))
}

#[test]
fn layers_are_measured_from_their_pin() {
    let places = [
        (json!({"x": 10, "y": 5}), "top: 5px; left: 10px"),
        (
            json!({"x": 10, "y": 5, "pin": ["right", "bottom"]}),
            "right: 10px; bottom: 5px",
        ),
        (
            json!({"x": 3, "y": 0, "pin": ["right", "top"]}),
            "top: 0; right: 3px",
        ),
    ];
    for (keys, said) in places {
        let said = format!("position: absolute; {said}; width: 80px; height: 40px");
        assert_eq!(it(&json!({}), &keys), said);
    }
    let middle = [
        (
            json!({"pin": ["center", "middle"]}),
            "top: 50%; left: 50%",
            "-50% -50%",
        ),
        (
            json!({"x": 4, "y": -6, "pin": ["center", "middle"]}),
            "top: calc(50% - 6px); left: calc(50% + 4px)",
            "-50% -50%",
        ),
        (
            json!({"x": 3, "y": 2, "pin": ["center", "top"]}),
            "top: 2px; left: calc(50% + 3px)",
            "-50%",
        ),
        (
            json!({"x": 3, "y": 2, "pin": ["left", "middle"]}),
            "top: calc(50% + 2px); left: 3px",
            "0 -50%",
        ),
    ];
    for (keys, place, moved) in middle {
        let said =
            format!("position: absolute; {place}; width: 80px; height: 40px; translate: {moved}");
        assert_eq!(it(&json!({}), &keys), said);
    }
    // In a row it only goes for those that aren't placed by it.
    let badge = json!({"place": "free", "x": 4, "y": 4, "pin": ["right", "top"]});
    let said = "position: absolute; top: 4px; right: 4px; width: 80px; height: 40px";
    assert_eq!(it(&json!({"layout": "row"}), &badge), said);
}

#[test]
fn what_fills_reaches_from_side_to_side() {
    let both = json!({"x": 10, "y": 8, "w": "fill", "h": "fill"});
    assert_eq!(
        it(&json!({}), &both),
        "position: absolute; top: 8px; right: 10px; bottom: 8px; left: 10px"
    );
    // A button is as big as what is in it, however it is held.
    let button = |x: u8| {
        let button = json!({"type": "frame", "name": "Save button", "layout": "row", "x": x, "y": 5,
            "w": "fill", "h": "fill", "children": [{"type": "text", "text": "Save"}]});
        Site::of(&[home(&json!({}), &[button])]).rule(".save-button")
    };
    assert_eq!(
        button(10),
        "position: absolute; top: 5px; left: 10px; display: flex; width: calc(100% - 20px); \
         height: calc(100% - 10px)"
    );
    assert!(button(0).contains(" width: 100%; "));
}

#[test]
fn groups_are_where_their_layers_are() {
    let inner = json!({"type": "group", "name": "Inner", "x": 30, "y": 10, "children": [
        {"type": "rect", "name": "B", "x": 1, "y": 2, "w": 20, "h": 10}]});
    let outer = json!({"type": "group", "name": "Outer", "x": 20, "y": 30, "children": [
        {"type": "rect", "name": "A", "x": 5, "y": 5, "w": 20, "h": 10}, inner]});
    let page = Site::of(&[home(&json!({}), &[outer])]);
    let places = [
        (".outer", "top: 35px; left: 25px; width: 46px; height: 17px"),
        (".a", "top: 0; left: 0; width: 20px; height: 10px"),
        (".inner", "top: 7px; left: 26px; width: 20px; height: 10px"),
        (".b", "top: 0; left: 0; width: 20px; height: 10px"),
    ];
    for (class, said) in places {
        assert_eq!(page.rule(class), format!("position: absolute; {said}"));
    }
}

#[test]
fn some_things_would_be_squeezed() {
    let line = |x: u8, keys: Json| {
        let mut own = json!({"type": "text", "text": "Some words here", "x": x});
        for (key, value) in keys.as_object().unwrap() {
            own[key] = value.clone();
        }
        it(&json!({}), &own).contains("white-space: nowrap")
    };
    let words = json!({"w": "hug", "h": "hug"});
    assert!(line(120, words.clone()) && !line(20, words));
    let middle = json!({"w": "hug", "h": "hug", "pin": ["center", "top"]});
    assert!(line(0, middle));
    let card = |keys: &Json| {
        let card = json!({"type": "frame", "w": "hug", "h": "hug", "layout": "row", "x": 150,
            "children": [{"type": "text", "text": "Some words"}]});
        it(keys, &card)
    };
    assert_eq!(
        card(&json!({})),
        "position: absolute; top: 0; left: 150px; display: flex; width: max-content"
    );
    assert_eq!(
        card(&json!({"layout": "column", "w": 50})),
        "display: flex; width: max-content"
    );
    assert_eq!(card(&json!({"layout": "column"})), "display: flex");
    assert_eq!(
        card(&json!({"layout": "row", "w": 50})),
        "display: flex; flex-shrink: 0"
    );
    let grid = json!({"layout": "grid", "columns": 4});
    assert_eq!(card(&grid), "display: flex; width: max-content");
}

#[test]
fn what_fills_a_line_takes_what_is_left() {
    let row = json!({"layout": "row"});
    assert_eq!(three(&row, &json!("fill")), ["flex: 1; height: 10px"; 3]);
    let column = json!({"layout": "column"});
    assert_eq!(it(&column, &json!({"h": "fill"})), "flex: 1; width: 80px");
    // It isn't made bigger by what is in it.
    let full = json!({"type": "frame", "w": "fill", "h": "hug", "layout": "row",
        "children": [{"type": "rect", "w": 300, "h": 10}]});
    assert_eq!(it(&row, &full), "display: flex; flex: 1; min-width: 0");
    let least = json!({"type": "frame", "w": "fill", "h": "hug", "minW": 20, "layout": "row",
        "children": [{"type": "rect", "w": 300, "h": 10}]});
    assert_eq!(it(&row, &least), "display: flex; flex: 1; min-width: 20px");
    // Words that are too long are broken, and lines go on below.
    let long = json!({"type": "text", "w": "fill", "h": "hug",
        "text": "Donaudampfschifffahrtsgesellschaftskapitän"});
    assert!(it(&row, &long).starts_with("flex: 1; font-size: 16px; "));
    let lines = json!({"type": "text", "h": "fill", "text": "1\n2\n3\n4\n5\n6\n7"});
    assert!(it(&column, &lines).starts_with("flex: 1; width: 80px; min-height: 0; "));
}

#[test]
fn different_paddings_share_out_the_same() {
    let side = |name: &str, padding: u8| {
        json!({"type": "frame", "name": name, "w": "fill", "layout": "row", "padding": [0, padding],
            "children": [{"type": "text", "text": "x"}]})
    };
    let row = home(&json!({"layout": "row"}), &[side("A", 20), side("B", 4)]);
    let page = Site::of(&[row]);
    assert_eq!(
        page.rule(".a"),
        "display: flex; flex: 1 1 40px; padding: 0 20px"
    );
    assert_eq!(
        page.rule(".b"),
        "display: flex; flex: 1 1 40px; padding: 0 4px"
    );
}

#[test]
fn layers_can_lie_over_each_other() {
    let row = json!({"layout": "row", "gap": -6});
    let own = "width: 20px; height: 10px";
    let next = format!("{own}; margin: 0 0 0 -6px");
    assert_eq!(
        three(&row, &json!(20)),
        [own.to_owned(), next.clone(), next]
    );
    let column = json!({"layout": "column", "gap": -6});
    let [_, second, _] = three(&column, &json!(20));
    assert_eq!(second, format!("{own}; margin: -6px 0 0"));
    // Those that are spread out come closer when they lack room.
    let wide = "flex-shrink: 0; width: 90px; height: 10px";
    let spread = [
        ("between", "", "-35px"),
        ("around", "-11.667px", "-23.333px"),
        ("evenly", "-17.5px", "-17.5px"),
    ];
    for (justify, first, others) in spread {
        let row = json!({"layout": "row", "justify": justify});
        let said = |margin: &str| {
            if margin.is_empty() {
                wide.to_owned()
            } else {
                format!("{wide}; margin: 0 0 0 {margin}")
            }
        };
        let all = [said(first), said(others), said(others)];
        assert_eq!(three(&row, &json!(90)), all, "{justify}");
    }
    // With a gap between them they stick out instead.
    let row = json!({"layout": "row", "gap": 4, "justify": "between"});
    assert_eq!(three(&row, &json!(90)), [wide; 3]);
}

#[test]
fn turned_layers_make_their_own_room() {
    let turned = [
        (json!({"rotate": 45}), "rotate: 45deg"),
        (
            json!({"rotate": -12.5, "flip": "x"}),
            "rotate: -12.5deg; scale: -1 1",
        ),
        (json!({"flip": "y"}), "scale: 1 -1"),
        (json!({"flip": "xy"}), "scale: -1"),
    ];
    for (keys, said) in turned {
        let place = "position: absolute; top: 0; left: 0; width: 80px; height: 40px";
        assert_eq!(it(&json!({}), &keys), format!("{place}; {said}"));
    }
    let row = json!({"layout": "row"});
    assert_eq!(
        it(&row, &json!({"rotate": 90})),
        "width: 80px; height: 40px; margin: 20px -20px; rotate: 90deg"
    );
    assert_eq!(
        it(&row, &json!({"rotate": 180})),
        "width: 80px; height: 40px; rotate: 180deg"
    );
}

#[test]
fn cells_say_how_far_they_reach() {
    let grid = json!({"layout": "grid", "columns": 2});
    let filled = |span: Json| it(&grid, &json!({"w": "fill", "span": span}));
    assert_eq!(filled(json!(2)), "grid-column: span 2; height: 40px");
    assert_eq!(filled(json!([1, 2])), "grid-row: span 2; height: 40px");
    // There are no more columns than that.
    assert_eq!(filled(json!([5, 1])), "grid-column: span 2; height: 40px");
    let ends = json!({"layout": "grid", "columns": 2, "justify": "end", "align": "center"});
    let layers = [
        json!({"type": "rect", "name": "It", "w": "fill", "h": "fill"}),
        json!({"type": "rect", "w": 20, "h": 10}),
    ];
    let page = Site::of(&[home(&ends, &layers)]);
    assert_eq!(
        page.rule(".it"),
        "justify-self: stretch; align-self: stretch"
    );
    let layers = [
        json!({"type": "frame", "name": "It", "layout": "row", "fill": "#EEEEEE",
            "children": [{"type": "text", "text": "x"}]}),
        json!({"type": "rect", "w": "fill", "h": "fill"}),
        json!({"type": "rect", "w": "fill", "h": "fill"}),
    ];
    let page = Site::of(&[home(&grid, &layers)]);
    let said = "display: flex; justify-self: start; align-self: start; background: #EEEEEE";
    assert_eq!(page.rule(".it"), said);
}

#[test]
fn places_can_follow_variables() {
    let layers = [home(
        &json!({}),
        &[
            json!({"type": "rect", "name": "A", "x": "$off", "y": "$off", "w": 9, "h": 9,
            "pin": ["right", "bottom"]}),
            json!({"type": "rect", "name": "B", "x": "$off", "w": 9, "h": 9, "pin": ["center", "top"]}),
            json!({"type": "group", "name": "C", "x": "$off", "children": [
            {"type": "rect", "x": 5, "w": 9, "h": 9}]}),
        ],
    )];
    let doc = themed(&json!({}), &json!({"off": 12}), &layers);
    let page = Site::new(&look_at(&doc), crate::Kind::Html);
    let own = |class: &str| page.rule(class).replace("; width: 9px; height: 9px", "");
    assert_eq!(
        own(".a"),
        "position: absolute; right: var(--off); bottom: var(--off)"
    );
    assert_eq!(
        own(".b"),
        "position: absolute; top: 0; left: calc(50% + 12px); translate: -50%"
    );
    // The first layer of the group isn't where the variable says.
    assert_eq!(own(".c"), "position: absolute; top: 0; left: 17px");
}

#[test]
fn the_middle_can_be_moved() {
    assert_eq!(from_middle(0.0001), "50%");
    assert_eq!(from_middle(2.5), "calc(50% + 2.5px)");
    assert_eq!(from_middle(-2.5), "calc(50% - 2.5px)");
}
