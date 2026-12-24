//
//  Zoba
//  svg_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for SVGs. They are read back with another program's reader, and have
//! to look the same as the design.

#![allow(clippy::unwrap_used, reason = "tests may be blunt")]

use resvg::{
    tiny_skia::{Color as Paper, Pixmap, Transform},
    usvg::{Options, Tree},
};
use serde_json::{Value as Json, json};
use zoba_doc::Rect;
use zoba_file::{Asset, Color};

use super::*;
use crate::{
    Shot, Stock,
    testing::{Photo, develop, stage_with},
};

const SIDE: f64 = 100.0;

/// Layers on a square of 100 by 100, as an SVG.
pub(super) fn written(assets: &[Asset], layers: &[Json], letters: Letters) -> String {
    let nodes = stage_with(assets, layers);
    let nodes: Vec<&Node> = nodes.iter().collect();
    let page = Page {
        nodes: &nodes,
        area: Rect::new(0.0, 0.0, SIDE, SIDE),
        background: None,
    };
    Artist::new(&Stock::default())
        .svg(&page, letters, &Look::default())
        .unwrap()
}

fn svg(layers: &[Json]) -> String {
    written(&[], layers, Letters::Outlines)
}

/// What is between the ends of an SVG, without the spaces before each line.
pub(super) fn inside(svg: &str) -> Vec<&str> {
    let lines: Vec<&str> = svg.lines().map(str::trim).collect();
    lines[1..lines.len() - 1].to_vec()
}

/// What another program makes of an SVG, on white, at two pixels to a unit.
pub(super) fn read(svg: &str) -> Photo {
    let tree = Tree::from_str(svg, &Options::default()).unwrap_or_else(|error| {
        panic!("{error}:\n{svg}");
    });
    let mut pixels = Pixmap::new(200, 200).unwrap();
    pixels.fill(Paper::WHITE);
    resvg::render(&tree, Transform::from_scale(2.0, 2.0), &mut pixels.as_mut());
    Photo::new(pixels.take(), 200)
}

/// The design itself, the same way.
pub(super) fn drawn(assets: &[Asset], layers: &[Json]) -> Photo {
    let nodes = stage_with(assets, layers);
    let nodes: Vec<&Node> = nodes.iter().collect();
    let shot = Shot {
        area: Rect::new(0.0, 0.0, SIDE, SIDE),
        scale: 2.0,
        background: Some(Color::WHITE),
    };
    let look = Look {
        snap: false,
        ..Look::default()
    };
    let mut artist = Artist::new(&Stock::default());
    develop(&artist.picture(&nodes, &shot, &look).unwrap())
}

/// How many of every thousand pixels are clearly another colour.
pub(super) fn apart(a: &Photo, b: &Photo) -> usize {
    let places = (0..200).flat_map(|y| (0..200).map(move |x| (x, y)));
    let is_other = |(x, y): &(usize, usize)| {
        let (a, b) = (a.at(*x, *y), b.at(*x, *y));
        a.iter().zip(b).any(|(a, b)| a.abs_diff(b) > 24)
    };
    places.filter(is_other).count() * 1000 / 40_000
}

/// Checks that an SVG looks like the design, give or take the edges.
pub(super) fn looks_right(assets: &[Asset], layers: &[Json]) -> String {
    looks_near(assets, layers, 4)
}

/// The same, when that many of every thousand pixels may be off.
pub(super) fn looks_near(assets: &[Asset], layers: &[Json], most: usize) -> String {
    let svg = written(assets, layers, Letters::Outlines);
    let (read, drawn) = (read(&svg), drawn(assets, layers));
    let apart = apart(&read, &drawn);
    if apart > most {
        let test = std::thread::current().name().unwrap_or("svg").to_owned();
        let test = test.rsplit("::").next().unwrap_or_default().to_owned();
        read.leave(&format!("{test}-read.png"));
        drawn.leave(&format!("{test}-drawn.png"));
    }
    assert!(apart <= most, "{apart} of 1000 pixels are off:\n{svg}");
    svg
}

#[test]
fn a_layer_is_the_simplest_element_that_shows_it() {
    let svg = svg(&[
        json!({"type": "rect", "name": "Card", "x": 10, "y": 20, "w": 30, "h": 40, "fill": "#FF0000"}),
        json!({"type": "rect", "x": 50, "y": 0, "w": 30, "h": 40, "fill": "#12345680", "radius": 8}),
        json!({"type": "ellipse", "x": 50, "y": 50, "w": 20, "h": 20, "fill": "#000"}),
        json!({"type": "ellipse", "x": 50, "y": 50, "w": 40, "h": 20, "fill": "#000", "opacity": 0.5}),
        json!({"type": "rect", "x": 0, "y": 80, "w": 20, "h": 20, "radius": [4, 0, 0, 0], "fill": "#0F0"}),
    ]);
    assert_eq!(
        svg.lines().next().unwrap(),
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100" fill="none">"#
    );
    assert_eq!(
        inside(&svg),
        [
            r##"<rect id="card" x="10" y="20" width="30" height="40" fill="#F00"/>"##,
            r##"<rect x="50" width="30" height="40" rx="8" fill="#123456" fill-opacity="0.502"/>"##,
            r##"<circle cx="60" cy="60" r="10" fill="#000"/>"##,
            r##"<ellipse cx="70" cy="60" rx="20" ry="10" fill="#000" opacity="0.5"/>"##,
            r##"<path d="M0 20V4C0 1.791 1.791 0 4 0H20V20H0Z" fill="#0F0" transform="translate(0 80)"/>"##,
        ]
    );
}

#[test]
fn layers_that_show_nothing_are_left_out() {
    let svg = svg(&[
        json!({"type": "rect", "w": 10, "h": 10}),
        json!({"type": "rect", "w": 10, "h": 10, "fill": "#0000"}),
        json!({"type": "rect", "w": 10, "h": 10, "fill": "#000", "opacity": 0}),
        json!({"type": "frame", "w": 10, "h": 10}),
        json!({"type": "rect", "w": 10, "h": 10, "effects": [{"effect": "shadow", "blur": 4}]}),
    ]);
    assert_eq!(svg.lines().count(), 1);
    assert!(svg.ends_with("fill=\"none\"/>\n"));
}

#[test]
fn a_page_needs_a_size() {
    let page = Page {
        nodes: &[],
        area: Rect::new(0.0, 0.0, 10.0, 0.0),
        background: None,
    };
    let mut artist = Artist::new(&Stock::default());
    let none = artist.svg(&page, Letters::Outlines, &Look::default());
    assert_eq!(none.unwrap_err(), CantExport::Empty);
    let page = Page {
        nodes: &[],
        area: Rect::new(5.0, 5.0, 10.0, 10.0),
        background: Some(Color::rgb(0x11, 0x22, 0x33)),
    };
    let svg = artist
        .svg(&page, Letters::Outlines, &Look::default())
        .unwrap();
    assert_eq!(
        inside(&svg),
        [r##"<rect width="10" height="10" fill="#123"/>"##]
    );
}

#[test]
fn layers_keep_their_places_turned_and_mirrored() {
    let part = json!({"type": "rect", "w": 10, "h": 4, "x": 2, "y": 3, "fill": "#F00"});
    let frame = |x: i32, y: i32, more: Json| {
        let mut own = json!({"type": "frame", "x": x, "y": y, "w": 30, "h": 30, "fill": "#DDD",
            "children": [part]});
        own.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        own
    };
    let svg = looks_right(
        &[],
        &[
            frame(10, 10, json!({"rotate": 30})),
            frame(60, 10, json!({"flip": "x"})),
            frame(10, 60, json!({"flip": "y", "rotate": 10})),
            frame(60, 60, json!({"flip": "xy", "name": "Both"})),
        ],
    );
    let groups: Vec<&str> = inside(&svg)
        .into_iter()
        .filter(|line| line.starts_with("<g"))
        .collect();
    assert_eq!(
        groups,
        [
            r#"<g transform="translate(10 10) rotate(30 15 15)">"#,
            r#"<g transform="translate(60 10) translate(30 0) scale(-1 1)">"#,
            r#"<g transform="translate(10 60) rotate(10 15 15) translate(0 30) scale(1 -1)">"#,
            r#"<g id="both" transform="translate(60 60) translate(30 30) scale(-1 -1)">"#,
        ]
    );
}

#[test]
fn borders_are_lines_where_that_looks_the_same() {
    let rect = |x: i32, y: i32, stroke: Json, radius: Json| json!({"type": "rect", "x": x, "y": y, "w": 24, "h": 24, "radius": radius, "stroke": stroke});
    let blue = |width: Json, align: &str| json!({"paint": "#00F", "width": width, "align": align});
    let svg = looks_right(
        &[],
        &[
            rect(5, 5, blue(json!(2), "inside"), json!(0)),
            rect(38, 5, blue(json!(2), "center"), json!(6)),
            rect(70, 5, blue(json!(3), "outside"), json!(6)),
            // The rest have no line that looks the same.
            rect(5, 38, blue(json!([1, 2, 3, 4]), "inside"), json!(0)),
            rect(38, 38, blue(json!(4), "inside"), json!(1)),
            rect(70, 38, blue(json!(2), "inside"), json!([8, 0, 8, 0])),
            json!({"type": "ellipse", "x": 5, "y": 70, "w": 24, "h": 24, "stroke": blue(json!(3), "inside")}),
            json!({"type": "ellipse", "x": 38, "y": 70, "w": 24, "h": 12, "stroke": blue(json!(3), "inside")}),
            json!({"type": "rect", "x": 70, "y": 70, "w": 24, "h": 24,
                "stroke": {"paint": "#00F", "width": 2, "dash": [4, 2]}}),
        ],
    );
    let lines = inside(&svg);
    assert_eq!(
        lines[..3],
        [
            r##"<rect x="6" y="6" width="22" height="22" stroke-width="2" stroke="#00F"/>"##,
            r##"<rect x="38" y="5" width="24" height="24" rx="6" stroke-width="2" stroke="#00F"/>"##,
            r##"<rect x="68.5" y="3.5" width="27" height="27" rx="7.5" stroke-width="3" stroke="#00F"/>"##,
        ]
    );
    for line in &lines[3..6] {
        assert!(line.starts_with("<path "), "{line}");
        assert!(
            line.contains("fill-rule=\"evenodd\" fill=\"#00F\""),
            "{line}"
        );
    }
    assert_eq!(
        lines[6],
        r##"<circle cx="17" cy="82" r="10.5" stroke-width="3" stroke="#00F"/>"##
    );
    assert!(
        lines[7].starts_with("<path "),
        "a ring that isn't as thick all round"
    );
    assert!(
        lines[8].starts_with("<path "),
        "dashes that start at its corners"
    );
}

#[test]
fn a_ring_is_a_circle_with_dashes() {
    let ring = |x: i32, y: i32, stroke: Json| json!({"type": "ellipse", "x": x, "y": y, "w": 40, "h": 40, "stroke": stroke});
    let svg = looks_right(
        &[],
        &[
            ring(
                5,
                5,
                json!({"paint": "#00F", "width": 6, "align": "inside", "cap": "round",
                "dash": [60, 1000]}),
            ),
            ring(
                55,
                5,
                json!({"paint": "#00F", "width": 2, "align": "center", "dash": [4, 3]}),
            ),
            json!({"type": "ellipse", "x": 5, "y": 60, "w": 40, "h": 20,
                "stroke": {"paint": "#00F", "width": 4, "align": "center"}}),
        ],
    );
    let lines = inside(&svg);
    assert_eq!(
        lines[0],
        r##"<circle cx="25" cy="25" r="17" stroke-width="6" stroke-linecap="round" stroke-dasharray="60 1000" stroke="#00F"/>"##
    );
    assert!(
        lines[1]
            .starts_with(r#"<circle cx="75" cy="25" r="20" stroke-width="2" stroke-dasharray=""#),
        "{}",
        lines[1]
    );
    assert_eq!(
        lines[2],
        r##"<ellipse cx="25" cy="70" rx="20" ry="10" stroke-width="4" stroke="#00F"/>"##
    );
}

#[test]
fn a_drawn_line_keeps_its_line() {
    let svg = looks_right(
        &[],
        &[
            json!({"type": "path", "x": 10, "y": 10, "w": 80, "h": 30, "d": "M0 30 L40 0 L80 30",
                "stroke": {"paint": "#A0A", "width": 4, "align": "center", "cap": "round", "join": "round"}}),
            json!({"type": "path", "x": 10, "y": 50, "w": 30, "h": 30, "d": "M0 0H30V30H0Z", "fill": "#FD0",
                "stroke": {"paint": "#000", "width": 2, "align": "center", "join": "bevel", "dash": [6, 3]}}),
            json!({"type": "path", "x": 55, "y": 50, "w": 30, "h": 30, "d": "M0 0H30V30H0Z",
                "stroke": {"paint": "#000", "width": 4, "align": "outside", "cap": "square"}}),
        ],
    );
    let lines = inside(&svg);
    assert_eq!(
        lines[0],
        r##"<path d="M0 30L40 0L80 30" stroke-width="4" stroke-linecap="round" stroke-linejoin="round" stroke="#A0A" transform="translate(10 10)"/>"##
    );
    // One element has both the fill and the line.
    assert_eq!(lines[1], r#"<g transform="translate(10 50)">"#);
    assert!(
        lines[2].starts_with(r##"<path d="M0 0H30V30H0Z" fill="#FD0" stroke-width="2" stroke-linejoin="bevel" stroke-dasharray=""##),
        "{}",
        lines[2]
    );
    assert_eq!(lines[3], "</g>");
    assert!(!lines[4].contains("stroke"), "{}", lines[4]);
}

#[test]
fn shadows_look_the_same() {
    let shadow = |more: Json| {
        let mut own = json!({"effect": "shadow", "x": 2, "y": 4, "blur": 8, "color": "#000000A0"});
        own.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        own
    };
    let svg = looks_right(
        &[],
        &[
            json!({"type": "rect", "x": 10, "y": 10, "w": 25, "h": 25, "radius": 6, "fill": "#FFF",
                "effects": [shadow(json!({})), shadow(json!({"spread": 2, "color": "#FF000060"}))]}),
            // It can be seen through, but its own shadow can't be seen in it.
            json!({"type": "ellipse", "x": 60, "y": 10, "w": 25, "h": 25, "fill": "#0000FF40",
                "effects": [shadow(json!({}))]}),
            json!({"type": "rect", "x": 10, "y": 60, "w": 30, "h": 30, "radius": 8, "fill": "#EEE",
                "effects": [shadow(json!({"inner": true, "spread": 1}))]}),
            // Only a border, so the shadow follows what is drawn.
            json!({"type": "rect", "x": 60, "y": 60, "w": 25, "h": 25, "stroke": {"paint": "#090", "width": 4},
                "effects": [shadow(json!({"spread": 1})), shadow(json!({"x": -4, "blur": 0, "spread": -1}))]}),
        ],
    );
    assert_eq!(svg.matches("<use href=\"#body1-").count(), 2);
    assert_eq!(svg.matches("operator=\"dilate\"").count(), 1);
    assert_eq!(svg.matches("operator=\"erode\"").count(), 1);
}

#[test]
fn a_blurred_layer_is_blurred_as_a_whole() {
    let svg = looks_right(
        &[],
        &[
            json!({"type": "frame", "name": "Soft", "x": 20, "y": 20, "w": 40, "h": 40, "fill": "#F00",
            "opacity": 0.8, "effects": [{"effect": "blur", "radius": 3}, {"effect": "blur", "radius": 4}],
            "children": [{"type": "rect", "w": 20, "h": 20, "fill": "#00F"}]}),
        ],
    );
    assert!(svg.contains(r#"<feGaussianBlur stdDeviation="5"/>"#));
    assert!(svg.contains(
        r#"<g id="soft" transform="translate(20 20)" opacity="0.8" filter="url(#filter1-"#
    ));
}

#[test]
fn what_sticks_out_of_a_layer_that_clips_is_cut() {
    let child = |x: i32| json!({"type": "rect", "x": x, "y": 5, "w": 20, "h": 20, "fill": "#F00"});
    let frame = |x: i32, y: i32, child: Json| {
        json!({"type": "frame", "x": x, "y": y, "w": 40, "h": 40, "radius": 12, "fill": "#DDD", "clip": true,
            "stroke": {"paint": "#000", "width": 2}, "children": [child]})
    };
    let mut mixing = child(-5);
    mixing["blend"] = json!("multiply");
    let svg = looks_right(
        &[],
        &[
            frame(5, 5, child(30)),
            // Nothing has to be cut here.
            frame(55, 5, child(10)),
            frame(5, 55, mixing),
        ],
    );
    assert_eq!(svg.matches("<g clip-path=").count(), 2);
    assert_eq!(svg.matches("<clipPath").count(), 1, "both cut the same way");
    // What mixes needs what it mixes with beside it.
    let last = svg.rfind("<g clip-path=").unwrap();
    let after: Vec<&str> = svg[last..].lines().skip(1).map(str::trim).collect();
    assert_eq!(
        after[0],
        r##"<rect width="40" height="40" rx="12" fill="#DDD"/>"##
    );
    assert!(after[1].contains("mix-blend-mode:multiply"));
}

#[test]
fn masks_hide_what_is_outside_them() {
    let photo =
        json!({"type": "rect", "w": 40, "h": 40, "fill": "linear-gradient(90deg, #F00, #00F)"});
    let svg = looks_right(
        &[],
        &[
            json!({"type": "group", "x": 5, "y": 5, "children": [
                {"type": "ellipse", "w": 30, "h": 30, "fill": "#000", "mask": true}, photo,
            ]}),
            json!({"type": "group", "x": 55, "y": 5, "children": [
                {"type": "rect", "w": 10, "h": 10, "fill": "#0A0"},
                {"type": "rect", "w": 40, "h": 40, "x": 5, "mask": true,
                    "fill": "linear-gradient(180deg, #000, #0000)"},
                photo,
                {"type": "ellipse", "w": 30, "h": 30, "fill": "#FF0"},
            ]}),
            // What its border covers can be seen too.
            json!({"type": "group", "x": 60, "y": 60, "children": [
                {"type": "ellipse", "w": 30, "h": 30, "fill": "#000", "mask": true,
                    "stroke": {"paint": "#000", "width": 6, "align": "center"}},
                photo,
            ]}),
            // A mask with nothing after it shows nothing.
            json!({"type": "group", "x": 5, "y": 55, "children": [
                {"type": "ellipse", "w": 30, "h": 30, "fill": "#000", "mask": true},
            ]}),
        ],
    );
    assert_eq!(svg.matches("<g clip-path=").count(), 1);
    assert_eq!(svg.matches("<mask ").count(), 2);
    assert_eq!(svg.matches("mask-type:alpha").count(), 2);
}

#[test]
fn joined_shapes_are_one_path() {
    let svg = looks_right(
        &[],
        &[
            json!({"type": "group", "combine": "subtract", "x": 20, "y": 20, "fill": "#808", "children": [
                {"type": "rect", "w": 50, "h": 50}, {"type": "ellipse", "x": 20, "y": 20, "w": 50, "h": 50},
            ]}),
        ],
    );
    assert_eq!(inside(&svg).len(), 1);
}

#[test]
fn an_edge_is_where_the_layer_is() {
    let nodes = stage_with(
        &[],
        &[
            json!({"type": "polygon", "sides": 3, "x": 10, "y": 20, "w": 40, "h": 40}),
            json!({"type": "ellipse", "hole": 0.5, "w": 20, "h": 20}),
            json!({"type": "rect", "x": 10, "w": 20, "h": 10, "rotate": 90}),
            json!({"type": "icon", "icon": "no-such-icon"}),
        ],
    );
    let mut artist = Artist::new(&Stock::default());
    let mut edge = |at: usize| artist.edge_data(&nodes[at]);
    assert_eq!(edge(0), Some(("M30 20L47.32 50H12.68Z".to_owned(), false)));
    let (ring, is_even_odd) = edge(1).unwrap();
    assert!(is_even_odd && ring.matches('M').count() == 2, "{ring}");
    assert_eq!(edge(2), Some(("M15 -5H25V15H15Z".to_owned(), false)));
    assert_eq!(edge(3), None);
}

#[test]
fn icons_are_paths_in_their_colours() {
    let svg = looks_right(
        &[],
        &[
            json!({"type": "icon", "icon": "heart", "x": 5, "y": 5, "w": 40, "h": 40, "fill": "#E11"}),
            json!({"type": "icon", "pack": "phosphor", "icon": "house-duotone", "x": 55, "y": 5, "w": 40, "h": 40,
                "fill": "linear-gradient(90deg, #F00, #00F)"}),
        ],
    );
    assert!(svg.contains("fill-opacity=\"0.2\""), "its faint part");
    let nobody = written(
        &[],
        &[json!({"type": "icon", "icon": "no-such-thing", "w": 32, "h": 32})],
        Letters::Outlines,
    );
    assert!(nobody.contains("stroke-dasharray=\"4 3\""), "{nobody}");
}

#[test]
fn notes_and_what_cannot_be_shown_are_there_too() {
    let svg = looks_near(
        &[],
        &[
            json!({"type": "note", "text": "Hi", "x": 2, "y": 2, "w": 60, "h": 40}),
            json!({"type": "web", "url": "https://example.com", "x": 2, "y": 50, "w": 90, "h": 48, "radius": 6}),
        ],
        8,
    );
    assert!(svg.contains(r#"aria-label="Hi""#));
    assert_eq!(svg.matches("<image ").count(), 1);
}

#[test]
fn glass_shows_what_is_behind_it() {
    let stripes = |x: i32| json!({"type": "rect", "x": x, "w": 10, "h": 100, "fill": "#F00"});
    let svg = looks_right(
        &[],
        &[
            json!({"type": "rect", "y": 55, "w": 100, "h": 45, "fill": "#CFC"}),
            stripes(0),
            stripes(30),
            stripes(60),
            json!({"type": "rect", "x": 10, "y": 10, "w": 40, "h": 30, "radius": 8, "fill": "#FFFFFF40",
                "effects": [{"effect": "backdrop-blur", "radius": 4}]}),
            // Neither of these has a name in an SVG.
            json!({"type": "rect", "x": 10, "y": 60, "w": 60, "h": 10, "fill": "#8080FF", "blend": "linear-burn"}),
            json!({"type": "rect", "x": 10, "y": 80, "w": 60, "h": 10, "fill": [{"paint": "solid",
                "color": "#404000", "blend": "linear-dodge"}]}),
        ],
    );
    assert_eq!(svg.matches("<image ").count(), 3);
    assert!(!svg.contains("mix-blend-mode"));
}

#[test]
fn ways_to_mix_are_kept() {
    for blend in Blend::ALL {
        let layers = [
            json!({"type": "rect", "w": 100, "h": 100, "fill": "#C08040"}),
            json!({"type": "rect", "x": 20, "y": 20, "w": 60, "h": 60, "fill": "#4060E0", "blend": blend.word()}),
        ];
        looks_right(&[], &layers);
    }
}

proptest::proptest! {
    #![proptest_config(zoba_file::testing::config(48))]

    /// Boxes in boxes, whatever is said about them, look the same in both.
    #[test]
    fn any_boxes_look_the_same(
        boxes in proptest::collection::vec((0..70, 0..70, 5..60, 5..60, 0..30, 0..6, 0..4_usize, 0..5_usize), 1..6),
        turn in 0..360,
    ) {
        let mut inner = Vec::new();
        for (x, y, w, h, radius, width, align, coat) in &boxes {
            let align = ["inside", "center", "outside", "inside"][*align];
            let fill = [
                json!("#3A6"),
                json!("#C3508080"),
                json!("linear-gradient(120deg, #F00 10%, #00F0 90%)"),
                json!("radial-gradient(circle, #FF0, #0808)"),
                json!(null),
            ][*coat].clone();
            inner.push(json!({"type": "rect", "x": x, "y": y, "w": w, "h": h, "radius": radius, "fill": fill,
                "stroke": {"paint": "#222", "width": width, "align": align}}));
        }
        let layers = [json!({"type": "frame", "x": 10, "y": 10, "w": 80, "h": 80, "clip": true, "radius": 10,
            "rotate": turn, "children": inner})];
        let svg = written(&[], &layers, Letters::Outlines);
        let apart = apart(&read(&svg), &drawn(&[], &layers));
        proptest::prop_assert!(apart <= 15, "{apart} of 1000 pixels are off:\n{svg}");
    }
}
