//
//  Zoba
//  loose.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Understands layers the way agents and people write them from habit.
//!
//! The file has one name for each key and one way to write each value. An
//! agent that has seen a lot of CSS, Figma and Pen will write `borderRadius:
//! "8px"` or `fills: [{type: "SOLID"}]` now and then. Turning that away would
//! cost a whole extra round trip, so everything with one clear meaning is
//! taken. Keys with no meaning here are left out and noted. Values with no
//! clear meaning are errors.

use serde_json::{Value as Json, json};
use zoba_file::{Expected, Fit, Id, JsonMap, Key, Kind, Layer, LayoutMode, Pack, alias};

use crate::{
    css,
    names::{a, did_you_mean},
};

/// What the words about a layer depend on.
#[derive(Clone, Copy)]
pub(crate) struct Setting<'a> {
    /// How the layer around it places it.
    pub inside: LayoutMode,
    /// The layer as it is, when it is there already.
    pub now: Option<&'a Layer>,
    /// How large the letters around it are.
    pub letters: Option<f64>,
}

/// A layer or a change to one, in the file's own words.
#[derive(Debug)]
pub(crate) struct Loose {
    /// The layer's kind, when it was given.
    pub kind: Option<Kind>,
    /// The ID somebody would like it to have.
    pub id: Option<Id>,
    /// Keys to set, or to clear when there is no value.
    pub keys: Vec<(Key, Option<Json>)>,
    /// What goes inside it.
    pub children: Option<Vec<Json>>,
}

/// A radius that is always more than half of any side.
const ROUND: f64 = 9999.0;

/// How far raised and lowered letters stand from their line, as a share of
/// their size, where nothing else is said.
const SUPER: f64 = 0.4;
const SUB: f64 = -0.2;

/// The kind of layer meant by a type's name, and the layout that goes with it.
pub(crate) fn kind_named(name: &str) -> Option<(Kind, Option<&'static str>)> {
    let lower = name.to_lowercase().replace(['_', ' '], "-");
    if let Kind::Other(_) = Kind::from_name(&lower) {
        Some(match lower.as_str() {
            "box" | "div" | "view" | "container" | "section" | "card" | "artboard" | "screen"
            | "stack" | "component" | "auto-layout" => (Kind::Frame, None),
            "row" | "hstack" | "h-stack" => (Kind::Frame, Some("row")),
            "column" | "vstack" | "v-stack" => (Kind::Frame, Some("column")),
            "grid" => (Kind::Frame, Some("grid")),
            "rectangle" | "image" | "img" | "picture" | "photo" => (Kind::Rect, None),
            "circle" | "oval" => (Kind::Ellipse, None),
            "vector" | "shape" => (Kind::Path, None),
            "icon-font" | "iconfont" => (Kind::Icon, None),
            "ref" | "instance" | "component-instance" => (Kind::Use, None),
            "label" | "paragraph" | "heading" | "span" | "p" | "h1" | "h2" | "h3" => {
                (Kind::Text, None)
            }
            "webpage" | "web-page" | "iframe" | "browser" => (Kind::Web, None),
            "sticky" | "sticky-note" => (Kind::Note, None),
            _ => return None,
        })
    } else {
        Some((Kind::from_name(&lower), None))
    }
}

/// The kind of layer some keys describe, when its type was left out.
pub(crate) fn kind_guessed(map: &JsonMap) -> Kind {
    let has = |names: &[&str]| names.iter().any(|name| map.contains_key(*name));
    if has(&["of", "ref"]) {
        Kind::Use
    } else if has(&[
        "children",
        "layout",
        "gap",
        "padding",
        "slot",
        "variants",
        "component",
        "justify",
        "align",
    ]) {
        Kind::Frame
    } else if has(&["text", "content", "characters", "runs"]) {
        Kind::Text
    } else if has(&["icon", "iconName", "iconFontName"]) {
        Kind::Icon
    } else if has(&["d", "geometry", "pathData"]) {
        Kind::Path
    } else if has(&["url"]) {
        Kind::Web
    } else if has(&["sides", "polygonCount"]) {
        Kind::Polygon
    } else if has(&["arc", "hole", "innerRadius"]) {
        Kind::Ellipse
    } else {
        Kind::Rect
    }
}

/// `border-top-width` and `border_top_width` as `borderTopWidth`.
fn camel(name: &str) -> String {
    let mut camel = String::with_capacity(name.len());
    let mut upper = false;
    for letter in name.trim().chars() {
        if matches!(letter, '-' | '_' | ' ') {
            upper = !camel.is_empty();
        } else if upper {
            camel.extend(letter.to_uppercase());
            upper = false;
        } else {
            camel.push(letter);
        }
    }
    camel
}

/// The ID in `json`, which may be a layer an earlier call gave back.
pub(crate) fn id_in(json: &Json) -> Json {
    match json.as_object().and_then(|map| map.get("id")) {
        Some(id @ Json::String(_)) => id.clone(),
        _ => json.clone(),
    }
}

/// Reads what somebody wrote about a layer of this kind.
pub(crate) fn read(
    map: &JsonMap,
    kind: &Kind,
    setting: Setting<'_>,
    notes: &mut Vec<String>,
) -> Result<Loose, Expected> {
    let mut reader = Reader {
        kind,
        setting,
        keys: Vec::new(),
        pieces: Pieces::default(),
        notes,
        map,
    };
    let mut loose = Loose {
        kind: None,
        id: None,
        keys: Vec::new(),
        children: None,
    };
    for (name, json) in map {
        match name.as_str() {
            "type" | "kind" => {
                let word = json.as_str().unwrap_or_default();
                let Some((kind, layout)) = kind_named(word) else {
                    let known: Vec<&str> = Kind::ALL.iter().map(Kind::name).collect();
                    return Err(
                        Expected::new(format!("one of {}", known.join(", ")), json).at(name)
                    );
                };
                if let Some(layout) = layout.filter(|_| !map.contains_key("layout")) {
                    reader.keys.push((Key::Layout, Some(json!(layout))));
                }
                if word == "component" {
                    reader.keys.push((Key::Component, Some(json!(true))));
                }
                loose.kind = Some(kind);
            }
            "id" => {
                loose.id = json.as_str().and_then(|id| id.parse().ok());
                if loose.id.is_none() && setting.now.is_none() && !json.is_null() {
                    reader.note(format!(
                        "an ID is 8 letters and digits, so it can't be {json}. The layer got \
                         another, and its `name` finds it too"
                    ));
                }
            }
            "children" | "layers" if json.is_array() => {
                loose.children = json.as_array().cloned();
            }
            "children" if json.is_null() => loose.children = Some(Vec::new()),
            "in" | "parent" | "layer" => reader.note(format!(
                "`{name}` says nothing here. Give the parent as the first argument, or use `move`"
            )),
            _ => reader.key(name, json).map_err(|error| error.at(name))?,
        }
    }
    reader.join_pieces()?;
    loose.keys = reader.keys;
    Ok(loose)
}

/// Parts of a value that were written as keys of their own.
#[derive(Default)]
struct Pieces {
    /// Top, right, bottom and left.
    padding: [Option<Json>; 4],
    /// Clockwise from the top left.
    radius: [Option<Json>; 4],
    /// Between rows, and between columns.
    gap: [Option<Json>; 2],
    stroke: JsonMap,
    /// Border widths for single sides, from the top clockwise.
    sides: [Option<Json>; 4],
    /// Distances from the left, top, right and bottom.
    inset: [Option<Json>; 4],
    effects: Vec<Json>,
    image: Option<Json>,
    fit: Option<Json>,
}

struct Reader<'a> {
    kind: &'a Kind,
    setting: Setting<'a>,
    keys: Vec<(Key, Option<Json>)>,
    pieces: Pieces,
    notes: &'a mut Vec<String>,
    map: &'a JsonMap,
}

impl Reader<'_> {
    fn note(&mut self, note: String) {
        self.notes.push(note);
    }

    /// The font size that `em` and pixel line heights are measured against.
    fn font_size(&self) -> f64 {
        let given = ["size", "fontSize", "font-size", "font_size"]
            .iter()
            .find_map(|name| self.map.get(*name));
        let around = self.size_around();
        let given = given.and_then(|json| tidy_font_size(json, around).as_f64());
        given.unwrap_or(around).max(0.1)
    }

    /// How large letters are where nobody says so. A size in `em` or percent
    /// is a share of it.
    fn size_around(&self) -> f64 {
        let around = self.setting.letters;
        around
            .or_else(|| self.setting.now?.number(Key::FontSize))
            .unwrap_or(16.0)
    }

    /// The layer's size, for gradients that depend on its shape.
    fn size(&self) -> (f64, f64) {
        let side = |names: [&str; 2], key: Key| {
            let given = names
                .iter()
                .find_map(|name| self.map.get(*name))
                .and_then(Json::as_f64);
            given
                .or_else(|| self.setting.now?.number(key))
                .filter(|side| *side > 0.0)
        };
        match (side(["w", "width"], Key::W), side(["h", "height"], Key::H)) {
            (Some(w), Some(h)) => (w, h),
            _ => (1.0, 1.0),
        }
    }

    /// What a key will hold, going by what was written or what is there now.
    fn base(&self, key: Key) -> Option<Json> {
        match self.keys.iter().rev().find(|(known, _)| *known == key) {
            Some((_, json)) => json.clone(),
            None => self.setting.now?.get(key).map(zoba_file::Value::to_json),
        }
    }

    fn put(&mut self, key: Key, json: Json) {
        self.keys.push((key, Some(json)));
    }

    /// Takes one key, whatever it was called.
    fn key(&mut self, name: &str, json: &Json) -> Result<(), Expected> {
        let camel = camel(name);
        if self.piece(&camel, json)? {
            return Ok(());
        }
        let known = camel
            .parse::<Key>()
            .ok()
            .or_else(|| alias(&camel).and_then(|name| name.parse().ok()));
        let Some(key) = known else {
            let names = Key::ALL.iter().map(|key| key.name());
            self.note(format!(
                "`{name}` isn't a key layers have, so it was left out{}",
                did_you_mean(&camel, names)
            ));
            return Ok(());
        };
        if json.is_null() {
            self.keys.push((key, None));
            return Ok(());
        }
        // A list of runs is what people mean by mixed text.
        if key == Key::Text && json.is_array() {
            let runs = self.runs(json)?;
            self.put(Key::Runs, runs);
            return Ok(());
        }
        // One number for both sides, except where it is the size of letters.
        if camel == "size" && !matches!(self.kind, Kind::Text | Kind::Use | Kind::Other(_)) {
            let (w, h) = match json.as_array().map(Vec::as_slice) {
                Some([w, h]) => (w.clone(), h.clone()),
                _ => (json.clone(), json.clone()),
            };
            let (w, h) = (self.tidy(Key::W, &w)?, self.tidy(Key::H, &h)?);
            self.put(Key::W, w);
            self.put(Key::H, h);
            return Ok(());
        }
        if !key.fits(self.kind) {
            let instead = match (key, self.kind) {
                (
                    Key::Layout
                    | Key::Gap
                    | Key::Padding
                    | Key::Justify
                    | Key::Align
                    | Key::Wrap
                    | Key::Columns,
                    _,
                ) => ". Use a frame to arrange layers",
                (Key::Text, _) => ". Put a text layer in it",
                _ => "",
            };
            self.note(format!(
                "`{name}` does nothing on {}, so it was left out{instead}",
                a(self.kind.name())
            ));
            return Ok(());
        }
        let tidied = self.tidy(key, json)?;
        self.put(key, tidied);
        Ok(())
    }

    /// Takes keys that are only part of a value, or that Zoba says another
    /// way. Gives back whether it was one.
    fn piece(&mut self, name: &str, json: &Json) -> Result<bool, Expected> {
        let em = self.font_size();
        let length = |json: &Json| tidy_length(json, em);
        let sides = |pieces: &mut [Option<Json>; 4], at: &[usize]| {
            for at in at {
                pieces[*at] = Some(length(json));
            }
        };
        match name {
            "paddingTop" => sides(&mut self.pieces.padding, &[0]),
            "paddingRight" | "paddingEnd" => sides(&mut self.pieces.padding, &[1]),
            "paddingBottom" => sides(&mut self.pieces.padding, &[2]),
            "paddingLeft" | "paddingStart" => sides(&mut self.pieces.padding, &[3]),
            "paddingX" | "paddingHorizontal" | "paddingInline" => {
                sides(&mut self.pieces.padding, &[1, 3]);
            }
            "paddingY" | "paddingVertical" | "paddingBlock" => {
                sides(&mut self.pieces.padding, &[0, 2]);
            }
            "borderTopLeftRadius" | "topLeftRadius" => sides(&mut self.pieces.radius, &[0]),
            "borderTopRightRadius" | "topRightRadius" => sides(&mut self.pieces.radius, &[1]),
            "borderBottomRightRadius" | "bottomRightRadius" => sides(&mut self.pieces.radius, &[2]),
            "borderBottomLeftRadius" | "bottomLeftRadius" => sides(&mut self.pieces.radius, &[3]),
            "rowGap" | "gapY" | "verticalGap" => self.pieces.gap[0] = Some(length(json)),
            "columnGap" | "gapX" | "horizontalGap" => self.pieces.gap[1] = Some(length(json)),
            "strokeWidth" | "strokeWeight" | "strokeThickness" | "borderWidth" => {
                self.pieces
                    .stroke
                    .insert("width".into(), tidy_lengths(json, em));
            }
            "strokeColor" | "borderColor" => {
                self.pieces.stroke.insert("paint".into(), json.clone());
            }
            "strokeAlign" | "strokeAlignment" | "strokePosition" => {
                self.pieces.stroke.insert("align".into(), lower(json));
            }
            "strokeDash" | "strokeDasharray" | "strokeDashes" | "dashPattern" => {
                self.pieces.stroke.insert("dash".into(), tidy_dash(json));
            }
            "strokeCap" | "strokeLinecap" => {
                self.pieces.stroke.insert("cap".into(), lower(json));
            }
            "strokeJoin" | "strokeLinejoin" => {
                self.pieces.stroke.insert("join".into(), lower(json));
            }
            "borderStyle" => {
                if let Some(Json::Object(border)) = json
                    .as_str()
                    .and_then(|style| css::border(&format!("{style} #000")))
                {
                    self.pieces
                        .stroke
                        .extend(border.into_iter().filter(|(key, _)| key != "paint"));
                }
            }
            "borderTop" => self.side(0, json)?,
            "borderRight" => self.side(1, json)?,
            "borderBottom" => self.side(2, json)?,
            "borderLeft" => self.side(3, json)?,
            "left" => self.pieces.inset[0] = Some(length(json)),
            "top" => self.pieces.inset[1] = Some(length(json)),
            "right" => self.pieces.inset[2] = Some(length(json)),
            "bottom" => self.pieces.inset[3] = Some(length(json)),
            "inset" => self.pieces.inset = [0; 4].map(|_| Some(length(json))),
            "position" if json.is_object() || json.is_array() => {
                let part =
                    |name: &str, at: usize| json.get(name).or_else(|| json.get(at)).map(&length);
                let (x, y) = (part("x", 0), part("y", 1));
                self.keys.extend(x.map(|x| (Key::X, Some(x))));
                self.keys.extend(y.map(|y| (Key::Y, Some(y))));
            }
            "position" | "layoutPosition" | "layoutPositioning" => {
                match json.as_str().map(str::to_lowercase).as_deref() {
                    Some("absolute" | "fixed" | "free") => self.put(Key::Place, json!("free")),
                    Some("relative" | "static" | "auto" | "flow") => {
                        self.put(Key::Place, json!("flow"));
                    }
                    None => self.keys.push((Key::Place, None)),
                    Some(_) => return Err(Expected::new("\"free\"", json)),
                }
            }
            // Pen's sign that somebody is still at work on something.
            "placeholder" if json.is_boolean() => {}
            "visible" | "enabled" => {
                let shown = json
                    .as_bool()
                    .ok_or_else(|| Expected::new("true or false", json))?;
                self.put(Key::Hidden, json!(!shown));
            }
            "display" => match json.as_str() {
                Some("none") => self.put(Key::Hidden, json!(true)),
                Some("flex" | "inline-flex")
                    if !["layout", "flexDirection", "flex-direction", "direction"]
                        .iter()
                        .any(|name| self.map.contains_key(*name)) =>
                {
                    self.put(Key::Layout, json!("row"));
                }
                Some("grid") => self.put(Key::Layout, json!("grid")),
                _ => {}
            },
            "flex" | "flexGrow" | "grow" => {
                let grows = json.as_f64().is_none_or(|share| share > 0.0) && *json != json!("none");
                let key = if self.setting.inside == LayoutMode::Column {
                    Key::H
                } else {
                    Key::W
                };
                if grows {
                    self.put(key, json!("fill"));
                }
            }
            "alignSelf" => {
                if *json == json!("stretch") {
                    let key = if self.setting.inside == LayoutMode::Column {
                        Key::W
                    } else {
                        Key::H
                    };
                    self.put(key, json!("fill"));
                } else {
                    self.note("there is no `alignSelf`, so it was left out. Wrap the layer in a frame with its own `align`".into());
                }
            }
            "margin" | "marginTop" | "marginRight" | "marginBottom" | "marginLeft" | "marginX"
            | "marginY" => {
                self.note(format!("there is no `{name}`, so it was left out. Use the `gap` and `padding` of the frame around it"));
            }
            "src" | "image" | "imageUrl" | "backgroundImage" => {
                if json
                    .as_str()
                    .is_some_and(|words| words.contains("gradient("))
                {
                    let fill = self.tidy(Key::Fill, json)?;
                    self.put(Key::Fill, fill);
                } else {
                    self.pieces.image = Some(id_in(json));
                }
            }
            "objectFit" | "imageFit" | "backgroundSize" => self.pieces.fit = Some(lower(json)),
            "boxShadow" | "dropShadow" | "shadow" | "filter" | "backdropFilter" | "blur"
            | "backgroundBlur" | "backdropBlur" => {
                let effects = self.effects_from(name, json)?;
                self.pieces.effects.extend(effects);
            }
            "fontStyle" => self.put(
                Key::Italic,
                json!(matches!(json.as_str(), Some("italic" | "oblique"))),
            ),
            "textDecoration" | "textDecorationLine" => {
                let words = json.as_str().unwrap_or_default().to_lowercase();
                self.put(Key::Underline, json!(words.contains("underline")));
                self.put(Key::Strike, json!(words.contains("through")));
            }
            "verticalAlign" | "baselineShift" => return Ok(self.raise(json)),
            "iconName" | "iconFontName" => {
                let icon = self.tidy(Key::Icon, json)?;
                self.put(Key::Icon, icon);
            }
            "iconFontFamily" | "iconFont" => {
                let pack = self.tidy(Key::Pack, json)?;
                self.put(Key::Pack, pack);
            }
            "icon" if *self.kind == Kind::Icon => {
                if let Some((pack, icon)) = json
                    .as_str()
                    .and_then(|name| name.split_once([':', '/']))
                    .and_then(|(pack, icon)| Some((Pack::from_word(pack)?, icon)))
                {
                    self.put(Key::Pack, json!(pack.word()));
                    self.put(Key::Icon, json!(icon));
                } else {
                    return Ok(false);
                }
            }
            // Zoba works this out from the width and height.
            "textGrowth" | "textAutoResize" | "boxSizing" | "zIndex"
                if json.is_string() || json.is_number() => {}
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Takes how far up letters stand, the way CSS says it for those in a line.
    /// Gives back whether that was it.
    fn raise(&mut self, json: &Json) -> bool {
        let em = self.font_size();
        let share = match json.as_str() {
            Some("super" | "superscript") => Some(SUPER),
            Some("sub" | "subscript") => Some(SUB),
            _ => None,
        };
        let length = || {
            let own = json.as_str().and_then(|own| css::length(own, em));
            own.or_else(|| json.as_f64())
        };
        let raise = share.map(|own| own * em).or_else(length);
        if let Some(raise) = raise {
            self.put(Key::Raise, json!((raise * 100.0).round() / 100.0));
        }
        raise.is_some()
    }

    fn side(&mut self, at: usize, json: &Json) -> Result<(), Expected> {
        let border = match json.as_str() {
            Some("none" | "0") => json!({"width": 0}),
            Some(words) => css::border(words)
                .ok_or_else(|| Expected::new("a border such as \"1px solid #DDD\"", json))?,
            None => json!({"width": json}),
        };
        self.pieces.sides[at] = Some(border.get("width").cloned().unwrap_or_else(|| json!(1)));
        if let Some(paint) = border.get("paint") {
            self.pieces
                .stroke
                .entry("paint")
                .or_insert_with(|| paint.clone());
        }
        Ok(())
    }

    /// Puts parts of values into the values they belong to.
    fn join_pieces(&mut self) -> Result<(), Expected> {
        let pieces = std::mem::take(&mut self.pieces);
        if let Some(padding) = patched(self.base(Key::Padding), pieces.padding) {
            self.take(Key::Padding, padding);
        }
        if let Some(radius) = patched(self.base(Key::Radius), pieces.radius) {
            self.take(Key::Radius, radius);
        }
        if pieces.gap.iter().any(Option::is_some) {
            let base = self.base(Key::Gap).unwrap_or_else(|| json!(0));
            let [row, column] = pieces.gap;
            let old = |at: usize| base.get(at).unwrap_or(&base).clone();
            let gap = json!([
                row.unwrap_or_else(|| old(0)),
                column.unwrap_or_else(|| old(1))
            ]);
            self.take(Key::Gap, gap);
        }
        let mut stroke = pieces.stroke;
        if pieces.sides.iter().any(Option::is_some) {
            let base = stroke.get("width").cloned();
            stroke.extend(patched(base, pieces.sides).map(|width| ("width".to_owned(), width)));
        }
        if !stroke.is_empty() {
            self.join_stroke(stroke)?;
        }
        self.join_inset(pieces.inset);
        if !pieces.effects.is_empty() {
            let mut effects = pieces.effects;
            // Added to what was written, but not to what is there already, or
            // setting a shadow twice would give two.
            if let Some((_, Some(written))) =
                self.keys.iter().rev().find(|(key, _)| *key == Key::Effects)
            {
                effects.splice(0..0, listed(written));
            }
            self.take(Key::Effects, Json::Array(effects));
        }
        if let Some(image) = pieces.image {
            let mut paint = json!({"paint": "image", "asset": image});
            if let Some(fit) = pieces
                .fit
                .as_ref()
                .and_then(Json::as_str)
                .and_then(Fit::from_word)
            {
                paint["fit"] = json!(fit.word());
            }
            let mut fills = self
                .keys
                .iter()
                .rev()
                .find(|(key, _)| *key == Key::Fill)
                .and_then(|(_, fill)| fill.clone())
                .map_or_default(|fill| listed(&fill));
            fills.push(paint);
            self.take(Key::Fill, Json::Array(fills));
        } else if let Some(fit) = pieces.fit
            && let Some(mut fill) = self.base(Key::Fill)
        {
            let image = if fill.is_array() {
                fill.as_array_mut()
                    .and_then(|fills| fills.iter_mut().find(|fill| fill["paint"] == "image"))
            } else {
                Some(&mut fill).filter(|fill| fill["paint"] == "image")
            };
            if let Some(image) = image {
                image["fit"] = fit;
                self.take(Key::Fill, fill);
            }
        }
        Ok(())
    }

    /// Adds a value that was put together from pieces, when the layer can have it.
    fn take(&mut self, key: Key, json: Json) {
        if key.fits(self.kind) {
            self.put(key, json);
        } else {
            self.note(format!(
                "`{key}` does nothing on {}, so it was left out",
                a(self.kind.name())
            ));
        }
    }

    fn join_stroke(&mut self, pieces: JsonMap) -> Result<(), Expected> {
        let mut stroke = match self.base(Key::Stroke) {
            Some(Json::Array(strokes)) => strokes.first().cloned().unwrap_or_else(|| json!({})),
            Some(Json::Object(stroke)) if !is_paint(&stroke) => Json::Object(stroke),
            Some(paint) => json!({"paint": paint}),
            None => json!({}),
        };
        for (key, value) in pieces {
            stroke[&key] = value;
        }
        if stroke.get("paint").is_none() {
            stroke["paint"] = json!("#000000");
        }
        let stroke = self.tidy(Key::Stroke, &stroke)?;
        self.take(Key::Stroke, stroke);
        Ok(())
    }

    /// CSS places a layer by its distance from each side. Zoba has a pinned
    /// side and a distance, or `fill` with the same distance on both sides.
    fn join_inset(&mut self, inset: [Option<Json>; 4]) {
        if inset.iter().all(Option::is_none) {
            return;
        }
        let [left, top, right, bottom] = inset;
        let mut pin = ["left", "top"];
        for (at, (near, far, x, w)) in
            [(left, right, Key::X, Key::W), (top, bottom, Key::Y, Key::H)]
                .into_iter()
                .enumerate()
        {
            match (near, far) {
                (Some(near), Some(far)) => {
                    if near != far {
                        self.note(format!("the distances from both sides differ, so `{w}` fills the space with {near} on each side"));
                    }
                    self.put(x, near);
                    self.put(w, json!("fill"));
                }
                (Some(near), None) => self.put(x, near),
                (None, Some(far)) => {
                    pin[at] = ["right", "bottom"][at];
                    self.put(x, far);
                }
                (None, None) => {}
            }
        }
        if pin != ["left", "top"]
            || self
                .setting
                .now
                .is_some_and(|now| now.get(Key::Pin).is_some())
        {
            self.put(Key::Pin, json!(pin));
        }
        if self.setting.inside != LayoutMode::Free {
            self.put(Key::Place, json!("free"));
        }
    }

    /// Puts a value for a key into the form the file uses.
    fn tidy(&mut self, key: Key, json: &Json) -> Result<Json, Expected> {
        let em = self.font_size();
        if json
            .as_str()
            .is_some_and(|words| words.starts_with('$') && words.len() > 1)
            && key != Key::Text
        {
            return Ok(json.clone());
        }
        Ok(match key {
            Key::X
            | Key::Y
            | Key::MinW
            | Key::MaxW
            | Key::MinH
            | Key::MaxH
            | Key::Tracking
            | Key::Raise
            | Key::Lines
            | Key::Sides
            | Key::Zoom => tidy_length(json, em),
            Key::FontSize => tidy_font_size(json, self.size_around()),
            Key::Rotate => json
                .as_str()
                .and_then(css::angle)
                .map_or_else(|| json.clone(), |angle| json!(angle)),
            Key::LineHeight => tidy_line_height(json, em),
            Key::Opacity | Key::Hole => match json
                .as_str()
                .and_then(css::fraction)
                .or_else(|| json.as_f64())
            {
                // Nothing is more than fully solid, so 50 can only be a percent.
                Some(value) if value > 1.0 && value <= 100.0 => json!(value / 100.0),
                Some(value) => json!(value),
                None => json.clone(),
            },
            Key::W | Key::H => tidy_size(json)?,
            Key::Pin => tidy_pin(json),
            Key::Pack => {
                let pack = |word: &str| {
                    Pack::from_word(word).or_else(|| Pack::from_word(&word.to_lowercase()))
                };
                json.as_str()
                    .and_then(pack)
                    .map_or_else(|| json.clone(), |pack| json!(pack.word()))
            }
            Key::Gap | Key::Padding => tidy_lengths(json, em),
            Key::Radius => tidy_radius(json, em),
            Key::Columns => json
                .as_str()
                .and_then(css::columns)
                .unwrap_or_else(|| json.clone()),
            Key::Fill => tidy_fills(json, self.size())?,
            Key::Stroke => match json {
                Json::Array(strokes) => strokes
                    .iter()
                    .map(|stroke| tidy_stroke(stroke, self.size(), em))
                    .collect::<Result<Vec<_>, _>>()?
                    .into(),
                _ => tidy_stroke(json, self.size(), em)?,
            },
            Key::Effects => {
                let effects = match json {
                    Json::Array(effects) => effects
                        .iter()
                        .map(tidy_effect)
                        .collect::<Result<Vec<_>, _>>()?
                        .concat(),
                    _ => tidy_effect(json)?,
                };
                Json::Array(effects)
            }
            Key::Runs => self.runs(json)?,
            Key::Text => match json {
                Json::Bool(on) => json!(on.to_string()),
                _ => json.clone(),
            },
            Key::Component
            | Key::Hidden
            | Key::Locked
            | Key::Clip
            | Key::Mask
            | Key::Wrap
            | Key::Slot
            | Key::Italic
            | Key::Underline
            | Key::Strike => tidy_toggle(json),
            Key::Of | Key::Asset | Key::Replaces => id_in(json),
            Key::Font => match json.as_str() {
                Some(fonts) => json!(
                    fonts
                        .split(',')
                        .next()
                        .unwrap_or(fonts)
                        .trim()
                        .trim_matches(['"', '\''])
                ),
                None => json.clone(),
            },
            Key::Features => match json.as_str() {
                Some(tag) => json!([tag]),
                None => json.clone(),
            },
            Key::Box | Key::Scroll | Key::Arc => match json.as_str() {
                Some(words) => words
                    .split([' ', ','])
                    .filter(|word| !word.is_empty())
                    .map(|word| {
                        css::length(word, em).map_or_else(|| json!(word), |number| json!(number))
                    })
                    .collect(),
                None => json.clone(),
            },
            Key::Name | Key::About | Key::Link | Key::Url | Key::Data if json.is_number() => {
                json!(json.to_string())
            }
            Key::Layout => match lower(json).as_str() {
                Some("flex" | "flex-row" | "horizontal" | "inline-flex") => json!("row"),
                Some("flex-col" | "flex-column" | "vertical" | "block") => json!("column"),
                Some(word) => json!(word),
                None => json.clone(),
            },
            Key::Justify
            | Key::Align
            | Key::TextAlign
            | Key::VAlign
            | Key::Case
            | Key::Blend
            | Key::Flip
            | Key::Combine
            | Key::Rule
            | Key::Device => match lower(json).as_str() {
                Some("min") => json!("start"),
                Some("max") => json!("end"),
                Some("normal" | "none") if key == Key::Align => json!("start"),
                Some("horizontal") if key == Key::Flip => json!("x"),
                Some("vertical") if key == Key::Flip => json!("y"),
                Some(word) => json!(word),
                None => json.clone(),
            },
            _ => json.clone(),
        })
    }

    /// Text with mixed styles, where a plain string is a run with none.
    fn runs(&mut self, json: &Json) -> Result<Json, Expected> {
        let items = json.as_array().ok_or_else(|| Expected::new("a list of runs, such as [{\"text\":\"Due \"},{\"text\":\"Friday\",\"weight\":700}]", json))?;
        let size = self.font_size();
        let mut runs = Vec::with_capacity(items.len());
        for (index, item) in items.iter().enumerate() {
            let Some(map) = item.as_object() else {
                runs.push(json!({"text": item.as_str().map_or_else(|| item.to_string(), ToOwned::to_owned)}));
                continue;
            };
            let mut map = map.clone();
            let text = ["text", "content", "characters"]
                .iter()
                .find_map(|name| map.shift_remove(*name))
                .unwrap_or_default();
            let loose = read(
                &map,
                &Kind::Text,
                Setting {
                    inside: LayoutMode::Free,
                    now: None,
                    letters: Some(size),
                },
                self.notes,
            )
            .map_err(|error| error.item(index))?;
            let mut run = json!({"text": text});
            for (key, value) in loose.keys {
                if let Some(value) = value {
                    run[key.name()] = value;
                }
            }
            runs.push(run);
        }
        Ok(Json::Array(runs))
    }

    fn effects_from(&self, name: &str, json: &Json) -> Result<Vec<Json>, Expected> {
        let kind = if matches!(name, "backdropFilter" | "backgroundBlur" | "backdropBlur") {
            "backdrop-blur"
        } else {
            "blur"
        };
        if let Some(radius) = json.as_f64() {
            return Ok(vec![json!({"effect": kind, "radius": radius})]);
        }
        match json.as_str() {
            Some("none") => Ok(Vec::new()),
            Some(words) if words.starts_with("blur(") => {
                let radius = css::blur(words)
                    .ok_or_else(|| Expected::new("a blur such as \"blur(12px)\"", json))?;
                Ok(vec![json!({"effect": kind, "radius": radius})])
            }
            Some(words) if !name.ends_with("lur") && !name.ends_with("ilter") => {
                css::shadows(words)
                    .ok_or_else(|| Expected::new("a shadow such as \"0 4px 16px #0000001F\"", json))
            }
            Some(words) if name.ends_with("lur") => match css::length(words, self.font_size()) {
                Some(radius) => Ok(vec![json!({"effect": kind, "radius": radius})]),
                None => Err(Expected::new("a radius", json)),
            },
            Some(_) => Err(Expected::new("a blur such as \"blur(12px)\"", json)),
            None => match json {
                Json::Array(effects) => effects
                    .iter()
                    .map(tidy_effect)
                    .collect::<Result<Vec<_>, _>>()
                    .map(|all| all.concat()),
                _ => tidy_effect(json),
            },
        }
    }
}

/// `base` as four values with some of them changed, or `None` when none are.
fn patched(base: Option<Json>, pieces: [Option<Json>; 4]) -> Option<Json> {
    if pieces.iter().all(Option::is_none) {
        return None;
    }
    let base = base.unwrap_or_else(|| json!(0));
    let old = match base.as_array().map(Vec::as_slice) {
        Some([y, x]) => [y, x, y, x].map(Clone::clone),
        Some([a, b, c, d]) => [a, b, c, d].map(Clone::clone),
        _ => [&base; 4].map(Clone::clone),
    };
    Some(
        old.into_iter()
            .zip(pieces)
            .map(|(old, new)| new.unwrap_or(old))
            .collect(),
    )
}

/// A list, or a list of one.
fn listed(json: &Json) -> Vec<Json> {
    json.as_array()
        .cloned()
        .unwrap_or_else(|| vec![json.clone()])
}

/// Words the way the file writes them: small letters, with dashes, so
/// `softLight` and `SOFT_LIGHT` are both `soft-light`.
fn lower(json: &Json) -> Json {
    let Some(word) = json.as_str().filter(|word| !word.starts_with('$')) else {
        return json.clone();
    };
    let mut lower = String::with_capacity(word.len());
    let mut after_small = false;
    for letter in word.trim().chars() {
        if letter.is_uppercase() && after_small {
            lower.push('-');
        }
        after_small = letter.is_lowercase();
        if letter == '_' {
            lower.push('-');
        } else {
            lower.extend(letter.to_lowercase());
        }
    }
    json!(lower)
}

fn tidy_length(json: &Json, em: f64) -> Json {
    json.as_str()
        .and_then(|words| css::length(words, em))
        .map_or_else(|| json.clone(), |length| json!(length))
}

/// The size of letters, with `around` for the size of those around them.
fn tidy_font_size(json: &Json, around: f64) -> Json {
    let share = json.as_str().filter(|words| words.trim().ends_with('%'));
    match share.and_then(css::fraction) {
        Some(share) => json!(share * around),
        None => tidy_length(json, around),
    }
}

/// Both sides, in either order, or together as in `"bottom-right"`.
fn tidy_pin(json: &Json) -> Json {
    let words: Vec<String> = match json {
        Json::String(words) => words
            .split(['-', ' ', ','])
            .map(str::to_lowercase)
            .collect(),
        Json::Array(words) => words
            .iter()
            .filter_map(Json::as_str)
            .map(str::to_lowercase)
            .collect(),
        Json::Object(map) => ["x", "y"]
            .iter()
            .filter_map(|side| map.get(*side)?.as_str())
            .map(str::to_lowercase)
            .collect(),
        _ => return json.clone(),
    };
    let has = |side: &str| words.iter().any(|word| word == side);
    let middle = has("center") || has("middle");
    let side = |first: &'static str, last: &'static str, between: &'static str| {
        if has(first) {
            Some(first)
        } else if has(last) {
            Some(last)
        } else {
            middle.then_some(between)
        }
    };
    let known = ["left", "right", "top", "bottom", "center", "middle"];
    match (
        side("left", "right", "center"),
        side("top", "bottom", "middle"),
    ) {
        (None, None) => json.clone(),
        _ if words.iter().any(|word| !known.contains(&word.as_str())) => json.clone(),
        (x, y) => json!([x.unwrap_or("left"), y.unwrap_or("top")]),
    }
}

/// One length or several, written as a number, a list, `"8px 16px"` or an
/// object with a name for each side.
fn tidy_lengths(json: &Json, em: f64) -> Json {
    match json {
        Json::String(words) => {
            let parts = css::split(words, ' ');
            if parts.len() > 1 {
                return parts
                    .iter()
                    .map(|part| tidy_length(&json!(part), em))
                    .collect();
            }
            tidy_length(json, em)
        }
        Json::Array(items) => items.iter().map(|item| tidy_length(item, em)).collect(),
        Json::Object(map) => {
            let part = |names: &[&str]| {
                names
                    .iter()
                    .find_map(|name| map.get(*name))
                    .map_or_else(|| json!(0), |json| tidy_length(json, em))
            };
            if map.contains_key("row") || map.contains_key("column") {
                return json!([part(&["row"]), part(&["column"])]);
            }
            json!([
                part(&["top", "y", "vertical", "topLeft"]),
                part(&["right", "x", "horizontal", "topRight"]),
                part(&["bottom", "y", "vertical", "bottomRight"]),
                part(&["left", "x", "horizontal", "bottomLeft"])
            ])
        }
        _ => json.clone(),
    }
}

fn tidy_radius(json: &Json, em: f64) -> Json {
    match json.as_str() {
        Some("full" | "round" | "pill" | "circle" | "50%" | "100%") => json!(ROUND),
        // CSS lists corners the way it lists sides. Two are the diagonals.
        Some(words) if css::split(words, ' ').len() == 2 => {
            let parts = tidy_lengths(json, em);
            json!([parts[0], parts[1], parts[0], parts[1]])
        }
        _ => tidy_lengths(json, em),
    }
}

fn tidy_dash(json: &Json) -> Json {
    match json {
        Json::Number(length) => json!([length, length]),
        Json::String(words) => words
            .split([' ', ','])
            .filter(|word| !word.is_empty())
            .map(|word| tidy_length(&json!(word), 16.0))
            .collect(),
        _ => json.clone(),
    }
}

fn tidy_line_height(json: &Json, em: f64) -> Json {
    match json {
        Json::String(words) if words == "normal" || words == "auto" => json!(0),
        Json::String(words) if words.ends_with('%') => {
            css::fraction(words).map_or_else(|| json.clone(), |lines| json!(lines))
        }
        Json::String(words) if words.ends_with("px") || words.ends_with("em") => {
            css::length(words, em).map_or_else(|| json.clone(), |height| json!(height / em))
        }
        Json::String(words) => words
            .parse::<f64>()
            .map_or_else(|_| json.clone(), |lines| json!(lines)),
        // Nobody spaces lines 20 lines apart, so it must be in pixels.
        Json::Number(_) => match json.as_f64() {
            Some(height) if height > 5.0 => json!(height / em),
            _ => json.clone(),
        },
        _ => json.clone(),
    }
}

fn tidy_size(json: &Json) -> Result<Json, Expected> {
    let Some(words) = json.as_str() else {
        return Ok(json.clone());
    };
    let words = words.trim().to_lowercase();
    // Pen writes what to use when the size can't be worked out in brackets.
    let word = words.split('(').next().unwrap_or(&words);
    Ok(match word {
        "fill" | "fill_container" | "fill-container" | "100%" | "stretch" | "1fr" | "full"
        | "100vw" | "100vh" => json!("fill"),
        "hug" | "fit_content" | "fit-content" | "auto" | "max-content" | "min-content"
        | "hug_contents" => json!("hug"),
        _ if word.ends_with('%') => {
            return Err(Expected::new(
                "a number, \"hug\" or \"fill\". For a share of the space, use a grid with columns such as [\"1fr\",\"2fr\"]",
                json,
            ));
        }
        _ => tidy_length(&json!(words), 16.0),
    })
}

fn tidy_toggle(json: &Json) -> Json {
    match json {
        Json::String(word) => match word.as_str() {
            "true" | "yes" | "on" | "wrap" | "hidden" | "clip" | "italic" => json!(true),
            "false" | "no" | "off" | "nowrap" | "visible" | "none" | "normal" => json!(false),
            _ => json.clone(),
        },
        Json::Number(number) => json!(number.as_f64() != Some(0.0)),
        // Pen lists what a slot is meant for. Any list means it is one.
        Json::Array(_) => json!(true),
        _ => json.clone(),
    }
}

/// A colour as text, or as Figma's red, green, blue and alpha from 0 to 1.
fn tidy_color(json: &Json) -> Json {
    let Some(map) = json.as_object() else {
        return json.clone();
    };
    let part = |name: &str| map.get(name).and_then(Json::as_f64);
    let (Some(r), Some(g), Some(b)) = (part("r"), part("g"), part("b")) else {
        return json.clone();
    };
    let most = if r.max(g).max(b) > 1.0 { 255.0 } else { 1.0 };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped first"
    )]
    let byte = |value: f64| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    let color = format!(
        "#{:02X}{:02X}{:02X}",
        byte(r / most),
        byte(g / most),
        byte(b / most)
    );
    match part("a").map(byte).filter(|alpha| *alpha < 255) {
        Some(alpha) => json!(format!("{color}{alpha:02X}")),
        None => json!(color),
    }
}

fn tidy_fills(json: &Json, size: (f64, f64)) -> Result<Json, Expected> {
    match json {
        Json::Array(fills) => {
            let mut tidied = Vec::with_capacity(fills.len());
            for (index, fill) in fills.iter().enumerate() {
                tidied.extend(tidy_fill(fill, size).map_err(|error| error.item(index))?);
            }
            Ok(Json::Array(tidied))
        }
        Json::String(words) if words.contains("gradient(") || words.starts_with("url(") => {
            // CSS puts the first one on top.
            let mut fills = css::split(words, ',')
                .into_iter()
                .map(|part| tidy_fill(&json!(part), size))
                .collect::<Result<Vec<_>, _>>()?
                .concat();
            fills.reverse();
            Ok(if fills.len() == 1 {
                fills.remove(0)
            } else {
                Json::Array(fills)
            })
        }
        _ => {
            let mut fills = tidy_fill(json, size)?;
            Ok(if fills.len() == 1 {
                fills.remove(0)
            } else {
                Json::Array(fills)
            })
        }
    }
}

fn tidy_fill(json: &Json, size: (f64, f64)) -> Result<Vec<Json>, Expected> {
    const WANTED: &str = "a colour, or a paint such as {\"paint\":\"linear\",\"stops\":[[\"#2F9E80\",0],[\"#17231F\",1]]}";
    if let Some(words) = json.as_str() {
        let words = words.trim();
        if words.is_empty() || words == "none" {
            return Ok(Vec::new());
        }
        if words.contains("gradient(") {
            return css::gradient(words, size)
                .map(|fill| vec![fill])
                .ok_or_else(|| {
                    Expected::new(
                        "a gradient such as \"linear-gradient(135deg, #2F9E80, #17231F)\"",
                        json,
                    )
                });
        }
        if let Some(asset) = words
            .strip_prefix("url(")
            .and_then(|rest| rest.strip_suffix(')'))
        {
            return Ok(vec![
                json!({"paint": "image", "asset": asset.trim().trim_matches(['"', '\''])}),
            ]);
        }
        return Ok(vec![json!(words)]);
    }
    let Some(map) = json.as_object() else {
        return Err(Expected::new(WANTED, json));
    };
    if map.contains_key("r") {
        return Ok(vec![tidy_color(json)]);
    }
    let word = |name: &str| {
        map.get(name)
            .and_then(Json::as_str)
            .map(|word| word.to_lowercase().replace(['_', ' '], "-"))
    };
    let kind = word("paint").or_else(|| word("type"));
    let kind = kind
        .as_deref()
        .map(|kind| kind.strip_prefix("gradient-").unwrap_or(kind))
        .map(|kind| kind.strip_suffix("-gradient").unwrap_or(kind));
    let mut paint = JsonMap::new();
    let first = |names: &[&str]| names.iter().find_map(|name| map.get(*name)).cloned();
    match kind {
        Some("gradient" | "linear" | "radial" | "angular" | "conic") => {
            let shape = if kind == Some("gradient") {
                word("gradientType").unwrap_or_else(|| "linear".into())
            } else {
                kind.unwrap_or_default().to_owned()
            };
            let shape = if shape == "conic" {
                "angular"
            } else {
                shape.as_str()
            };
            paint.insert("paint".into(), json!(shape));
            let stops = first(&["stops", "colors", "gradientStops"]).ok_or_else(|| {
                Expected::missing("a list such as [[\"#2F9E80\",0],[\"#17231F\",1]]").at("stops")
            })?;
            let angle = map.get("angle").map(|json| {
                let angle = json.as_str().and_then(css::angle);
                angle.map_or_else(|| json.clone(), |angle| json!(angle))
            });
            // Pen turns gradients the other way from CSS, starts at the bottom
            // and stretches them over the layer, which shows once it is turned.
            let is_pens = map.contains_key("gradientType") || map.contains_key("rotation");
            let turned = (is_pens && angle.is_none()).then(|| {
                let turned = map.get("rotation").and_then(Json::as_f64);
                (-turned.unwrap_or(0.0)).rem_euclid(360.0)
            });
            let ends = (first(&["from", "start"]), first(&["to", "end"]));
            let has_ends = ends.0.is_some() || ends.1.is_some();
            let shows_after = if shape == "linear" { 90.0 } else { 180.0 };
            let is_stretched = turned.is_some_and(|turned| turned % shows_after != 0.0);
            let stretch =
                first(&["stretch"]).or_else(|| (is_stretched && !has_ends).then(|| json!(true)));
            if shape == "linear" {
                let line = match (turned, angle.and_then(|angle| angle.as_f64())) {
                    (Some(turned), _) if !has_ends => {
                        let part = |key: &str, side: &str, otherwise: f64| {
                            let own = map.get(key).and_then(|json| json.get(side));
                            own.and_then(Json::as_f64).unwrap_or(otherwise)
                        };
                        let middle = [part("center", "x", 0.5), part("center", "y", 0.5)];
                        css::stretched_line(turned, middle, part("size", "height", 1.0))
                    }
                    (_, Some(angle)) => css::gradient_line(angle, size),
                    _ => ([0.5, 0.0], [0.5, 1.0]),
                };
                let end = |given: Option<Json>, otherwise: [f64; 2]| {
                    given.map_or_else(|| json!(otherwise), |point| tidy_point(&point))
                };
                paint.insert("from".into(), end(ends.0, line.0));
                paint.insert("to".into(), end(ends.1, line.1));
            } else {
                paint.extend(first(&["at", "center"]).map(|at| ("at".to_owned(), tidy_point(&at))));
                paint.extend(first(&["size", "radius"]).map(|size| {
                    let size = if size.is_number() {
                        json!([size, size])
                    } else {
                        tidy_point(&size)
                    };
                    ("size".to_owned(), size)
                }));
                let turned = turned.filter(|turned| *turned != 0.0);
                paint.extend(
                    angle
                        .or_else(|| turned.map(|turned| json!(turned)))
                        .map(|angle| ("angle".to_owned(), angle)),
                );
            }
            paint.extend(stretch.map(|stretch| ("stretch".to_owned(), stretch)));
            paint.insert("stops".into(), tidy_stops(&stops)?);
        }
        Some("solid" | "color") => {
            paint.insert("paint".into(), json!("solid"));
            paint.extend(
                first(&["color", "value"]).map(|color| ("color".to_owned(), tidy_color(&color))),
            );
        }
        Some("image") => {
            paint.insert("paint".into(), json!("image"));
            paint.extend(
                first(&["asset", "src", "url", "image", "id"])
                    .map(|asset| ("asset".to_owned(), id_in(&asset))),
            );
            paint.extend(
                first(&["fit", "mode", "objectFit", "scaleMode"])
                    .map(|fit| ("fit".to_owned(), lower(&fit))),
            );
            paint.extend(first(&["crop"]).map(|crop| ("crop".to_owned(), crop)));
        }
        _ => {
            paint.clone_from(map);
            if !paint.contains_key("paint") {
                paint.shift_remove("type");
                paint.shift_insert(0, "paint".into(), json!(kind));
            }
        }
    }
    for (name, value) in map {
        match name.as_str() {
            "opacity" => {
                let value = value
                    .as_str()
                    .and_then(css::fraction)
                    .map_or_else(|| value.clone(), |value| json!(value));
                paint.insert("opacity".into(), value);
            }
            "blend" | "blendMode" => {
                paint.insert("blend".into(), lower(value));
            }
            "hidden" => {
                paint.insert("hidden".into(), value.clone());
            }
            "enabled" | "visible" if value.is_boolean() => {
                paint.shift_remove(name);
                paint.insert("hidden".into(), json!(*value == json!(false)));
            }
            _ => {}
        }
    }
    Ok(vec![Json::Object(paint)])
}

fn tidy_point(json: &Json) -> Json {
    let part = |names: [&str; 2]| {
        names
            .iter()
            .find_map(|name| json.get(*name))
            .cloned()
            .unwrap_or_else(|| json!(0.5))
    };
    if json.is_object() {
        json!([part(["x", "width"]), part(["y", "height"])])
    } else {
        json.clone()
    }
}

/// Colours as `[colour, place]`, `{color, position}` or just the colour.
fn tidy_stops(json: &Json) -> Result<Json, Expected> {
    let items = json.as_array().ok_or_else(|| {
        Expected::new("a list such as [[\"#2F9E80\",0],[\"#17231F\",1]]", json).at("stops")
    })?;
    let place = |json: &Json| {
        json.as_str()
            .and_then(css::fraction)
            .map_or_else(|| json.clone(), |at| json!(at))
    };
    let mut stops: Vec<(Json, Option<Json>)> = Vec::with_capacity(items.len());
    for item in items {
        stops.push(match item {
            Json::Array(pair) if pair.len() == 2 => (tidy_color(&pair[0]), Some(place(&pair[1]))),
            Json::Object(map) if map.contains_key("color") => (
                tidy_color(&map["color"]),
                ["at", "position", "offset"]
                    .iter()
                    .find_map(|name| map.get(*name))
                    .map(place),
            ),
            _ => (tidy_color(item), None),
        });
    }
    let places: Vec<Option<f64>> = stops
        .iter()
        .map(|(_, at)| at.as_ref().and_then(Json::as_f64))
        .collect();
    let spread = css::spread(&places);
    Ok(stops
        .into_iter()
        .zip(spread)
        .map(|((color, at), spread)| json!([color, at.unwrap_or_else(|| json!(spread))]))
        .collect())
}

/// Whether an object where a border can be is only the paint for one.
fn is_paint(map: &JsonMap) -> bool {
    let names_one = map.get("paint").and_then(Json::as_str).is_some_and(|word| {
        matches!(
            word,
            "solid" | "linear" | "radial" | "angular" | "conic" | "mesh" | "image" | "shader"
        )
    });
    names_one
        || (map.contains_key("type")
            && !map.contains_key("width")
            && !map.contains_key("thickness"))
}

fn tidy_stroke(json: &Json, size: (f64, f64), em: f64) -> Result<Json, Expected> {
    let Some(map) = json.as_object() else {
        return Ok(match json.as_str() {
            Some("none" | "") => json!([]),
            Some(words) if !words.contains("gradient(") && css::split(words, ' ').len() > 1 => {
                css::border(words)
                    .ok_or_else(|| Expected::new("a border such as \"1px solid #DDD\"", json))?
            }
            Some(_) => tidy_fills(json, size)?,
            None => json.clone(),
        });
    };
    // A paint on its own is a border one pixel wide.
    if is_paint(map) {
        return Ok(json!({"paint": tidy_fills(json, size)?}));
    }
    let mut stroke = JsonMap::new();
    for (name, value) in map {
        let (name, value) = match camel(name).as_str() {
            "paint" | "color" | "fill" | "fills" => ("paint", tidy_fills(value, size)?),
            "width" | "thickness" | "weight" | "size" => ("width", tidy_lengths(value, em)),
            "align" | "alignment" | "position" => ("align", lower(value)),
            "dash" | "dashes" | "dashPattern" | "dasharray" => ("dash", tidy_dash(value)),
            "cap" | "lineCap" => ("cap", lower(value)),
            "join" | "lineJoin" => ("join", lower(value)),
            "enabled" | "visible" if *value == json!(false) => return Ok(json!([])),
            "enabled" | "visible" => continue,
            _ => (name.as_str(), value.clone()),
        };
        stroke.insert(name.to_owned(), value);
    }
    Ok(Json::Object(stroke))
}

fn tidy_effect(json: &Json) -> Result<Vec<Json>, Expected> {
    if let Some(words) = json.as_str() {
        if let Some(radius) = css::blur(words) {
            return Ok(vec![json!({"effect": "blur", "radius": radius})]);
        }
        return css::shadows(words)
            .ok_or_else(|| Expected::new("an effect such as \"0 4px 16px #0000001F\"", json));
    }
    let Some(map) = json.as_object() else {
        return Err(Expected::new(
            "an effect such as {\"effect\":\"shadow\",\"y\":4,\"blur\":16,\"color\":\"#0000001F\"}",
            json,
        ));
    };
    let word = |name: &str| {
        map.get(name)
            .and_then(Json::as_str)
            .map(|word| word.to_lowercase().replace('_', "-"))
    };
    let kind = word("effect").or_else(|| word("type")).unwrap_or_else(|| {
        if map.contains_key("color") {
            "shadow".into()
        } else {
            "blur".into()
        }
    });
    let (kind, inner) = match kind.as_str() {
        "shadow" | "drop-shadow" | "outer-shadow" => (
            "shadow",
            word("shadowType").is_some_and(|word| word == "inner"),
        ),
        "inner-shadow" => ("shadow", true),
        "blur" | "layer-blur" => ("blur", false),
        "backdrop-blur" | "background-blur" => ("backdrop-blur", false),
        other => (other, false),
    };
    let mut effect = JsonMap::new();
    effect.insert("effect".into(), json!(kind));
    if inner {
        effect.insert("inner".into(), json!(true));
    }
    for (name, value) in map {
        match name.as_str() {
            "effect" | "type" | "shadowType" => {}
            "offset" => {
                effect.extend(
                    value
                        .get("x")
                        .or_else(|| value.get(0))
                        .map(|x| ("x".to_owned(), tidy_length(x, 16.0))),
                );
                effect.extend(
                    value
                        .get("y")
                        .or_else(|| value.get(1))
                        .map(|y| ("y".to_owned(), tidy_length(y, 16.0))),
                );
            }
            "offsetX" => {
                effect.insert("x".into(), tidy_length(value, 16.0));
            }
            "offsetY" => {
                effect.insert("y".into(), tidy_length(value, 16.0));
            }
            "blur" | "radius" | "amount" => {
                let name = if kind == "blur" || kind == "backdrop-blur" {
                    "radius"
                } else {
                    "blur"
                };
                effect.insert(name.into(), tidy_length(value, 16.0));
            }
            "blendMode" => {
                effect.insert("blend".into(), lower(value));
            }
            "enabled" | "visible" => {
                effect.insert("hidden".into(), json!(*value == json!(false)));
            }
            "color" | "tint" => {
                effect.insert(name.clone(), tidy_color(value));
            }
            _ => {
                effect.insert(name.clone(), tidy_length(value, 16.0));
            }
        }
    }
    Ok(vec![Json::Object(effect)])
}

#[cfg(test)]
#[path = "loose_tests.rs"]
mod tests;
