//
//  Zoba
//  shape_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for photos, icons, lines, drawings, web pages and masks.

use serde_json::{Value as Json, json};
use zoba_doc::{Document, testing::design};
use zoba_file::Asset;

use super::*;
use crate::{
    Kind,
    testing::{Site, home, look_at, red, themed},
};

const AT: &str = "position: absolute; top: 0; left: 0";

fn layer(keys: &Json) -> Json {
    let mut own = json!({"id": "it000001", "type": "rect", "name": "It", "w": 80, "h": 40});
    for (key, value) in keys.as_object().unwrap() {
        own[key] = value.clone();
    }
    own
}

/// A page with a layer in a frame that has something else in it, so that the
/// frame isn't a drawing itself.
fn page(keys: &Json) -> Site {
    pictured(&[], keys)
}

fn pictured(assets: &[Asset], keys: &Json) -> Site {
    let words = json!({"type": "text", "text": "Hi"});
    Site::with(assets, &[home(&json!({}), &[layer(keys), words])])
}

/// What is between the ends of the element for the layer.
fn drawing(page: &Site) -> Vec<&str> {
    let lines = page.text.lines().map(str::trim);
    let lines = lines.skip_while(|line| !line.starts_with("<svg"));
    lines.skip(1).take_while(|line| *line != "</svg>").collect()
}

fn photo(keys: &Json) -> (Site, String) {
    let red = red();
    let name = red.id.to_string();
    let mut own = json!({"fill": {"paint": "image", "asset": name, "fit": "cover"}});
    for (key, value) in keys.as_object().unwrap() {
        own[key] = value.clone();
    }
    (pictured(&[red], &own), format!("assets/{name}.png"))
}

#[test]
fn a_picture_by_itself_is_a_picture() {
    let (page, url) = photo(&json!({}));
    assert_eq!(
        page.line("<img"),
        format!("<img class=\"it\" src=\"{url}\" alt=\"It\">")
    );
    assert_eq!(
        page.rule(".it"),
        format!("{AT}; width: 80px; height: 40px; object-fit: cover")
    );
    let said = |keys: &Json| {
        let (page, _) = photo(keys);
        let rule = page.rule(".it");
        let start = format!("{AT}; width: 80px; height: 40px; object-fit: cover; ");
        rule.strip_prefix(&*start).unwrap().to_owned()
    };
    // A shadow on the inside would be under the picture.
    let ring = json!({"radius": 8, "stroke": {"paint": "#111111", "width": 2}});
    assert_eq!(
        said(&ring),
        "border-radius: 8px; outline: 2px solid #111111; outline-offset: -2px"
    );
    let out = json!({"stroke": {"paint": "#111111", "width": 2, "align": "outside"}});
    assert_eq!(said(&out), "outline: 2px solid #111111");
    let shadow =
        json!({"effects": [{"effect": "shadow", "x": 0, "y": 2, "blur": 4, "color": "#000000"}]});
    assert_eq!(said(&shadow), "box-shadow: 0 2px 4px #000000");
    assert_eq!(said(&json!({"type": "ellipse"})), "border-radius: 50%");
    let (page, _) = photo(&json!({"w": 400}));
    assert!(page.rule(".it").contains("width: 400px; max-width: none; "));
}

#[test]
fn pictures_fit_like_in_the_design() {
    let name = red().id.to_string();
    let fills = |fills: Json| {
        let page = pictured(&[red()], &json!({"fill": fills}));
        let rule = page.rule(".it");
        let start = format!("{AT}; width: 80px; height: 40px");
        let said = rule.strip_prefix(&*start).unwrap().trim_start_matches("; ");
        (page.text.contains("<img"), said.to_owned())
    };
    let image = |fit: &str| json!({"paint": "image", "asset": name, "fit": fit});
    assert_eq!(
        fills(image("contain")),
        (true, "object-fit: contain".to_owned())
    );
    assert_eq!(fills(image("stretch")), (true, String::new()));
    let over = "object-fit: contain; background: #EEEEEE".to_owned();
    assert_eq!(fills(json!(["#EEEEEE", image("contain")])), (true, over));
    // Anything else is only a part of a background.
    let tiled = format!("background: url(\"assets/{name}.png\")");
    assert_eq!(fills(image("tile")), (false, tiled));
    assert!(!fills(json!([image("cover"), "#00000080"])).0);
    let mut half = image("cover");
    half["opacity"] = json!(0.5);
    assert!(!fills(json!([half])).0);
}

#[test]
fn a_picture_that_fills_is_told_so() {
    let red = red();
    let photo = json!({"type": "rect", "name": "It", "w": "fill", "h": "fill",
        "fill": {"paint": "image", "asset": red.id.to_string(), "fit": "cover"}});
    let grid = home(
        &json!({"layout": "grid", "columns": 2}),
        std::slice::from_ref(&photo),
    );
    let page = Site::with(std::slice::from_ref(&red), &[grid]);
    assert_eq!(
        page.rule(".it"),
        "width: 100%; height: 100%; object-fit: cover"
    );
    let free = home(&json!({}), std::slice::from_ref(&photo));
    let page = Site::with(std::slice::from_ref(&red), &[free]);
    let said = "position: absolute; top: 0; left: 0; width: 100%; height: 100%; object-fit: cover";
    assert_eq!(page.rule(".it"), said);
    let mut alone = photo;
    (alone["w"], alone["h"], alone["name"]) = (json!(80), json!(40), json!(null));
    let page = Site::with(&[red], &[alone]);
    assert!(page.line("<img").contains(" alt=\"\""));
    assert!(page.rule(".screen-image").contains("max-width: none"));
}

#[test]
fn icons_are_the_paths_of_their_collection() {
    let icon = |pack: &str, name: &str| {
        page(
            &json!({"type": "icon", "pack": pack, "icon": name, "w": 24, "h": 24, "fill": "#FF0000"}),
        )
    };
    let lucide = icon("lucide", "chevron-left");
    assert_eq!(
        lucide.line("<svg"),
        "<svg class=\"it\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" \
         stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" \
         aria-hidden=\"true\" data-icon=\"lucide:chevron-left\">"
    );
    assert_eq!(drawing(&lucide), ["<path d=\"m15 18-6-6 6-6\"/>"]);
    assert_eq!(
        lucide.rule(".it"),
        format!("{AT}; width: 24px; height: 24px; color: #FF0000")
    );
    let two = icon("phosphor", "heart-duotone");
    assert!(
        two.line("<svg")
            .contains(" viewBox=\"0 0 256 256\" fill=\"currentColor\" ")
    );
    let faint: Vec<bool> = drawing(&two)
        .iter()
        .map(|line| line.contains("opacity=\"0.2\""))
        .collect();
    assert_eq!(faint, [true, false]);
}

#[test]
fn an_icon_that_is_not_there_leaves_its_room() {
    let icon = json!({"type": "icon", "name": "It", "icon": "no-such-icon", "w": 24, "h": 24});
    let row = Site::of(&[home(&json!({"layout": "row"}), std::slice::from_ref(&icon))]);
    assert_eq!(row.line("it"), "<div class=\"it\"></div>");
    assert_eq!(row.notes, ["There is no icon called `no-such-icon`"]);
    let free = Site::of(&[home(&json!({}), &[icon])]);
    assert!(!free.text.contains("class=\"it\""));
}

#[test]
fn an_icon_with_more_to_it_is_a_drawing() {
    let icon = |keys: Json| {
        let mut own = json!({"type": "icon", "icon": "plus", "w": 24, "h": 24});
        for (key, value) in keys.as_object().unwrap() {
            own[key] = value.clone();
        }
        page(&own)
    };
    let shadow = json!({"effect": "shadow", "x": 0, "y": 1, "blur": 2, "color": "#00000040"});
    let own = icon(json!({"effects": [shadow]}));
    assert!(
        own.rule(".it")
            .ends_with("filter: drop-shadow(0 1px 1px #00000040)")
    );
    let fade = json!({"paint": "linear", "from": [0, 0], "to": [1, 1],
        "stops": [["#FF0000", 0], ["#0000FF", 1]]});
    let own = icon(json!({"fill": fade}));
    assert!(!own.text.contains("data-icon"));
    assert_eq!(
        drawing(&own)[1],
        "<linearGradient id=\"fill1-it000001\" gradientUnits=\"userSpaceOnUse\" x1=\"0\" y1=\"0\" x2=\"24\" y2=\"24\">"
    );
}

#[test]
fn a_straight_line_is_a_thin_box() {
    let line = |d: &str, keys: Json| {
        let mut own = json!({"type": "path", "d": d, "x": 10, "y": 20, "w": null, "h": null,
            "stroke": {"paint": "#111111", "width": 1, "align": "center"}});
        for (key, value) in keys.as_object().unwrap() {
            own[key] = value.clone();
        }
        page(&own).rule(".it")
    };
    let at = "position: absolute; top: 20px; left: 10px";
    assert_eq!(
        line("M0 0 H100", json!({})),
        format!("{at}; width: 100px; height: 1px; margin: -0.5px 0; background: #111111")
    );
    assert_eq!(
        line("M0 0 V50", json!({})),
        format!("{at}; width: 1px; height: 50px; margin: 0 -0.5px; background: #111111")
    );
    // In the middle it is moved by half its size anyway.
    assert_eq!(
        line(
            "M0 0 H100",
            json!({"x": 0, "y": 0, "pin": ["center", "middle"]})
        ),
        "position: absolute; top: 50%; left: 50%; width: 100px; height: 1px; background: #111111; \
         translate: -50% -50%"
    );
    let round =
        json!({"stroke": {"paint": "#111111", "width": 2, "align": "center", "cap": "round"}});
    assert!(!line("M0 0 H100", round).contains("background"));
}

#[test]
fn other_shapes_are_drawn() {
    let shapes = [
        (
            json!({"type": "polygon", "sides": 3, "w": 40, "h": 40}),
            "<path d=\"M20 0L37.321 30H2.679Z\" fill=\"#F00\"/>",
        ),
        (
            json!({"type": "ellipse", "arc": [0, 90], "w": 40, "h": 40}),
            "<path d=\"M20 20H40C40 31.046 31.046 40 20 40Z\" fill=\"#F00\"/>",
        ),
        (
            json!({"type": "path", "d": "M0 0 C10 20 30 20 40 0", "w": null, "h": null}),
            "<path d=\"M0 0C10 20 30 20 40 0\" fill=\"#F00\"/>",
        ),
        (
            json!({"type": "group", "combine": "subtract", "w": null, "h": null, "children": [
            {"type": "rect", "w": 40, "h": 40}, {"type": "rect", "x": 10, "y": 10, "w": 20, "h": 20}]}),
            "<path d=\"M0 0V40H40V0H0ZM10 10V30H30V10H10Z\" fill-rule=\"evenodd\" fill=\"#F00\"/>",
        ),
    ];
    for (mut keys, path) in shapes {
        keys["fill"] = json!("#FF0000");
        let page = page(&keys);
        assert_eq!(drawing(&page), [path]);
        assert!(
            page.line("<svg")
                .ends_with(" fill=\"none\" aria-hidden=\"true\">")
        );
        assert!(!page.rule(".it").contains("overflow"));
    }
}

#[test]
fn a_drawing_has_room_for_what_sticks_out() {
    let wave = json!({"type": "path", "d": "M0 0 C10 20 30 20 40 0", "w": null, "h": null,
        "stroke": {"paint": "#FF0000", "width": 2, "align": "center"}});
    assert!(page(&wave).rule(".it").ends_with("; overflow: visible"));
    // One without a height wouldn't be shown at all.
    let dashes = json!({"type": "path", "d": "M0 0 H40", "w": null, "h": null,
        "stroke": {"paint": "#FF0000", "width": 2, "align": "center", "dash": [4, 4]}});
    let page = page(&dashes);
    assert_eq!(
        page.rule(".it"),
        format!("{AT}; width: 40px; height: 1px; overflow: visible")
    );
    assert!(page.line("<svg").contains("viewBox=\"0 0 40 1\""));
}

#[test]
fn shapes_that_belong_together_are_one_drawing() {
    let wave = json!({"type": "path", "x": 20, "d": "M0 0 C10 20 30 20 40 0", "fill": "#0000FF"});
    let square = json!({"type": "rect", "w": 20, "h": 20, "fill": "#FF0000"});
    let logo = |children: &[Json]| {
        page(&json!({"type": "group", "w": null, "h": null, "children": children}))
    };
    let both = logo(&[square.clone(), wave.clone()]);
    assert_eq!(
        drawing(&both),
        [
            "<g>",
            "<rect width=\"20\" height=\"20\" fill=\"#F00\"/>",
            "<path d=\"M0 0C10 20 30 20 40 0\" fill=\"#00F\" transform=\"translate(20 0)\"/>",
            "</g>"
        ]
    );
    // Boxes alone are boxes, and words stay words.
    assert!(
        !logo(&[square.clone(), square.clone()])
            .text
            .contains("<svg")
    );
    let words = json!({"type": "text", "text": "Zoba"});
    let mixed = logo(&[square, wave, words]);
    assert!(mixed.text.contains("<svg") && mixed.text.contains(">Zoba</p>"));
}

#[test]
fn drawings_can_follow_variables() {
    let said = |keys: Json| {
        let words = json!({"type": "text", "text": "Hi"});
        let layers = [home(&json!({}), &[layer(&keys), words])];
        let vars = json!({"ink": "#17231F", "line": "#17231F"});
        let page = Site::new(&look_at(&themed(&json!({}), &vars, &layers)), Kind::Html);
        (drawing(&page).join("\n"), page.rule(":root"))
    };
    let fade = json!({"paint": "linear", "from": [0, 0], "to": [1, 1],
        "stops": [["$ink", 0], ["#FFFFFF", 1]]});
    let (own, vars) = said(json!({"type": "polygon", "sides": 3, "fill": fade,
        "stroke": {"paint": "$line", "width": 2}}));
    assert!(
        own.contains("<stop offset=\"0\" stop-color=\"var(--ink)\"/>"),
        "{own}"
    );
    assert!(
        own.contains(" fill=\"var(--line)\"/>") && !own.contains("#F15E"),
        "{own}"
    );
    assert_eq!(vars, "--ink: #17231F; --line: #17231F");
    let (own, _) = said(json!({"type": "group", "w": null, "h": null, "children": [
        {"type": "rect", "w": 9, "h": 9, "fill": "$ink"},
        {"type": "path", "d": "M0 0 C10 20 30 20 40 0", "fill": "$line"}]}));
    assert!(
        own.contains("height=\"9\" fill=\"var(--ink)\"")
            && own.contains("40 0\" fill=\"var(--line)\"")
    );
    // Pictures in a drawing can't follow anything.
    let mesh = json!({"paint": "mesh", "columns": 2, "rows": 2,
        "colors": ["#FF0000", "#00FF00", "#0000FF", "#FFFF00"]});
    let (own, _) = said(json!({"type": "polygon", "sides": 3, "fill": mesh,
        "stroke": {"paint": "$line", "width": 2}}));
    assert!(own.contains("data:image/png") && own.contains(" fill=\"#17231F\"/>"));
}

#[test]
fn a_script_is_a_picture_of_something() {
    let source = "// @input count: number = 2\nfor (let i = 0; i < zoba.input.count; i++) {\n  \
        zoba.add({ type: 'ellipse', arc: [0, 90], x: i * 20, w: 9, h: 9, fill: '#FF0000' });\n}";
    let script = Asset::text("Dots.js", "text/javascript", source);
    let keys =
        json!({"type": "script", "name": "Spending by week", "asset": script.id.to_string()});
    let page = pictured(&[script], &keys);
    assert!(
        page.line("<svg")
            .contains(" role=\"img\" aria-label=\"Spending by week\">")
    );
}

#[test]
fn a_web_page_is_as_big_as_its_layer_and_its_zoom_say() {
    let web = |keys: Json| {
        let mut own = json!({"type": "web", "url": "https://example.com/?a=1&b=2", "device": "phone",
            "w": 201, "h": 437});
        for (key, value) in keys.as_object().unwrap() {
            own[key] = value.clone();
        }
        page(&own)
    };
    let half = web(json!({"zoom": 0.5}));
    assert_eq!(
        half.line("<iframe"),
        "<iframe class=\"it-frame\" src=\"https://example.com/?a=1&amp;b=2\" title=\"It\" \
         loading=\"lazy\"></iframe>"
    );
    assert_eq!(
        half.rule(".it"),
        format!("{AT}; width: 201px; height: 437px; overflow: hidden")
    );
    assert_eq!(
        half.rule(".it-frame"),
        "display: block; width: 402px; height: 874px; border: 0; scale: 0.5; transform-origin: 0 0"
    );
    let whole = web(json!({"w": 402, "h": 100, "name": null, "scroll": [0, 300]}));
    assert_eq!(
        whole.rule(".home-page-frame"),
        "display: block; width: 402px; height: 100px; border: 0"
    );
    assert!(
        whole
            .line("<iframe")
            .contains(" title=\"https://example.com/?a=1&amp;b=2\" ")
    );
    assert_eq!(
        whole.notes,
        ["the web `it000001` starts at its top on a page"]
    );
    // Nothing may run by itself, and nothing has no size.
    for keys in [json!({"url": "javascript:alert(1)"}), json!({"w": 0})] {
        let page = web(keys);
        assert!(!page.text.contains("iframe"));
        assert_eq!(page.notes, ["\"It\" shows no page"]);
    }
}

#[test]
fn a_mask_cuts_everything_after_it() {
    let mask = |keys: Json, others: &[Json]| {
        let mut own = json!({"type": "rect", "name": "Mask", "x": 10, "y": 10, "w": 50, "h": 50,
            "mask": true, "fill": "#000000"});
        for (key, value) in keys.as_object().unwrap() {
            own[key] = value.clone();
        }
        let words = json!({"type": "text", "name": "Words", "text": "Hi"});
        Site::of(&[home(&json!({}), &[&[words, own], others].concat())])
    };
    let square = json!({"type": "rect", "name": "It", "w": 80, "h": 80, "fill": "#FF0000"});
    let held = "position: absolute; inset: 0; ";
    let masks = [
        (
            json!({"radius": 8}),
            "clip-path: inset(10px 140px 40px 10px round 8px)",
        ),
        (
            json!({"type": "ellipse"}),
            "clip-path: ellipse(12.5% 25% at 17.5% 35%)",
        ),
        (
            json!({"type": "polygon", "sides": 3}),
            "clip-path: path(\"M35 10L56.65 47.5H13.35Z\")",
        ),
        (
            json!({"type": "ellipse", "hole": 0.5, "w": 20, "h": 20}),
            "clip-path: path(evenodd, \"M30 20",
        ),
    ];
    for (keys, said) in masks {
        let page = mask(keys, std::slice::from_ref(&square));
        let rule = page.rule(".home-cut");
        assert!(rule.starts_with(&format!("{held}{said}")), "{rule}");
        assert!(!page.text.contains("class=\"mask\""));
        let after = page.text.split_once("class=\"home-cut\">").unwrap().1;
        assert!(after.trim_start().starts_with("<div class=\"it\"></div>"));
        assert!(!after.contains("<p"));
    }
    // One that lets some light through is a picture of that.
    let fade = json!({"paint": "linear", "from": [0, 0.5], "to": [1, 0.5],
        "stops": [["#000000", 0], ["#00000000", 1]]});
    let page = mask(json!({"fill": fade}), std::slice::from_ref(&square));
    assert_eq!(
        page.rule(".home-cut"),
        format!("{held}mask: url(\"assets/mask.png\") 0 0 / 100% 100% no-repeat")
    );
    assert_eq!(page.pictures.len(), 1);
    // The next one cuts what is left.
    let second = json!({"type": "rect", "x": 20, "y": 20, "w": 50, "h": 50, "mask": true, "fill": "#000000"});
    let page = mask(json!({}), &[square.clone(), second, square]);
    assert_eq!(
        page.rule(".home-cut-2"),
        format!("{held}clip-path: inset(20px 130px 30px 20px)")
    );
    assert_eq!(page.text.matches("class=\"it\"").count(), 2);
}

#[test]
fn what_a_row_places_is_cut_one_by_one() {
    let mask =
        json!({"type": "rect", "w": 50, "h": 50, "mask": true, "fill": "#000000", "place": "free"});
    let boxed = |name: &str, turned: u8| json!({"type": "rect", "name": name, "w": 40, "h": 30, "fill": "#FF0000", "rotate": turned});
    let row = home(
        &json!({"layout": "row", "gap": 4}),
        &[mask.clone(), boxed("A", 0), boxed("B", 0), boxed("C", 10)],
    );
    let page = Site::of(&[row]);
    let own = "width: 40px; height: 30px; background: #FF0000";
    assert_eq!(
        page.rule(".a"),
        format!("{own}; clip-path: inset(0 -10px -20px 0)")
    );
    assert_eq!(
        page.rule(".b"),
        format!("{own}; clip-path: inset(0 34px -20px -44px)")
    );
    assert_eq!(page.notes, ["\"C\" isn't cut by its mask"]);
    let twice = home(
        &json!({"layout": "row"}),
        &[mask.clone(), mask, boxed("A", 0)],
    );
    assert_eq!(Site::of(&[twice]).notes, ["\"A\" isn't cut by its mask"]);
}

#[test]
fn what_is_not_there_is_left_out() {
    let note = json!({"type": "note", "name": "It", "text": "Ask first"});
    let page = Site::of(&[home(&json!({}), &[note])]);
    assert!(!page.text.contains("Ask first"));
    assert_eq!(page.notes, [""; 0]);
    // No edit leaves a use without its component, but a file may have one.
    let card = json!({"id": "card0001", "type": "frame", "name": "Card", "component": true,
        "x": 900, "w": 90, "h": 40});
    let old = json!({"id": "used0001", "type": "use", "name": "Old card", "of": "card0001"});
    let text = zoba_file::write(&design(&[card, home(&json!({}), &[old])]).to_file(|_| true));
    let lost = text.replace("\"of\":\"card0001\"", "\"of\":\"n0ne0001\"");
    assert_ne!(lost, text);
    let doc = Document::from_file(zoba_file::read(&lost).unwrap().file);
    let page = Site::nth(&look_at(&doc), Kind::Html, 1);
    let [note] = &page.notes[..] else {
        panic!("{:?}", page.notes);
    };
    assert!(note.starts_with("\"Old card\" is left out: "), "{note}");
}

#[test]
fn colours_that_stand_for_variables_are_all_different() {
    let mut all = StandIns::default();
    let first = all.add("var(--a)".to_owned());
    assert_eq!(all.add("var(--a)".to_owned()), first);
    let others: Vec<Color> = (0..600).map(|at| all.add(format!("var(--{at})"))).collect();
    let mut known: Vec<String> = others.iter().map(Color::to_string).collect();
    known.push(first.to_string());
    known.sort();
    known.dedup();
    assert_eq!(known.len(), 601);
    let drawing = format!("fill=\"{first}\" stroke=\"{}\"", others[7]);
    assert_eq!(all.undo(drawing), "fill=\"var(--a)\" stroke=\"var(--7)\"");
}

#[test]
fn only_the_inside_of_a_drawing_is_kept() {
    let svg = "<svg viewBox=\"0 0 9 9\">\n  <g>\n    <path/>\n  </g>\n</svg>\n";
    assert_eq!(inside_of(svg), "<g>\n  <path/>\n</g>");
    assert_eq!(inside_of("<svg/>"), "");
    assert_eq!(inside_of(""), "");
}
