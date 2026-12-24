//
//  Zoba
//  layout_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what frames say about where things in them go.

use serde_json::{Value as Json, json};

use super::*;
use crate::testing::{Site, home, look_at, themed};

/// What a page says about a frame of 200 by 100 with these layers in it,
/// without its own size and place.
fn frame(keys: &Json, layers: &[Json]) -> String {
    let said = Site::of(&[home(keys, layers)]).rule(".home");
    let said = said.replace("width: 200px; height: 100px; margin: 0 auto", "");
    let said = said.replace("; ;", ";");
    said.trim_matches([';', ' ']).to_owned()
}

fn rects(count: usize, width: &Json) -> Vec<Json> {
    vec![json!({"type": "rect", "w": width, "h": 10}); count]
}

/// Something that shows how big it is.
fn pill(width: &Json) -> Json {
    json!({"type": "frame", "layout": "row", "fill": "#EEEEEE", "w": width,
        "children": [{"type": "text", "text": "x"}]})
}

fn words() -> Json {
    json!({"type": "text", "text": "Hi"})
}

#[test]
fn a_line_says_where_things_go_along_it() {
    let ways = [
        ("start", "display: flex"),
        ("center", "display: flex; justify-content: center"),
        ("end", "display: flex; justify-content: flex-end"),
        ("between", "display: flex; justify-content: space-between"),
        ("around", "display: flex; justify-content: space-around"),
        ("evenly", "display: flex; justify-content: space-evenly"),
    ];
    for (way, said) in ways {
        let row = json!({"layout": "row", "justify": way});
        assert_eq!(frame(&row, &rects(3, &json!(20))), said);
    }
    // It makes no difference for a line that is full.
    let row = json!({"layout": "row", "justify": "center"});
    assert_eq!(frame(&row, &rects(3, &json!("fill"))), "display: flex");
    let row = json!({"layout": "row", "justify": "between"});
    assert_eq!(frame(&row, &rects(1, &json!(20))), "display: flex");
    let hugs = json!({"type": "frame", "name": "Row", "layout": "row", "justify": "center",
        "gap": 3, "children": rects(2, &json!(20))});
    let page = Site::of(&[home(&json!({"layout": "column"}), &[hugs])]);
    assert_eq!(page.rule(".row"), "display: flex; gap: 3px");
}

#[test]
fn a_line_says_where_things_go_across_it() {
    let row =
        |align: &str, layers: &[Json]| frame(&json!({"layout": "row", "align": align}), layers);
    let hugging = [words(), pill(&json!("hug"))];
    assert_eq!(
        row("start", &hugging),
        "display: flex; align-items: flex-start"
    );
    assert_eq!(
        row("center", &hugging),
        "display: flex; align-items: center"
    );
    assert_eq!(row("end", &hugging), "display: flex; align-items: flex-end");
    assert_eq!(
        row("baseline", &hugging),
        "display: flex; align-items: baseline"
    );
    assert_eq!(row("stretch", &hugging), "display: flex");
    // Nobody sees how tall plain words are, and a size that is set stays.
    assert_eq!(row("start", &[words()]), "display: flex");
    assert_eq!(row("start", &rects(2, &json!(20))), "display: flex");
    let filled = json!({"type": "rect", "w": 20, "h": "fill"});
    assert_eq!(row("center", &[filled]), "display: flex");
}

#[test]
fn most_layers_decide_and_the_others_say_so_themselves() {
    let page = |align: &str, layers: [Json; 3]| {
        let mut layers = layers;
        layers[0]["name"] = json!("It");
        let column = json!({"layout": "column", "align": align});
        let page = Site::of(&[home(&column, &layers)]);
        (page.rule(".home"), page.rule(".it"))
    };
    let (fills, hugs) = (pill(&json!("fill")), pill(&json!("hug")));
    let (home, it) = page("start", [hugs.clone(), fills.clone(), fills.clone()]);
    assert!(!home.contains("align-items"));
    assert!(it.contains("align-self: flex-start"), "{it}");
    let (home, it) = page("start", [fills.clone(), hugs.clone(), hugs.clone()]);
    assert!(home.contains("align-items: flex-start"));
    assert!(it.contains("align-self: stretch"), "{it}");
    let (home, it) = page("center", [fills, hugs.clone(), hugs]);
    assert!(home.contains("align-items: center"));
    assert!(it.contains("align-self: stretch"), "{it}");
}

#[test]
fn gaps_and_padding_are_as_short_as_they_can_be() {
    let two = rects(2, &json!(20));
    let said = [
        (
            json!({"layout": "row", "gap": 4}),
            "display: flex; gap: 4px",
        ),
        (
            json!({"layout": "column", "gap": 4}),
            "display: flex; flex-direction: column; gap: 4px",
        ),
        (
            json!({"layout": "row", "padding": 8}),
            "display: flex; padding: 8px",
        ),
        (
            json!({"layout": "row", "padding": [4, 8]}),
            "display: flex; padding: 4px 8px",
        ),
        (
            json!({"layout": "row", "padding": [1, 2, 3, 0]}),
            "display: flex; padding: 1px 2px 3px 0",
        ),
    ];
    for (keys, said) in said {
        assert_eq!(
            frame(&keys, &two).replace("; padding", " padding"),
            said.replace("; padding", " padding")
        );
    }
    // One layer has no gap.
    let row = json!({"layout": "row", "gap": 4});
    assert_eq!(frame(&row, &rects(1, &json!(20))), "display: flex");
    assert_eq!(
        frame(&json!({"layout": "row", "padding": 8}), &[]),
        "padding: 8px"
    );
}

#[test]
fn rows_can_wrap() {
    let wraps = json!({"layout": "row", "wrap": true, "gap": [4, 8]});
    assert_eq!(
        frame(&wraps, &rects(3, &json!(90))),
        "display: flex; flex-wrap: wrap; align-content: flex-start; gap: 4px 8px"
    );
    // On one line things go to where the whole height says.
    assert_eq!(
        frame(&wraps, &rects(2, &json!(90))),
        "display: flex; flex-wrap: wrap; gap: 4px 8px"
    );
    let hugs = json!({"layout": "row", "wrap": true, "gap": 4, "h": "hug"});
    let said = frame(&hugs, &rects(3, &json!(90)));
    assert!(!said.contains("align-content"), "{said}");
}

#[test]
fn grids_say_what_their_columns_are() {
    let columns = [
        (json!(3), "repeat(3, minmax(0, 1fr))"),
        (json!(1), "minmax(0, 1fr)"),
        (json!([40, "2fr", "hug"]), "40px minmax(0, 2fr) max-content"),
        (json!([40, 40]), "repeat(2, 40px)"),
    ];
    for (columns, said) in columns {
        let grid = json!({"layout": "grid", "columns": columns, "h": "hug"});
        let grid = Site::of(&[home(&grid, &rects(1, &json!("fill")))]);
        let own = format!("display: grid; grid-template-columns: {said}; width: 200px");
        assert_eq!(grid.rule(".home").replace("; margin: 0 auto", ""), own);
    }
}

#[test]
fn grids_say_what_their_rows_are() {
    let grid = json!({"layout": "grid", "columns": 2, "gap": [4, 8]});
    let columns = "display: grid; grid-template-columns: repeat(2, minmax(0, 1fr))";
    let low = json!({"type": "rect", "w": "fill", "h": 10});
    let open = json!({"type": "rect", "w": "fill", "h": "fill"});
    let tall = json!({"type": "rect", "w": "fill", "h": "fill", "span": [1, 2]});
    assert_eq!(
        frame(&grid, &[low.clone(), low.clone(), low.clone()]),
        format!("{columns}; align-content: start; gap: 4px 8px")
    );
    let all = [open.clone(), open.clone(), open.clone()];
    assert_eq!(
        frame(&grid, &all),
        format!("{columns}; grid-template-rows: repeat(2, minmax(0, 1fr)); gap: 4px 8px")
    );
    // A row is only as tall as something in it that has a height.
    let some = [open.clone(), open, low.clone()];
    assert_eq!(
        frame(&grid, &some),
        format!("{columns}; grid-template-rows: minmax(0, 1fr) auto; gap: 4px 8px")
    );
    // What reaches over several rows says nothing about any of them.
    assert_eq!(
        frame(&grid, &[tall, low.clone(), low]),
        format!("{columns}; align-content: start; gap: 4px 8px")
    );
}

#[test]
fn grids_line_up_what_is_in_their_cells() {
    let page = |justify: &str, align: &str, layers: &[Json]| {
        let grid = json!({"layout": "grid", "columns": 2, "justify": justify, "align": align});
        let said = frame(&grid, layers);
        let start =
            "display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); align-content: start";
        said.strip_prefix(start)
            .unwrap()
            .trim_start_matches("; ")
            .to_owned()
    };
    let two = rects(2, &json!(20));
    assert_eq!(
        page("center", "end", &two),
        "justify-items: center; align-items: end"
    );
    assert_eq!(
        page("end", "center", &two),
        "justify-items: end; align-items: center"
    );
    assert_eq!(page("start", "start", &two), "");
    // What hugs would be stretched over its cell.
    let two = [pill(&json!("hug")), pill(&json!("hug"))];
    assert_eq!(
        page("start", "start", &two),
        "justify-items: start; align-items: start"
    );
}

#[test]
fn layouts_can_follow_variables() {
    let vars = json!({"a": 4, "b": 9, "side": 64});
    let said = |keys: Json| {
        let layers = [home(&keys, &rects(3, &json!(90)))];
        let doc = themed(&json!({}), &vars, &layers);
        Site::new(&look_at(&doc), crate::Kind::Html).rule(".home")
    };
    let row = said(json!({"layout": "row", "wrap": true, "gap": ["$a", "$b"],
        "padding": ["$a", 3, "$a", 0]}));
    assert!(row.contains("gap: var(--a) var(--b); "), "{row}");
    assert!(row.ends_with("padding: var(--a) 3px var(--a) 0"), "{row}");
    let grid = said(json!({"layout": "grid", "columns": ["$side", "1fr"], "gap": "$a"}));
    assert!(
        grid.contains("grid-template-columns: var(--side) minmax(0, 1fr); "),
        "{grid}"
    );
    assert!(grid.contains("gap: var(--a); "), "{grid}");
}

#[test]
fn the_same_is_only_said_once() {
    let written = |all: &[&str]| {
        let all: Vec<String> = all.iter().map(|own| (*own).to_owned()).collect();
        repeated(&all)
    };
    assert_eq!(written(&["auto"]), "auto");
    assert_eq!(written(&["auto", "auto"]), "repeat(2, auto)");
    assert_eq!(written(&["auto", "1px", "auto"]), "auto 1px auto");
}
