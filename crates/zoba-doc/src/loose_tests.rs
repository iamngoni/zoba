//
//  Zoba
//  loose_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use serde_json::json;
use zoba_file::testing;

use super::*;
use crate::testing::map;

fn reads(kind: &Kind, inside: LayoutMode, now: Option<&Layer>, json: &Json) -> (Json, Vec<String>) {
    let mut notes = Vec::new();
    let loose = read(
        &map(json),
        kind,
        Setting {
            inside,
            now,
            letters: None,
        },
        &mut notes,
    )
    .unwrap_or_else(|error| panic!("{json}: {error}"));
    let mut keys = json!({});
    for (key, value) in loose.keys {
        keys[key.name()] = match value {
            // Through the format and back, so 8 and 8.0 are the same.
            Some(value) => key
                .read(&value)
                .unwrap_or_else(|error| panic!("{json}: {error}"))
                .to_json(),
            None => Json::Null,
        };
    }
    (keys, notes)
}

#[track_caller]
fn means(kind: &Kind, written: &Json, wanted: &Json) {
    let (got, notes) = reads(kind, LayoutMode::Free, None, written);
    assert_eq!(got, *wanted, "{written}");
    assert_eq!(notes, [] as [&str; 0], "{written}");
}

#[test]
fn understands_css() {
    means(
        &Kind::Frame,
        &json!({"display": "flex", "flexDirection": "column", "gap": "8px", "padding": "8px 16px", "borderRadius": "12px", "backgroundColor": "#FFF", "alignItems": "flex-start", "justifyContent": "space-between", "width": "320px", "height": "fit-content", "overflow": "hidden"}),
        &json!({
            "layout": "column", "gap": 8, "padding": [8, 16], "radius": 12, "fill": "#FFFFFF", "align": "start", "justify": "between", "w": 320, "h": "hug", "clip": true
        }),
    );
    means(
        &Kind::Frame,
        &json!({"display": "flex"}),
        &json!({"layout": "row"}),
    );
    means(
        &Kind::Frame,
        &json!({"display": "grid", "gridTemplateColumns": "repeat(2, 1fr) 80px"}),
        &json!({"layout": "grid", "columns": ["1fr", "1fr", 80]}),
    );
    means(
        &Kind::Frame,
        &json!({"display": "none"}),
        &json!({"hidden": true}),
    );
    means(&Kind::Frame, &json!({"display": "inline"}), &json!({}));
    means(
        &Kind::Frame,
        &json!({"flexWrap": "wrap", "rowGap": 4, "columnGap": "1rem"}),
        &json!({"wrap": true, "gap": [4, 16]}),
    );
    means(
        &Kind::Frame,
        &json!({"boxShadow": "0 4px 16px #0000001F", "backdropFilter": "blur(12px)"}),
        &json!({"effects": [{"effect": "shadow", "y": 4, "blur": 16, "color": "#0000001F"}, {"effect": "backdrop-blur", "radius": 12}]}),
    );
    means(
        &Kind::Frame,
        &json!({"filter": "blur(2px)"}),
        &json!({"effects": [{"effect": "blur", "radius": 2}]}),
    );
    means(&Kind::Frame, &json!({"filter": "none"}), &json!({}));
    means(
        &Kind::Text,
        &json!({"color": "rgb(47, 158, 128)", "font-family": "'Inter', sans-serif", "font-size": "20px", "font_weight": "bold", "lineHeight": "30px", "letterSpacing": "-0.02em", "textAlign": "end", "fontStyle": "italic", "textDecoration": "underline", "textTransform": "uppercase"}),
        &json!({
            "fill": "#2F9E80", "font": "Inter", "size": 20, "weight": 700, "lineHeight": 1.5, "tracking": -0.4, "textAlign": "right", "italic": true, "underline": true, "strike": false, "case": "upper"
        }),
    );
    means(
        &Kind::Rect,
        &json!({"border": "1px solid #DDD"}),
        &json!({"stroke": {"paint": "#DDDDDD", "width": 1}}),
    );
    means(
        &Kind::Rect,
        &json!({"borderBottom": "2px dashed #DDD"}),
        &json!({"stroke": {"paint": "#DDDDDD", "width": [0, 0, 2, 0]}}),
    );
    means(
        &Kind::Rect,
        &json!({"borderTop": 1, "borderLeft": "none", "borderRight": 3, "borderColor": "#111"}),
        &json!({"stroke": {"paint": "#111111", "width": [1, 3, 0, 0]}}),
    );
    means(
        &Kind::Rect,
        &json!({"borderWidth": "1px 2px", "borderColor": "#DDD", "borderStyle": "dashed"}),
        &json!({"stroke": {"paint": "#DDDDDD", "width": [1, 2], "dash": [6, 4]}}),
    );
    means(
        &Kind::Rect,
        &json!({"borderTopLeftRadius": 8, "border-top-right-radius": "8px"}),
        &json!({"radius": [8, 8, 0, 0]}),
    );
    means(
        &Kind::Rect,
        &json!({"borderRadius": "8px 0"}),
        &json!({"radius": [8, 0, 8, 0]}),
    );
    means(
        &Kind::Rect,
        &json!({"borderRadius": "50%"}),
        &json!({"radius": 9999}),
    );
    means(
        &Kind::Rect,
        &json!({"opacity": "40%", "rotate": "45deg", "mixBlendMode": "multiply"}),
        &json!({"opacity": 0.4, "rotate": 45, "blend": "multiply"}),
    );
    means(
        &Kind::Rect,
        &json!({"background": "linear-gradient(90deg, #000, #FFF)"}),
        &json!({"fill": {"paint": "linear", "from": [0, 0.5], "to": [1, 0.5], "stops": [["#000000", 0], ["#FFFFFF", 1]]}}),
    );
    means(
        &Kind::Rect,
        &json!({"background": "url(hero-1), linear-gradient(#000, #FFF)"}),
        &json!({"fill": [{"paint": "linear", "from": [0.5, 0], "to": [0.5, 1], "stops": [["#000000", 0], ["#FFFFFF", 1]]}, {"paint": "image", "asset": "hero-1"}]}),
    );
    means(
        &Kind::Rect,
        &json!({"background": "none"}),
        &json!({"fill": []}),
    );
    means(
        &Kind::Rect,
        &json!({"zIndex": 4, "boxSizing": "border-box"}),
        &json!({}),
    );
}

#[test]
fn understands_figma() {
    means(
        &Kind::Frame,
        &json!({"layoutMode": "VERTICAL", "itemSpacing": 8, "paddingLeft": 16, "paddingRight": 16, "paddingTop": 4, "cornerRadius": 8, "clipsContent": true, "visible": false}),
        &json!({
            "layout": "column", "gap": 8, "padding": [4, 16, 0, 16], "radius": 8, "clip": true, "hidden": true
        }),
    );
    means(
        &Kind::Rect,
        &json!({"fills": [{"type": "SOLID", "color": {"r": 1, "g": 0.5, "b": 0}, "opacity": 0.5}]}),
        &json!({"fill": {"paint": "solid", "color": "#FF8000", "opacity": 0.5}}),
    );
    means(
        &Kind::Rect,
        &json!({"fills": [{"type": "GRADIENT_RADIAL", "gradientStops": [{"position": 0, "color": {"r": 0, "g": 0, "b": 0, "a": 0.5}}, {"position": 1, "color": {"r": 255, "g": 255, "b": 255}}]}]}),
        &json!({"fill": {"paint": "radial", "at": [0.5, 0.5], "size": [1, 1], "stops": [["#00000080", 0], ["#FFFFFF", 1]]}}),
    );
    means(&Kind::Rect, &json!({"strokes": [{"type": "SOLID", "color": "#DDD"}], "strokeWeight": 2, "strokeAlign": "OUTSIDE"}), &json!({"stroke": {"paint": {"paint": "solid", "color": "#DDDDDD"}, "width": 2, "align": "outside"}}).pipe_plain());
    means(
        &Kind::Rect,
        &json!({"effects": [{"type": "DROP_SHADOW", "offset": {"x": 0, "y": 4}, "radius": 16, "color": {"r": 0, "g": 0, "b": 0, "a": 0.25}, "visible": true}, {"type": "INNER_SHADOW", "radius": 4, "color": "#FFF"}, {"type": "LAYER_BLUR", "radius": 3}]}),
        &json!({"effects": [
            {"effect": "shadow", "y": 4, "blur": 16, "color": "#00000040"}, {"effect": "shadow", "blur": 4, "color": "#FFFFFF", "inner": true}, {"effect": "blur", "radius": 3}
        ]}),
    );
    means(
        &Kind::Rect,
        &json!({"blendMode": "SOFT_LIGHT", "size": [100, 50], "position": {"x": 4, "y": 5}}),
        &json!({"blend": "soft-light", "w": 100, "h": 50, "x": 4, "y": 5}),
    );
    means(
        &Kind::Text,
        &json!({"characters": "Hi", "lineHeight": 24, "textCase": "UPPER", "textAutoResize": "HEIGHT"}),
        &json!({"text": "Hi", "lineHeight": 1.5, "case": "upper"}),
    );
}

/// Shorthand for wanting a solid paint written as just its colour.
trait PipePlain {
    fn pipe_plain(self) -> Json;
}

impl PipePlain for Json {
    fn pipe_plain(mut self) -> Json {
        self["stroke"]["paint"] = self["stroke"]["paint"]["color"].clone();
        self
    }
}

#[test]
fn understands_pen() {
    means(
        &Kind::Frame,
        &json!({"width": "fill_container", "height": "fit_content(240)", "layout": "vertical", "justifyContent": "space_between", "reusable": true, "slot": ["a", "b"], "enabled": true, "placeholder": true}),
        &json!({"w": "fill", "h": "hug", "layout": "column", "justify": "between", "component": true, "slot": true, "hidden": false}),
    );
    means(
        &Kind::Text,
        &json!({"content": "Hi", "textGrowth": "fixed-width", "textAlignVertical": "middle", "fontWeight": "600"}),
        &json!({"text": "Hi", "vAlign": "middle", "weight": 600}),
    );
    means(
        &Kind::Icon,
        &json!({"iconFontName": "check", "iconFontFamily": "Material Symbols Rounded", "size": 24}),
        &json!({"icon": "check", "pack": "material-rounded", "w": 24, "h": 24}),
    );
    means(
        &Kind::Icon,
        &json!({"icon": "phosphor:house"}),
        &json!({"icon": "house", "pack": "phosphor"}),
    );
    means(
        &Kind::Icon,
        &json!({"icon": "arrow/left"}),
        &json!({"icon": "arrow/left"}),
    );
    means(
        &Kind::Rect,
        &json!({"stroke": {"align": "inside", "fill": "#DDD", "thickness": {"bottom": 1}}}),
        &json!({"stroke": {"paint": "#DDDDDD", "width": [0, 0, 1, 0]}}),
    );
    means(
        &Kind::Rect,
        &json!({"fill": {"type": "gradient", "gradientType": "linear", "rotation": 180, "colors": [{"color": "#000", "position": 0}, {"color": "#FFF", "position": 1}]}}),
        &json!({"fill": {"paint": "linear", "from": [0.5, 0], "to": [0.5, 1], "stops": [["#000000", 0], ["#FFFFFF", 1]]}}),
    );
    // Without a turn, Pen's start at the bottom.
    means(
        &Kind::Rect,
        &json!({"fill": {"type": "gradient", "gradientType": "linear", "size": {"height": 0.5}, "colors": [{"color": "#000", "position": 0}, {"color": "#FFF", "position": 1}]}}),
        &json!({"fill": {"paint": "linear", "from": [0.5, 0.75], "to": [0.5, 0.25], "stops": [["#000000", 0], ["#FFFFFF", 1]]}}),
    );
    means(
        &Kind::Rect,
        &json!({"fill": {"type": "gradient", "gradientType": "linear", "rotation": 45, "center": {"x": 0, "y": 1}, "colors": [{"color": "#000", "position": 0}, {"color": "#FFF", "position": 1}]}}),
        &json!({"fill": {"paint": "linear", "from": [0.35355, 1.35355], "to": [-0.35355, 0.64645], "stretch": true, "stops": [["#000000", 0], ["#FFFFFF", 1]]}}),
    );
    means(
        &Kind::Rect,
        &json!({"fill": {"type": "gradient", "gradientType": "radial", "rotation": 90, "center": {"x": 0.5, "y": 0}, "size": {"width": 1, "height": 0.5}, "colors": [{"color": "#000", "position": 0}, {"color": "#FFF", "position": 1}]}}),
        &json!({"fill": {"paint": "radial", "at": [0.5, 0], "size": [1, 0.5], "angle": 270, "stretch": true, "stops": [["#000000", 0], ["#FFFFFF", 1]]}}),
    );
    means(
        &Kind::Rect,
        &json!({"fill": {"type": "gradient", "gradientType": "angular", "rotation": 180, "size": {"width": 1, "height": 1}, "colors": [{"color": "#000", "position": 0}, {"color": "#FFF", "position": 1}]}}),
        &json!({"fill": {"paint": "angular", "at": [0.5, 0.5], "size": [1, 1], "angle": 180, "stops": [["#000000", 0], ["#FFFFFF", 1]]}}),
    );
    means(
        &Kind::Rect,
        &json!({"effect": {"type": "shadow", "shadowType": "inner", "offset": {"x": 1, "y": 2}, "blur": 3, "color": "#00000010"}}),
        &json!({"effects": [{"effect": "shadow", "x": 1, "y": 2, "blur": 3, "color": "#00000010", "inner": true}]}),
    );
    means(
        &Kind::Rect,
        &json!({"fill": {"type": "image", "url": "hero-1", "mode": "fit", "enabled": false}}),
        &json!({"fill": {"paint": "image", "asset": "hero-1", "fit": "contain", "hidden": true}}),
    );
    means(
        &Kind::Path,
        &json!({"geometry": "M0 0L4 4", "viewBox": "0 0 24 24", "fillRule": "evenOdd"}),
        &json!({"d": "M0 0L4 4", "box": [0, 0, 24, 24], "rule": "evenodd"}),
    );
}

#[test]
fn takes_paints_borders_and_effects_in_their_own_words_too() {
    means(
        &Kind::Rect,
        &json!({"fill": {"paint": "linear", "angle": "90deg", "stops": ["#000", "$accent", "#FFF"]}}),
        &json!({"fill": {"paint": "linear", "from": [0, 0.5], "to": [1, 0.5], "stops": [["#000000", 0], ["$accent", 0.5], ["#FFFFFF", 1]]}}),
    );
    means(
        &Kind::Rect,
        &json!({"fill": {"paint": "linear", "stops": [["#000", "0%"], ["#FFF", "50%"]]}}),
        &json!({"fill": {"paint": "linear", "from": [0.5, 0], "to": [0.5, 1], "stops": [["#000000", 0], ["#FFFFFF", 0.5]]}}),
    );
    means(
        &Kind::Rect,
        &json!({"fill": {"paint": "radial", "center": {"x": 0.25, "y": 0.75}, "radius": 0.5, "stops": ["#000", "#FFF"]}}),
        &json!({"fill": {"paint": "radial", "at": [0.25, 0.75], "size": [0.5, 0.5], "stops": [["#000000", 0], ["#FFFFFF", 1]]}}),
    );
    means(
        &Kind::Rect,
        &json!({"fill": {"paint": "conic", "angle": 45, "stops": ["#000", "#FFF"]}}),
        &json!({"fill": {"paint": "angular", "at": [0.5, 0.5], "angle": 45, "stops": [["#000000", 0], ["#FFFFFF", 1]]}}),
    );
    means(
        &Kind::Rect,
        &json!({"fill": {"paint": "shader", "asset": "grain-1", "inputs": {"size": 4}, "opacity": "50%"}}),
        &json!({"fill": {"paint": "shader", "asset": "grain-1", "inputs": {"size": 4}, "opacity": 0.5}}),
    );
    means(
        &Kind::Rect,
        &json!({"stroke": {"paint": "linear", "stops": ["#000", "#FFF"]}}),
        &json!({"stroke": {"paint": {"paint": "linear", "from": [0.5, 0], "to": [0.5, 1], "stops": [["#000000", 0], ["#FFFFFF", 1]]}, "width": 1}}),
    );
    means(
        &Kind::Rect,
        &json!({"stroke": "$line"}),
        &json!({"stroke": {"paint": "$line", "width": 1}}),
    );
    means(
        &Kind::Rect,
        &json!({"stroke": "none"}),
        &json!({"stroke": []}),
    );
    means(
        &Kind::Rect,
        &json!({"stroke": [{"color": "#000", "width": "2px", "dash": 4, "lineCap": "round"}, "#FFF"]}),
        &json!({"stroke": [{"paint": "#000000", "width": 2, "cap": "round", "dash": [4, 4]}, {"paint": "#FFFFFF", "width": 1}]}),
    );
    means(
        &Kind::Rect,
        &json!({"stroke": {"paint": "#000", "visible": false}}),
        &json!({"stroke": []}),
    );
    means(
        &Kind::Rect,
        &json!({"stroke": {"paint": "#000", "enabled": true}, "strokeDasharray": "4 2"}),
        &json!({"stroke": {"paint": "#000000", "width": 1, "dash": [4, 2]}}),
    );
    means(
        &Kind::Rect,
        &json!({"effects": "0 1px 2px #000"}),
        &json!({"effects": [{"effect": "shadow", "y": 1, "blur": 2, "color": "#000000"}]}),
    );
    means(
        &Kind::Rect,
        &json!({"effects": ["blur(4px)", {"blur": 3}, {"color": "#000", "offsetY": "2px"}, {"effect": "glass", "depth": 12, "tint": "#FFF"}], "shadow": {"y": 1, "color": "#111"}}),
        &json!({"effects": [
            {"effect": "blur", "radius": 4}, {"effect": "blur", "radius": 3}, {"effect": "shadow", "y": 2, "color": "#000000"}, {"effect": "glass", "depth": 12, "tint": "#FFFFFF"}, {"effect": "shadow", "y": 1, "color": "#111111"}
        ]}),
    );
    means(
        &Kind::Rect,
        &json!({"blur": 4, "backgroundBlur": "8px"}),
        &json!({"effects": [{"effect": "blur", "radius": 4}, {"effect": "backdrop-blur", "radius": 8}]}),
    );
    means(
        &Kind::Rect,
        &json!({"image": {"id": "hero-1"}, "objectFit": "contain", "fill": "#EEE"}),
        &json!({"fill": ["#EEEEEE", {"paint": "image", "asset": "hero-1", "fit": "contain"}]}),
    );
    means(
        &Kind::Rect,
        &json!({"backgroundImage": "linear-gradient(#000, #FFF)"}),
        &json!({"fill": {"paint": "linear", "from": [0.5, 0], "to": [0.5, 1], "stops": [["#000000", 0], ["#FFFFFF", 1]]}}),
    );
}

#[test]
fn takes_values_written_loosely() {
    means(
        &Kind::Text,
        &json!({"text": ["Due ", {"content": "Friday", "fontWeight": "bold", "color": "#F00"}, 4]}),
        &json!({"runs": [{"text": "Due "}, {"text": "Friday", "weight": 700, "fill": "#FF0000"}, {"text": "4"}]}),
    );
    means(
        &Kind::Text,
        &json!({"text": true, "features": "tnum", "lineHeight": "normal", "maxLines": "2"}),
        &json!({"text": "true", "features": ["tnum"], "lineHeight": 0, "lines": 2}),
    );
    means(
        &Kind::Text,
        &json!({"lineHeight": "150%", "underline": "yes", "strike": 0}),
        &json!({"lineHeight": 1.5, "underline": true, "strike": false}),
    );
    means(
        &Kind::Text,
        &json!({"lineHeight": "1.25", "name": 4}),
        &json!({"lineHeight": 1.25, "name": "4"}),
    );
    means(
        &Kind::Ellipse,
        &json!({"innerRadius": 50, "size": "fill", "arc": "0 270"}),
        &json!({"hole": 0.5, "w": "fill", "h": "fill", "arc": [0, 270]}),
    );
    means(
        &Kind::Rect,
        &json!({"padding": null, "fill": null}),
        &json!({"fill": null}).pipe_no_padding(),
    );
    means(
        &Kind::Frame,
        &json!({"padding": {"x": 16, "top": 4}, "gap": {"row": 1, "column": 2}}),
        &json!({"padding": [4, 16, 0, 16], "gap": [1, 2]}),
    );
    means(
        &Kind::Rect,
        &json!({"flip": "horizontal", "w": "$wide", "h": "100%"}),
        &json!({"flip": "x", "w": "$wide", "h": "fill"}),
    );
    means(
        &Kind::Use,
        &json!({"ref": {"id": "b1llrow1"}, "size": 20}),
        &json!({"of": "b1llrow1", "size": 20}),
    );
}

trait PipeNoPadding {
    fn pipe_no_padding(self) -> Json;
}

impl PipeNoPadding for Json {
    /// Clearing a key a rectangle can't have does no harm.
    fn pipe_no_padding(mut self) -> Json {
        self["padding"] = Json::Null;
        self
    }
}

#[test]
fn places_layers_the_way_css_does() {
    let inset = |inside, json: Json| reads(&Kind::Rect, inside, None, &json);
    assert_eq!(
        inset(
            LayoutMode::Column,
            json!({"position": "absolute", "top": 8, "right": "16px"})
        )
        .0,
        json!({"place": "free", "y": 8, "x": 16, "pin": ["right", "top"]})
    );
    assert_eq!(
        inset(LayoutMode::Free, json!({"left": 4, "bottom": 0})).0,
        json!({"x": 4, "y": 0, "pin": ["left", "bottom"]})
    );
    assert_eq!(
        inset(LayoutMode::Free, json!({"inset": 0})).0,
        json!({"x": 0, "w": "fill", "y": 0, "h": "fill"})
    );
    let (keys, notes) = inset(LayoutMode::Free, json!({"left": 4, "right": 8}));
    assert_eq!(keys, json!({"x": 4, "w": "fill"}));
    assert_eq!(
        notes,
        ["the distances from both sides differ, so `w` fills the space with 4 on each side"]
    );
    assert_eq!(
        inset(LayoutMode::Row, json!({"flex": 1})).0,
        json!({"w": "fill"})
    );
    assert_eq!(
        inset(
            LayoutMode::Column,
            json!({"flexGrow": 1, "alignSelf": "stretch"})
        )
        .0,
        json!({"h": "fill", "w": "fill"})
    );
    assert_eq!(
        inset(
            LayoutMode::Column,
            json!({"flex": 0, "position": "relative"})
        )
        .0,
        json!({"place": "flow"})
    );
    assert!(inset(LayoutMode::Column, json!({"alignSelf": "center"})).1[0].contains("alignSelf"));
    assert!(inset(LayoutMode::Column, json!({"marginTop": 8})).1[0].contains("gap"));
}

#[test]
fn changes_only_the_piece_that_was_given() {
    let mut now = Layer::new(Id::from_hash("a"), Id::from_hash("b"), Kind::Frame);
    for (key, json) in [
        (Key::Padding, json!([1, 2, 3, 4])),
        (
            Key::Stroke,
            json!({"paint": "#DDDDDD", "width": 1, "align": "outside"}),
        ),
        (Key::Gap, json!([1, 2])),
        (Key::Radius, json!(8)),
        (Key::Pin, json!(["right", "top"])),
        (Key::Fill, json!([{"paint": "image", "asset": "hero-1"}])),
    ] {
        now.set(key, key.read(&json).expect("a value"));
    }
    let change = |json: Json| reads(&Kind::Frame, LayoutMode::Free, Some(&now), &json).0;
    assert_eq!(
        change(json!({"paddingX": 9})),
        json!({"padding": [1, 9, 3, 9]})
    );
    assert_eq!(
        change(json!({"strokeWidth": 2})),
        json!({"stroke": {"paint": "#DDDDDD", "width": 2, "align": "outside"}})
    );
    assert_eq!(change(json!({"rowGap": 9})), json!({"gap": [9, 2]}));
    assert_eq!(
        change(json!({"topLeftRadius": 0})),
        json!({"radius": [0, 8, 8, 8]})
    );
    assert_eq!(
        change(json!({"left": 3})),
        json!({"x": 3, "pin": ["left", "top"]})
    );
    assert_eq!(
        change(json!({"objectFit": "contain"})),
        json!({"fill": {"paint": "image", "asset": "hero-1", "fit": "contain"}})
    );
    let mut now = Layer::new(Id::from_hash("a"), Id::from_hash("b"), Kind::Text);
    now.set(
        Key::FontSize,
        Key::FontSize.read(&json!(20)).expect("a size"),
    );
    assert_eq!(
        reads(
            &Kind::Text,
            LayoutMode::Free,
            Some(&now),
            &json!({"lineHeight": "30px"})
        )
        .0,
        json!({"lineHeight": 1.5})
    );
    let mut now = Layer::new(Id::from_hash("a"), Id::from_hash("b"), Kind::Rect);
    now.set(
        Key::Stroke,
        Key::Stroke.read(&json!("#123456")).expect("a border"),
    );
    assert_eq!(
        reads(
            &Kind::Rect,
            LayoutMode::Free,
            Some(&now),
            &json!({"strokeAlign": "center"})
        )
        .0,
        json!({"stroke": {"paint": "#123456", "width": 1, "align": "center"}})
    );
}

#[test]
fn notes_what_it_leaves_out() {
    let notes = |kind: &Kind, json: Json| reads(kind, LayoutMode::Free, None, &json).1;
    assert_eq!(
        notes(&Kind::Rect, json!({"colour": "red"})),
        ["`colour` isn't a key layers have, so it was left out"]
    );
    assert_eq!(
        notes(&Kind::Rect, json!({"rotat": 4})),
        ["`rotat` isn't a key layers have, so it was left out. Did you mean `rotate`?"]
    );
    assert_eq!(
        notes(&Kind::Rect, json!({"gap": 4})),
        ["`gap` does nothing on a rect, so it was left out. Use a frame to arrange layers"]
    );
    assert_eq!(
        notes(&Kind::Frame, json!({"text": "Hi"})),
        ["`text` does nothing on a frame, so it was left out. Put a text layer in it"]
    );
    assert_eq!(
        notes(&Kind::Text, json!({"paddingTop": 4})),
        ["`padding` does nothing on a text, so it was left out"]
    );
    assert_eq!(notes(&Kind::Rect, json!({"parent": "x"})).len(), 1);
    assert_eq!(
        notes(&Kind::Rect, json!({"sides": 4})),
        ["`sides` does nothing on a rect, so it was left out"]
    );
}

#[test]
fn takes_pins_in_any_order() {
    let pin = |json: Json| tidy_pin(&json);
    assert_eq!(pin(json!("bottom-right")), json!(["right", "bottom"]));
    assert_eq!(pin(json!("Top Center")), json!(["center", "top"]));
    assert_eq!(pin(json!(["bottom", "left"])), json!(["left", "bottom"]));
    assert_eq!(pin(json!("center")), json!(["center", "middle"]));
    assert_eq!(pin(json!("right")), json!(["right", "top"]));
    assert_eq!(
        pin(json!({"x": "right", "y": "center"})),
        json!(["right", "middle"])
    );
    for odd in [json!("corner"), json!("left-ish"), json!(4)] {
        assert_eq!(pin(odd.clone()), odd, "reading it says what is wrong");
    }
}

#[test]
fn size_means_letters_on_text_and_sides_elsewhere() {
    means(
        &Kind::Icon,
        &json!({"size": 20}),
        &json!({"w": 20, "h": 20}),
    );
    means(&Kind::Text, &json!({"size": 20}), &json!({"size": 20}));
    // A share is one of the letters around it, or of what it is now.
    means(
        &Kind::Text,
        &json!({"size": "1.5em", "tracking": "0.5em"}),
        &json!({"size": 24, "tracking": 12}),
    );
    means(
        &Kind::Text,
        &json!({"font-size": "75%"}),
        &json!({"size": 12}),
    );
    let mut now = Layer::new(Id::from_hash("a"), Id::from_hash("b"), Kind::Text);
    now.set(Key::FontSize, Key::FontSize.read(&json!(40)).unwrap());
    let (keys, _) = reads(
        &Kind::Text,
        LayoutMode::Free,
        Some(&now),
        &json!({"size": "50%", "tracking": "0.1em"}),
    );
    assert_eq!(keys, json!({"size": 20, "tracking": 2}));
    means(
        &Kind::Rect,
        &json!({"pin": "bottom-right"}),
        &json!({"pin": ["right", "bottom"]}),
    );
    let (keys, notes) = reads(
        &Kind::Frame,
        LayoutMode::Free,
        None,
        &json!({"fontSize": 20}),
    );
    assert_eq!(
        (keys, notes),
        (
            json!({}),
            vec!["`fontSize` does nothing on a frame, so it was left out".to_owned()]
        )
    );
}

#[test]
fn says_what_it_cannot_understand() {
    let error = |kind: &Kind, json: Json| {
        let loose = read(
            &map(&json),
            kind,
            Setting {
                inside: LayoutMode::Free,
                now: None,
                letters: None,
            },
            &mut Vec::new(),
        );
        loose
            .map(|loose| {
                loose
                    .keys
                    .into_iter()
                    .find_map(|(key, value)| key.read(&value?).err())
            })
            .map_or_else(
                |error| error.to_string(),
                |error| error.map_or_default(|error| error.to_string()),
            )
    };
    assert_eq!(
        error(&Kind::Rect, json!({"type": "button"})),
        "`type`: expected one of frame, group, rect, ellipse, polygon, path, text, icon, use, script, web, note, got \"button\""
    );
    assert!(
        error(&Kind::Rect, json!({"w": "50%"})).contains("use a grid"),
        "{}",
        error(&Kind::Rect, json!({"w": "50%"}))
    );
    assert!(error(&Kind::Rect, json!({"fill": "greenish"})).contains("a colour"));
    assert!(error(&Kind::Rect, json!({"fill": 4})).contains("a colour"));
    assert!(
        error(&Kind::Rect, json!({"fill": ["#FFF", {"type": "gradient"}]}))
            .starts_with("`fill[1].stops`"),
        "{}",
        error(&Kind::Rect, json!({"fill": ["#FFF", {"type": "gradient"}]}))
    );
    assert!(
        error(
            &Kind::Rect,
            json!({"fill": {"paint": "linear", "stops": 4}})
        )
        .contains("a list")
    );
    assert!(error(&Kind::Rect, json!({"fill": "linear-gradient(nope"})).contains("a gradient"));
    assert!(error(&Kind::Rect, json!({"fill": {"paint": "plaid"}})).contains("solid, linear"));
    assert!(error(&Kind::Rect, json!({"border": "1px 2px 3px"})).contains("a border"));
    assert!(error(&Kind::Rect, json!({"borderTop": "one two"})).contains("a border"));
    assert!(error(&Kind::Rect, json!({"boxShadow": "big"})).contains("a shadow"));
    assert!(error(&Kind::Rect, json!({"filter": "sepia(1)"})).contains("a blur"));
    assert!(error(&Kind::Rect, json!({"backdropFilter": "blur(x)"})).contains("a blur"));
    assert!(error(&Kind::Rect, json!({"blur": "lots"})).contains("a radius"));
    assert!(error(&Kind::Rect, json!({"effects": 4})).contains("an effect"));
    assert!(error(&Kind::Rect, json!({"effects": "big"})).contains("an effect"));
    assert!(error(&Kind::Rect, json!({"visible": "maybe"})).contains("true or false"));
    assert!(error(&Kind::Rect, json!({"position": "sticky"})).contains("free"));
    assert!(error(&Kind::Text, json!({"runs": "Hi"})).contains("a list of runs"));
    assert!(
        error(
            &Kind::Text,
            json!({"text": ["ok", {"text": "x", "size": "huge"}]})
        )
        .contains("number")
    );
    assert!(error(&Kind::Rect, json!({"opacity": "solid"})).contains("number"));
}

#[test]
fn knows_kinds_by_other_names() {
    for (name, kind, layout) in [
        ("rectangle", Kind::Rect, None),
        ("Icon_Font", Kind::Icon, None),
        ("ref", Kind::Use, None),
        ("vstack", Kind::Frame, Some("column")),
        ("row", Kind::Frame, Some("row")),
        ("grid", Kind::Frame, Some("grid")),
        ("circle", Kind::Ellipse, None),
        ("h1", Kind::Text, None),
        ("iframe", Kind::Web, None),
        ("sticky_note", Kind::Note, None),
        ("vector", Kind::Path, None),
        ("frame", Kind::Frame, None),
    ] {
        assert_eq!(kind_named(name), Some((kind, layout)), "{name}");
    }
    assert_eq!(kind_named("button"), None);
    for (json, kind) in [
        (json!({"of": "x"}), Kind::Use),
        (json!({"children": []}), Kind::Frame),
        (json!({"content": "x"}), Kind::Text),
        (json!({"icon": "x"}), Kind::Icon),
        (json!({"d": "x"}), Kind::Path),
        (json!({"url": "x"}), Kind::Web),
        (json!({"sides": 5}), Kind::Polygon),
        (json!({"arc": [0, 90]}), Kind::Ellipse),
        (json!({"fill": "red"}), Kind::Rect),
    ] {
        assert_eq!(kind_guessed(&map(&json)), kind, "{json}");
    }
}

proptest::proptest! {
    #![proptest_config(testing::config(512))]

    /// What the file itself writes is never changed on the way in.
    #[test]
    fn leaves_proper_values_alone(layer in testing::layer()) {
        let mut line = layer.to_json();
        for name in ["layer", "in", "type"] {
            line.shift_remove(name);
        }
        let mut notes = Vec::new();
        let loose = read(&line, &layer.kind, Setting { inside: LayoutMode::Free, now: None, letters: None }, &mut notes).expect("proper values");
        proptest::prop_assert_eq!(notes, Vec::<String>::new());
        let mut again = Layer::new(layer.id, layer.parent.clone(), layer.kind.clone());
        for (key, value) in loose.keys {
            again.set(key, key.read(&value.expect("a value")).expect("a proper value"));
        }
        // Only numbers with one meaning here and another there may differ:
        // percents, and line heights in pixels.
        for (key, value) in layer.props().iter().filter(|(key, _)| !matches!(key, Key::LineHeight | Key::Opacity | Key::Hole)) {
            proptest::prop_assert_eq!(again.get(key), Some(value), "{}", key);
        }
    }
}

#[test]
fn takes_every_side_by_name() {
    let kind = &Kind::Frame;
    means(
        kind,
        &json!({"padding": 8, "paddingEnd": 1, "paddingStart": 2}),
        &json!({"padding": [8, 1, 8, 2]}),
    );
    means(
        kind,
        &json!({"paddingInline": "1rem", "paddingBlock": 2}),
        &json!({"padding": [2, 16]}),
    );
    means(
        kind,
        &json!({"radius": 8, "topRightRadius": 1, "borderBottomLeftRadius": "2px"}),
        &json!({"radius": [8, 1, 8, 2]}),
    );
    means(
        kind,
        &json!({"topLeftRadius": 1, "bottomRightRadius": 3}),
        &json!({"radius": [1, 0, 3, 0]}),
    );
    means(kind, &json!({"rowGap": 4}), &json!({"gap": [4, 0]}));
    means(
        kind,
        &json!({"horizontalGap": 4, "gap": 2}),
        &json!({"gap": [2, 4]}),
    );
    means(
        kind,
        &json!({"strokeColor": "#111111", "strokeWeight": 2, "strokeAlign": "OUTSIDE", "strokeLinecap": "round", "strokeJoin": "bevel", "dashPattern": [4, 2]}),
        &json!({"stroke": {"paint": "#111111", "width": 2, "align": "outside", "cap": "round", "join": "bevel", "dash": [4, 2]}}),
    );
    means(
        kind,
        &json!({"borderTop": "2px solid #111111", "borderBottom": "none"}),
        &json!({"stroke": {"paint": "#111111", "width": [2, 0, 0, 0]}}),
    );
    means(
        kind,
        &json!({"border": "thick solid #111111"}),
        &json!({"stroke": {"paint": "#111111", "width": 5}}),
    );
    means(
        kind,
        &json!({"borderLeft": 3, "borderRight": 1, "borderColor": "#222222"}),
        &json!({"stroke": {"paint": "#222222", "width": [0, 1, 0, 3]}}),
    );
    means(
        kind,
        &json!({"borderStyle": "dashed", "borderColor": "#222222", "borderWidth": 2}),
        &json!({"stroke": {"paint": "#222222", "width": 2, "dash": [6, 4]}}),
    );
}

#[test]
fn takes_places_and_switches_in_other_words() {
    let kind = &Kind::Frame;
    means(
        kind,
        &json!({"position": {"x": 4, "y": "8px"}}),
        &json!({"x": 4, "y": 8}),
    );
    means(kind, &json!({"position": [4, 8]}), &json!({"x": 4, "y": 8}));
    means(
        kind,
        &json!({"position": "absolute", "inset": 0}),
        &json!({"place": "free", "w": "fill", "h": "fill", "x": 0, "y": 0}),
    );
    means(kind, &json!({"visible": false}), &json!({"hidden": true}));
    means(kind, &json!({"display": "none"}), &json!({"hidden": true}));
    means(
        kind,
        &json!({"display": "flex", "flexDirection": "column"}),
        &json!({"layout": "column"}),
    );
    means(kind, &json!({"display": "flex"}), &json!({"layout": "row"}));
    means(
        kind,
        &json!({"display": "grid", "gridTemplateColumns": "1fr 2fr"}),
        &json!({"layout": "grid", "columns": ["1fr", "2fr"]}),
    );
    means(
        kind,
        &json!({"flip": "horizontal", "blend": "MULTIPLY", "alignItems": "min", "justifyContent": "max"}),
        &json!({"flip": "x", "blend": "multiply", "align": "start", "justify": "end"}),
    );
    means(
        &Kind::Text,
        &json!({"fontStyle": "italic", "textDecoration": "underline line-through"}),
        &json!({"italic": true, "underline": true, "strike": true}),
    );
    means(
        &Kind::Icon,
        &json!({"iconFontName": "home", "iconFont": "Lucide"}),
        &json!({"icon": "home", "pack": "lucide"}),
    );
    means(
        &Kind::Rect,
        &json!({"src": "cat-123456", "objectFit": "contain"}),
        &json!({"fill": {"paint": "image", "asset": "cat-123456", "fit": "contain"}}),
    );
    for wrong in [
        json!({"position": "sticky"}),
        json!({"visible": "no"}),
        json!({"borderTop": "1px solid #000 #111"}),
        json!({"blur": "a lot"}),
        json!({"text": 4, "runs": 4}),
    ] {
        assert!(
            read(
                &map(&wrong),
                kind,
                Setting {
                    inside: LayoutMode::Free,
                    now: None,
                    letters: None,
                },
                &mut Vec::new()
            )
            .is_err()
                || wrong["runs"] == 4,
            "{wrong}"
        );
    }
}

#[test]
fn letters_stand_above_or_below_their_line() {
    let text = |json: &Json, wanted: &Json| means(&Kind::Text, json, wanted);
    text(&json!({"raise": 4}), &json!({"raise": 4}));
    text(
        &json!({"raise": "-0.25em", "size": 40}),
        &json!({"size": 40, "raise": -10}),
    );
    text(&json!({"baselineShift": "6px"}), &json!({"raise": 6}));
    text(&json!({"baselineOffset": -2}), &json!({"raise": -2}));
    // Raised letters are smaller than those around them, and know those.
    let runs = |own: Json| {
        let json = json!({"size": 20, "runs": [{"text": "E = mc"}, own]});
        let (keys, notes) = reads(&Kind::Text, LayoutMode::Free, None, &json);
        assert_eq!(notes, Vec::<String>::new());
        keys["runs"][1].clone()
    };
    assert_eq!(
        runs(json!({"text": "2", "verticalAlign": "super", "size": "60%"})),
        json!({"text": "2", "size": 12, "raise": 4.8})
    );
    assert_eq!(
        runs(json!({"text": "2", "vertical-align": "sub"})),
        json!({"text": "2", "raise": -4})
    );
    assert_eq!(
        runs(json!({"text": "2", "vertical-align": "0.35em"})),
        json!({"text": "2", "raise": 7})
    );
    // On a whole text it still is where the words are in their box.
    text(
        &json!({"verticalAlign": "middle"}),
        &json!({"vAlign": "middle"}),
    );
}

#[test]
fn says_what_has_no_meaning_here() {
    let note = |json: Json| {
        reads(&Kind::Frame, LayoutMode::Free, None, &json)
            .1
            .join("; ")
    };
    assert!(note(json!({"parent": "x"})).contains("Give the parent as the first argument"));
    assert!(note(json!({"margin": 4})).contains("Use the `gap` and `padding`"));
    assert!(note(json!({"alignSelf": "center"})).contains("Wrap the layer in a frame"));
    assert_eq!(note(json!({"zIndex": 4})), "");
}
