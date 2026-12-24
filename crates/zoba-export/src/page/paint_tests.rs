//
//  Zoba
//  paint_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the borders, shadows and effects of boxes.

use serde_json::{Value as Json, json};

use super::*;
use crate::{
    Kind,
    testing::{Site, home, it, look_at, themed},
};

const PLACE: &str = "position: absolute; top: 0; left: 0; width: 80px; height: 40px";

fn page(keys: &Json) -> Site {
    let mut own = json!({"type": "rect", "name": "It", "w": 80, "h": 40});
    for (key, value) in keys.as_object().unwrap() {
        own[key] = value.clone();
    }
    Site::of(&[home(&json!({}), &[own])])
}

/// What is said about a box, without its size and place.
fn said(keys: &Json) -> String {
    let said = it(&json!({}), keys);
    said.strip_prefix(PLACE)
        .unwrap()
        .trim_start_matches("; ")
        .to_owned()
}

/// What is said about something that lies over it.
fn sheet(page: &Site, place: &str) -> String {
    let said = page.rule(&format!(".it::{place}"));
    let start = "content: \"\"; position: absolute; ";
    let end = "; pointer-events: none";
    let said = said.strip_prefix(start).unwrap_or_default();
    said.strip_suffix(end).unwrap_or_default().to_owned()
}

fn border(width: &Json, align: &str) -> Json {
    json!({"stroke": {"paint": "#111111", "width": width, "align": align}})
}

fn ink() -> Json {
    json!({"paint": "linear", "from": [0, 0.5], "to": [1, 0.5],
        "stops": [["#FF0000", 0], ["#0000FF", 1]]})
}

#[test]
fn corners_are_round() {
    assert_eq!(said(&json!({"radius": 8})), "border-radius: 8px");
    assert_eq!(
        said(&json!({"radius": [8, 8, 0, 0]})),
        "border-radius: 8px 8px 0 0"
    );
    assert_eq!(said(&json!({"radius": 0})), "");
    assert_eq!(said(&json!({"type": "ellipse"})), "border-radius: 50%");
}

#[test]
fn an_even_border_is_a_ring() {
    let rings = [
        (border(&json!(1), "inside"), "inset 0 0 0 1px #111111"),
        (border(&json!(3), "outside"), "0 0 0 3px #111111"),
        (
            border(&json!(3), "center"),
            "inset 0 0 0 1.5px #111111, 0 0 0 1.5px #111111",
        ),
        (
            border(&json!([1, 0, 0, 0]), "inside"),
            "inset 0 1px 0 #111111",
        ),
        (
            border(&json!([0, 2, 0, 0]), "inside"),
            "inset -2px 0 0 #111111",
        ),
        (
            border(&json!([0, 0, 1, 0]), "inside"),
            "inset 0 -1px 0 #111111",
        ),
        (
            border(&json!([0, 0, 0, 2]), "inside"),
            "inset 2px 0 0 #111111",
        ),
        (border(&json!([1, 0, 0, 0]), "outside"), "0 -1px 0 #111111"),
        (border(&json!([0, 2, 0, 0]), "outside"), "2px 0 0 #111111"),
        (border(&json!([0, 0, 1, 0]), "outside"), "0 1px 0 #111111"),
        (border(&json!([0, 0, 0, 2]), "outside"), "-2px 0 0 #111111"),
    ];
    for (keys, shadow) in rings {
        assert_eq!(said(&keys), format!("box-shadow: {shadow}"));
    }
    let both = json!({"stroke": [{"paint": "#111111", "width": 1},
        {"paint": "#FF0000", "width": 3, "align": "outside"}]});
    assert_eq!(
        said(&both),
        "box-shadow: inset 0 0 0 1px #111111, 0 0 0 3px #FF0000"
    );
}

#[test]
fn any_other_border_lies_over_the_box() {
    let borders = [
        (
            border(&json!([1, 2, 3, 4]), "inside"),
            "inset: 0; border: 0 solid #111111; border-width: 1px 2px 3px 4px",
        ),
        (
            json!({"radius": 8, "stroke": {"paint": "#111111", "width": [0, 0, 1, 0]}}),
            "inset: 0; border: 0 solid #111111; border-width: 0 0 1px; border-radius: inherit",
        ),
        (
            json!({"type": "ellipse", "stroke": {"paint": "#111111", "width": 2, "dash": [6, 4]}}),
            "inset: 0; border: 2px dashed #111111; border-radius: 50%",
        ),
        (
            json!({"radius": [8, 0, 8, 0], "stroke": {"paint": "#111111", "width": 2, "dash": [0, 4],
            "cap": "round", "align": "outside"}}),
            "inset: -2px; border: 2px dotted #111111; border-radius: 10px 0",
        ),
        (
            json!({"radius": 8, "stroke": {"paint": ink(), "width": 2}}),
            "inset: 0; padding: 2px; background: linear-gradient(90deg, #FF0000, #0000FF); \
             border-radius: inherit; \
             mask: linear-gradient(#000 0 0) content-box exclude, linear-gradient(#000 0 0)",
        ),
    ];
    for (keys, own) in borders {
        let page = page(&keys);
        assert_eq!(sheet(&page, "before"), own);
        assert_eq!(page.rule(".it::after"), "");
    }
    let dashes = border(&json!(2), "inside");
    let mut dashes = dashes["stroke"].clone();
    dashes["dash"] = json!([6, 4]);
    assert_eq!(
        page(&json!({"stroke": dashes})).notes,
        ["Browsers choose for themselves how long dashes are"]
    );
    dashes["paint"] = ink();
    assert_eq!(
        page(&json!({"stroke": dashes})).notes,
        ["A border can't have both dashes and a gradient on a page"]
    );
}

#[test]
fn borders_lie_over_each_other_like_in_the_design() {
    let dashed = |color: &str| json!({"paint": color, "width": 2, "dash": [2, 2]});
    let two = page(&json!({"stroke": [dashed("#111111"), dashed("#222222")]}));
    assert_eq!(
        sheet(&two, "before"),
        "inset: 0; border: 2px dashed #111111"
    );
    assert_eq!(sheet(&two, "after"), "inset: 0; border: 2px dashed #222222");
    let all = [dashed("#111111"), dashed("#222222"), dashed("#333333")];
    let three = page(&json!({"stroke": all}));
    assert_eq!(
        sheet(&three, "before"),
        "inset: 0; border: 2px dashed #222222"
    );
    assert_eq!(
        sheet(&three, "after"),
        "inset: 0; border: 2px dashed #333333"
    );
    assert_eq!(
        three.notes[1],
        "\"It\" has more borders than a page can show"
    );
}

#[test]
fn a_border_stays_over_what_is_clipped() {
    let clipped = |radius: u8, child: [u8; 4], paint: &str| {
        let [x, y, w, h] = child;
        let child = json!({"type": "rect", "x": x, "y": y, "w": w, "h": h, "fill": paint});
        page(
            &json!({"type": "frame", "clip": true, "radius": radius, "stroke": "#111111",
            "children": [child]}),
        )
    };
    let own = "inset: 0; border-radius: inherit; box-shadow: inset 0 0 0 1px #111111";
    let is_over = |page: &Site| sheet(page, "after") == own;
    assert!(is_over(&clipped(0, [0, 0, 80, 40], "#FF0000")));
    // Something that doesn't reach the edge can't hide it.
    assert!(!is_over(&clipped(0, [1, 1, 78, 38], "#FF0000")));
    // It can in a round corner, unless there is nothing to see of it.
    assert!(is_over(&clipped(20, [1, 1, 78, 38], "#FF0000")));
    assert!(!is_over(&clipped(20, [7, 7, 66, 26], "#FF0000")));
    let bare = page(
        &json!({"type": "frame", "clip": true, "radius": 20, "stroke": "#111111",
        "children": [{"type": "rect", "x": 1, "y": 1, "w": 78, "h": 38}]}),
    );
    assert!(!is_over(&bare));
    let dashed = page(&json!({"type": "frame", "clip": true,
        "stroke": {"paint": "#111111", "width": 2, "dash": [2, 2]},
        "children": [{"type": "rect", "w": 80, "h": 40, "fill": "#FF0000"}]}));
    assert_eq!(
        sheet(&dashed, "after"),
        "inset: 0; border: 2px dashed #111111"
    );
}

#[test]
fn shadows_fall_like_in_the_design() {
    let falls = |keys: Json| {
        let mut shadow =
            json!({"effect": "shadow", "x": 0, "y": 4, "blur": 12, "color": "#00000040"});
        for (key, value) in keys.as_object().unwrap() {
            shadow[key] = value.clone();
        }
        shadow
    };
    let small = falls(json!({"y": 1, "blur": 2, "color": "#FF0000"}));
    let with = |keys: Json, effects: Json| {
        let mut keys = keys;
        keys["effects"] = effects;
        said(&keys)
    };
    let white = json!({"fill": "#FFFFFF"});
    let shadows = [
        (
            white.clone(),
            json!([falls(json!({}))]),
            "0 4px 12px #00000040",
        ),
        (
            white.clone(),
            json!([falls(json!({"spread": 2}))]),
            "0 4px 12px 2px #00000040",
        ),
        (
            white.clone(),
            json!([falls(json!({"inner": true}))]),
            "inset 0 4px 12px #00000040",
        ),
        // The last one lies on top, and in a style sheet that comes first.
        (
            white.clone(),
            json!([falls(json!({})), small]),
            "0 1px 2px #FF0000, 0 4px 12px #00000040",
        ),
        // It falls from the border as well.
        (
            json!({"fill": "#FFFFFF", "stroke": {"paint": "#111111", "width": 3, "align": "outside"}}),
            json!([falls(json!({}))]),
            "0 0 0 3px #111111, 0 4px 12px 3px #00000040",
        ),
    ];
    for (keys, effects, shadow) in shadows {
        assert_eq!(
            with(keys, effects),
            format!("background: #FFFFFF; box-shadow: {shadow}")
        );
    }
    let clear = json!([falls(json!({"color": "#00000000"}))]);
    assert_eq!(with(white, clear), "background: #FFFFFF");
    // Without a fill it falls from what is in the frame.
    let bare =
        json!({"type": "frame", "children": [{"type": "rect", "w": 9, "h": 9, "fill": "#FF0000"}]});
    assert_eq!(
        with(bare, json!([falls(json!({})), small])),
        "filter: drop-shadow(0 1px 1px #FF0000) drop-shadow(0 4px 6px #00000040)"
    );
}

#[test]
fn layers_can_be_soft_and_let_things_through() {
    let blur = |radius: u8| json!({"effect": "blur", "radius": radius});
    assert_eq!(said(&json!({"effects": [blur(4)]})), "filter: blur(4px)");
    assert_eq!(
        said(&json!({"effects": [blur(3), blur(4)]})),
        "filter: blur(5px)"
    );
    let shadow = json!({"effect": "shadow", "x": 0, "y": 2, "blur": 2, "color": "#000000"});
    let bare = json!({"type": "frame", "effects": [shadow, blur(4)], "children": [
        {"type": "rect", "w": 9, "h": 9, "fill": "#FF0000"}]});
    assert_eq!(
        said(&bare),
        "filter: drop-shadow(0 2px 1px #000000) blur(4px)"
    );
    assert_eq!(said(&json!({"opacity": 0.5})), "opacity: 0.5");
    assert_eq!(
        said(&json!({"blend": "multiply"})),
        "mix-blend-mode: multiply"
    );
    assert_eq!(
        said(&json!({"blend": "linear-dodge"})),
        "mix-blend-mode: plus-lighter"
    );
    let burnt = page(&json!({"blend": "linear-burn"}));
    assert_eq!(burnt.rule(".it"), PLACE);
    assert_eq!(
        burnt.notes,
        ["Pages can't mix the way \"It\" does, so it lies plainly over what is behind it"]
    );
}

#[test]
fn some_layers_change_what_is_behind_them() {
    let behind = "-webkit-backdrop-filter: blur(10px); backdrop-filter: blur(10px)";
    let blur = json!({"fill": "#FFFFFF80", "effects": [{"effect": "backdrop-blur", "radius": 10}]});
    assert_eq!(said(&blur), format!("background: #FFFFFF80; {behind}"));
    let glass = page(&json!({"effects": [{"effect": "glass", "blur": 10, "tint": "#FFFFFF33"}]}));
    assert_eq!(
        glass.rule(".it"),
        format!("{PLACE}; background: #FFFFFF33; {behind}")
    );
    assert_eq!(
        glass.notes,
        ["Glass bends what is behind it. A page can only blur that"]
    );
    let clear = page(&json!({"effects": [{"effect": "glass", "blur": 0, "tint": "#FFFFFF00"}]}));
    assert_eq!(clear.rule(".it"), PLACE);
    let mixed = json!([{"paint": "solid", "color": "#FF0000", "blend": "multiply"}]);
    let own = "background: #FF0000; mix-blend-mode: multiply";
    assert_eq!(said(&json!({"fill": mixed})), own);
    let held = page(
        &json!({"type": "frame", "fill": mixed, "children": [{"type": "rect", "w": 9, "h": 9}]}),
    );
    assert_eq!(held.rule(".it"), format!("{PLACE}; background: #FF0000"));
    assert_eq!(
        held.notes,
        ["How the fill of \"It\" mixes with what is behind it is left out"]
    );
}

#[test]
fn a_shader_over_a_layer_is_left_out() {
    use zoba_file::Asset;
    let source = "half4 main(float2 at) { return half4(1.0); }";
    let shader = Asset::text("Grain.sksl", "x-shader/x-fragment", source);
    let effect = json!({"effect": "shader", "asset": shader.id.to_string()});
    let layer = json!({"id": "grain001", "type": "rect", "w": 80, "h": 40, "effects": [effect]});
    let page = Site::with(&[shader], &[home(&json!({}), &[layer])]);
    assert_eq!(
        page.notes,
        ["The shader over the rect `grain001` is left out"]
    );
}

#[test]
fn paint_can_follow_variables() {
    let vars = json!({"line": "#DDDDDD", "thin": 2, "r": 6, "o": 0.4, "x": 1, "y": 2, "b": 3,
        "s": 4, "shade": "#00000033"});
    let said = |keys: Json| {
        let mut own = json!({"type": "rect", "name": "It", "w": 80, "h": 40, "fill": "#FFFFFF"});
        for (key, value) in keys.as_object().unwrap() {
            own[key] = value.clone();
        }
        let doc = themed(&json!({}), &vars, &[home(&json!({}), &[own])]);
        let said = Site::new(&look_at(&doc), Kind::Html).rule(".it");
        said.strip_prefix(&format!("{PLACE}; background: #FFFFFF; "))
            .unwrap()
            .to_owned()
    };
    assert_eq!(
        said(json!({"stroke": {"paint": "$line", "width": "$thin"}})),
        "box-shadow: inset 0 0 0 var(--thin) var(--line)"
    );
    let half = "calc(var(--thin) * 0.5) var(--line)";
    assert_eq!(
        said(json!({"stroke": {"paint": "$line", "width": "$thin", "align": "center"}})),
        format!("box-shadow: inset 0 0 0 {half}, 0 0 0 {half}")
    );
    assert_eq!(
        said(
            json!({"stroke": {"paint": "$line", "width": ["$thin", 0, 0, 0], "align": "outside"}})
        ),
        "box-shadow: 0 calc(var(--thin) * -1) 0 var(--line)"
    );
    assert_eq!(
        said(json!({"radius": ["$r", 8, "$r", 0]})),
        "border-radius: var(--r) 8px var(--r) 0"
    );
    assert_eq!(said(json!({"opacity": "$o"})), "opacity: var(--o)");
    let shadow = json!({"effect": "shadow", "x": "$x", "y": "$y", "blur": "$b", "spread": "$s",
        "color": "$shade"});
    assert_eq!(
        said(json!({"effects": [shadow]})),
        "box-shadow: var(--x) var(--y) var(--b) var(--s) var(--shade)"
    );
}

#[test]
fn lengths_can_be_halved_and_turned_round() {
    let round = [
        ("0", "0"),
        ("4px", "-4px"),
        ("-4px", "4px"),
        ("var(--a)", "calc(var(--a) * -1)"),
    ];
    for (length, other) in round {
        assert_eq!(minus(length), other);
    }
    assert_eq!(times("4px", 0.5), "2px");
    assert_eq!(times("var(--a)", 1.0), "var(--a)");
    assert_eq!(times("var(--a)", 0.5), "calc(var(--a) * 0.5)");
}

#[test]
fn masks_cut_what_is_beside_them() {
    let rect = |x: f64, y: f64, w: f64, h: f64| Rect::new(x, y, w, h);
    let (mask, box_) = (rect(10.0, 10.0, 50.0, 50.0), rect(0.0, 0.0, 200.0, 100.0));
    assert_eq!(cut(&mask, [0.0; 4], &box_), "inset(10px 140px 40px 10px)");
    assert_eq!(
        cut(&mask, [8.0; 4], &box_),
        "inset(10px 140px 40px 10px round 8px)"
    );
    assert_eq!(cut_round(&mask, &box_), "ellipse(12.5% 25% at 17.5% 35%)");
    let flat = rect(0.0, 0.0, 200.0, 0.0);
    assert_eq!(cut_round(&mask, &flat), "ellipse(12.5% 25px at 17.5% 35px)");
}
