//
//  Zoba
//  convert.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns what a node says about itself into what a layer says.

use std::collections::BTreeSet;

use serde_json::{Value as Json, json};
use zoba_file::{Bind, Device, JsonMap, Key, Kind, Props, Size, Value};

use crate::{
    Report,
    assets::{Assets, Use},
    turned::{Turned, upright},
    vars::{Derived, Turn},
    world::{Raw, Spot, World},
};

/// Everything a conversion needs to look at or add to.
pub(crate) struct Convert<'c, 'f> {
    pub world: &'c World,
    pub assets: &'c mut Assets<'f>,
    pub derived: &'c mut Derived,
    pub report: &'c mut Report,
}

/// What a layer says about itself.
#[derive(Debug, Default)]
pub(crate) struct Converted {
    pub props: Props,
    /// Set when it is turned, and where it goes depends on a size that only a
    /// layout can tell.
    pub turned: Option<Turned>,
}

/// The kind of layer a node becomes. `None` when Zoba has nothing like it.
pub(crate) fn kind(kind: &str) -> Option<Kind> {
    Some(match kind {
        "frame" | "variants" => Kind::Frame,
        "group" => Kind::Group,
        "rectangle" => Kind::Rect,
        "ellipse" => Kind::Ellipse,
        "polygon" => Kind::Polygon,
        "path" => Kind::Path,
        "text" => Kind::Text,
        "icon" => Kind::Icon,
        "ref" => Kind::Use,
        "script" => Kind::Script,
        "browser" => Kind::Web,
        "note" => Kind::Note,
        _ => return None,
    })
}

impl Convert<'_, '_> {
    /// Converts a node as it is drawn. `name` is what the report calls it.
    pub fn node(&mut self, raw: &Raw, name: &str) -> Converted {
        let mut making = Making {
            world: self.world,
            assets: self.assets,
            derived: self.derived,
            report: self.report,
            raw,
            name,
            used: BTreeSet::new(),
            props: Props::default(),
            kept: JsonMap::new(),
        };
        making.shared();
        making.sizes();
        match raw.kind.as_str() {
            "frame" | "variants" => making.frame(),
            // A use whose component is missing still has a look of its own.
            "rectangle" | "ref" => making.rectangle(),
            "ellipse" => making.ellipse(),
            "polygon" => making.polygon(),
            "path" => making.path(),
            "text" => making.text(),
            "icon" => making.icon(),
            "note" => making.sticky(),
            "script" => making.script(),
            "browser" => making.browser(),
            _ => {}
        }
        let turned = making.place();
        making.keep_the_rest();
        Converted {
            props: making.props,
            turned,
        }
    }
}

/// One node on its way to becoming a layer.
pub(crate) struct Making<'m, 'f> {
    pub world: &'m World,
    pub assets: &'m mut Assets<'f>,
    pub derived: &'m mut Derived,
    pub report: &'m mut Report,
    pub raw: &'m Raw,
    pub name: &'m str,
    /// The keys that have been looked at.
    used: BTreeSet<&'static str>,
    pub props: Props,
    /// What only Pen has a use for.
    kept: JsonMap,
}

impl<'m> Making<'m, '_> {
    /// What the node says for a key, which is then dealt with.
    pub fn get(&mut self, key: &'static str) -> Option<&'m Json> {
        self.used.insert(key);
        self.raw.keys.get(key)
    }

    pub fn note(&mut self, what: impl Into<String>) {
        self.report.note(what, self.name);
    }

    /// Sets a key, or says why it can't be.
    pub fn put(&mut self, key: Key, json: &Json) {
        match key.read(json) {
            Ok(value) => self.props.set(key, value),
            Err(error) => self.note(format!("A value was left out. {error}")),
        }
    }

    /// Passes a value on under Zoba's name for it.
    fn pass(&mut self, from: &'static str, to: Key) {
        if let Some(json) = self.get(from) {
            self.put(to, json);
        }
    }

    /// Passes a word on, if it is one Pen acts on. It ignores any other.
    fn pass_word(&mut self, from: &'static str, to: Key, known: &[&str]) {
        let Some(json) = self.get(from) else { return };
        if json.as_str().is_some_and(|word| known.contains(&word)) {
            self.put(to, json);
        } else {
            self.keep(from, json);
        }
    }

    /// Keeps something that does nothing.
    fn keep(&mut self, key: &str, json: &Json) {
        self.kept.insert(key.to_owned(), json.clone());
        self.note(format!("`{key}` does nothing in Pen, so it was only kept"));
    }

    /// A number that can't follow a variable here.
    pub fn fixed(&mut self, json: Option<&Json>) -> Option<f64> {
        let json = json?;
        if self.world.variable(self.raw.file, json).is_some() {
            self.note("A value follows a variable in Pen, and is now fixed");
        }
        self.world.number(self.raw.file, Some(json))
    }

    fn is_on(&mut self, key: &'static str) -> bool {
        let Some(json) = self.get(key) else {
            return false;
        };
        self.world.literal(self.raw.file, json) == json!(true)
    }

    pub fn turned(&mut self, json: &Json, turn: Turn) -> Option<Json> {
        self.derived.turned(self.world, self.raw.file, json, turn)
    }

    /// A fraction from 0 to 1. A variable for one is a percentage.
    pub fn fraction(&mut self, json: &Json) -> Option<Json> {
        match json.as_f64() {
            Some(number) => Some(json!(number.clamp(0.0, 1.0))),
            None => self.turned(json, Turn::Fraction),
        }
    }

    fn shared(&mut self) {
        // What it is in the middle of, and what only `ref` nodes say.
        for key in ["placeholder", "ref", "variant"] {
            self.used.insert(key);
        }
        self.pass("name", Key::Name);
        self.pass("context", Key::About);
        self.pass("theme", Key::Theme);
        if let Some(json) = self.get("enabled")
            && let Some(hidden) = self.turned(json, Turn::Not)
        {
            self.put(Key::Hidden, &hidden);
        }
        if let Some(json) = self.get("opacity")
            && let Some(opacity) = self.fraction(json)
        {
            self.put(Key::Opacity, &opacity);
        }
        if let Some(json) = self.get("effect") {
            let effects = self.effects(json);
            self.put(Key::Effects, &effects);
        }
        if let Some(json) = self.get("metadata") {
            self.kept.insert("metadata".to_owned(), json.clone());
        }
        match self.get("reusable") {
            Some(axes @ Json::Object(_)) if self.raw.kind == "variants" => {
                self.put(Key::Variants, axes);
            }
            Some(variant @ Json::Object(_)) => {
                self.put(Key::Component, &json!(true));
                self.put(Key::Variant, variant);
            }
            Some(json @ Json::Bool(_)) => self.put(Key::Component, json),
            _ => {}
        }
    }

    fn sizes(&mut self) {
        let (w, h) = (self.get("width"), self.get("height"));
        let (w, h) = match self.raw.kind.as_str() {
            "text" => {
                let growth = self.get("textGrowth").and_then(Json::as_str);
                let w = matches!(growth, Some("fixed-width" | "fixed-width-height"))
                    .then(|| self.size("width", w, false).unwrap_or_else(|| json!(0)));
                let h = matches!(growth, Some("fixed-width-height"))
                    .then(|| self.size("height", h, false).unwrap_or_else(|| json!(0)));
                (w, h)
            }
            "frame" | "variants" => (self.size("width", w, true), self.size("height", h, true)),
            // A group is as big as what is in it, and a note or an outline
            // without a size has one of its own.
            "group" => return,
            "note" | "path" | "ref" => {
                (self.size("width", w, false), self.size("height", h, false))
            }
            _ => (
                Some(self.size("width", w, false).unwrap_or_else(|| json!(0))),
                Some(self.size("height", h, false).unwrap_or_else(|| json!(0))),
            ),
        };
        for (key, size) in [(Key::W, w), (Key::H, h)] {
            if let Some(size) = size {
                self.put(key, &size);
            }
        }
    }

    /// A width or a height. Pen's `fill_container(80)` is 80 where there is
    /// nothing to fill, and its `fit_content(80)` is 80 where nothing inside
    /// has a size.
    fn size(&self, key: &'static str, json: Option<&Json>, holds: bool) -> Option<Json> {
        let Some(json) = json else {
            return holds.then(|| self.fit(key, None));
        };
        let Some(text) = json.as_str() else {
            return json.is_number().then(|| json.clone());
        };
        if text.starts_with('$') {
            return Some(json.clone());
        }
        let (word, fallback) = match text.split_once('(') {
            Some((word, rest)) => (word, rest.trim_end_matches(')').trim().parse().ok()),
            None => (text, None),
        };
        let has_room = self.raw.in_layout && !self.raw.is_free();
        match word.trim() {
            "fill_container" if has_room => Some(json!("fill")),
            "fit_content" if holds => Some(self.fit(key, fallback)),
            _ => Some(json!(fallback.unwrap_or(0.0))),
        }
    }

    /// The size of a frame that is as big as what is in it.
    fn fit(&self, key: &'static str, fallback: Option<f64>) -> Json {
        let counts = |child: &Spot| {
            let child = self.world.drawn(&self.world.raw(*child));
            let is_hidden = child
                .keys
                .get("enabled")
                .is_some_and(|json| self.world.literal(child.file, json) == json!(false));
            // Text that grows with its words takes no notice of its size.
            let grows = child.kind == "text"
                && match child.text("textGrowth") {
                    Some("fixed-width") => key == "height",
                    Some("fixed-width-height") => false,
                    _ => true,
                };
            let fills = child
                .text(key)
                .is_some_and(|size| size.starts_with("fill_container"));
            !is_hidden && !child.is_free() && (grows || !fills)
        };
        let children = &self.raw.children;
        let lays_out = self.raw.lays_out();
        // With nothing in it that counts, a frame has no size in Pen. Here it
        // is still as big as its padding.
        let has_none = !self.is_padded() && (lays_out || children.is_empty());
        if (fallback.is_none() && has_none) || (lays_out && children.iter().any(counts)) {
            json!("hug")
        } else {
            json!(fallback.unwrap_or(0.0))
        }
    }

    fn is_padded(&self) -> bool {
        let is_some = |json: &Json| {
            let side = self.world.number(self.raw.file, Some(json));
            side.is_some_and(|side| side != 0.0)
        };
        match self.raw.keys.get("padding") {
            Some(Json::Array(sides)) => sides.iter().any(is_some),
            Some(json) => is_some(json),
            None => false,
        }
    }

    /// Where it goes and how it is turned.
    fn place(&mut self) -> Option<Turned> {
        const TURN: f64 = 360.0;
        let is_free = self.get("layoutPosition").and_then(Json::as_str) == Some("absolute");
        let turn = self.get("rotation");
        let degrees = self.fixed(turn).unwrap_or(0.0) % TURN;
        let flip = (self.is_on("flipX"), self.is_on("flipY"));
        let (x, y) = (self.get("x"), self.get("y"));
        if degrees != 0.0 {
            self.put(Key::Rotate, &json!(-degrees));
        }
        let word = match flip {
            (true, true) => Some("xy"),
            (true, false) => Some("x"),
            (false, true) => Some("y"),
            (false, false) => None,
        };
        if let Some(word) = word {
            self.put(Key::Flip, &json!(word));
        }
        if self.raw.in_layout {
            if is_free {
                self.put(Key::Place, &json!("free"));
            } else if x.is_none() && y.is_none() {
                return None;
            }
            // One that a layout places keeps where it would be without it.
        }
        let at = |json: Option<&Json>| json.and_then(Json::as_f64).unwrap_or(0.0);
        let turned = Turned {
            x: at(x),
            y: at(y),
            degrees,
            flip,
        };
        let is_plain = degrees == 0.0 && word.is_none();
        let side = |key: Key| match self.props.get(key) {
            Some(Value::Size(Size::Is(Bind::Is(side)))) => Some(side.get()),
            _ => None,
        };
        let (x, y) = match (side(Key::W), side(Key::H)) {
            _ if is_plain => (turned.x, turned.y),
            (Some(w), Some(h)) if self.raw.kind != "group" => upright(&turned, (0.0, 0.0), (w, h)),
            // Only a layout can say how big it is.
            _ => return Some(turned),
        };
        self.put(Key::X, &json!(x));
        self.put(Key::Y, &json!(y));
        None
    }

    fn frame(&mut self) {
        self.rectangle();
        // Pen's frames arrange what is in them unless they say not to.
        match self.get("layout").and_then(Json::as_str) {
            Some("none") => self.put(Key::Layout, &json!("free")),
            Some("vertical") => self.put(Key::Layout, &json!("column")),
            _ => self.put(Key::Layout, &json!("row")),
        }
        self.pass("gap", Key::Gap);
        self.pass("padding", Key::Padding);
        self.pass_word(
            "justifyContent",
            Key::Justify,
            &["start", "center", "end", "space_between", "space_around"],
        );
        self.pass_word("alignItems", Key::Align, &["start", "center", "end"]);
        self.pass("clip", Key::Clip);
        if let Some(Json::Array(ideas)) = self.get("slot") {
            self.put(Key::Slot, &json!(true));
            if !ideas.is_empty() {
                self.kept.insert("slot".to_owned(), json!(ideas));
            }
        }
    }

    fn rectangle(&mut self) {
        self.fill();
        self.border(true);
        self.pass("cornerRadius", Key::Radius);
    }

    fn fill(&mut self) {
        if let Some(json) = self.get("fill") {
            let paints = self.paints(json);
            self.put(Key::Fill, &paints);
        }
    }

    fn ellipse(&mut self) {
        self.fill();
        self.border(false);
        if let Some(json) = self.get("innerRadius")
            && let Some(hole) = self.fraction(json)
        {
            self.put(Key::Hole, &hole);
        }
        let (start, sweep) = (self.get("startAngle"), self.get("sweepAngle"));
        if start.is_some() || sweep.is_some() {
            // Pen counts them the other way round.
            let start = -self.fixed(start).unwrap_or(0.0);
            let sweep = -self.fixed(sweep).unwrap_or(360.0);
            // A whole ellipse starts nowhere.
            let arc = if sweep.abs() < 360.0 {
                json!([start, sweep])
            } else {
                json!([0, 360])
            };
            self.put(Key::Arc, &arc);
        }
    }

    fn polygon(&mut self) {
        self.fill();
        self.border(false);
        self.pass("polygonCount", Key::Sides);
        self.pass("cornerRadius", Key::Radius);
    }

    fn path(&mut self) {
        self.fill();
        self.border(false);
        self.pass("geometry", Key::Data);
        self.pass("viewBox", Key::Box);
        self.pass_word("fillRule", Key::Rule, &["nonzero", "evenodd"]);
    }

    fn text(&mut self) {
        self.pass("content", Key::Text);
        self.pass("fontFamily", Key::Font);
        let size = self.get("fontSize");
        self.put(Key::FontSize, size.unwrap_or(&json!(14)));
        self.pass("letterSpacing", Key::Tracking);
        self.pass("lineHeight", Key::LineHeight);
        self.pass("underline", Key::Underline);
        self.pass("strikethrough", Key::Strike);
        self.pass("href", Key::Link);
        self.pass_word(
            "textAlign",
            Key::TextAlign,
            &["left", "center", "right", "justify"],
        );
        self.pass_word(
            "textAlignVertical",
            Key::VAlign,
            &["top", "middle", "bottom"],
        );
        if let Some(json) = self.get("fontWeight")
            && let Some(weight) = self.turned(json, Turn::Weight)
        {
            self.put(Key::Weight, &weight);
        }
        if let Some(json) = self.get("fontStyle")
            && let Some(italic) = self.turned(json, Turn::Italic)
        {
            self.put(Key::Italic, &italic);
        }
        self.ink();
        // Pen doesn't draw a border on text.
        self.border(false);
        self.props.remove(Key::Stroke);
    }

    /// The fill of letters or an icon, which can't be seen without one.
    fn ink(&mut self) {
        self.put(Key::Fill, &json!([]));
        self.fill();
    }

    fn icon(&mut self) {
        const MATERIAL: &str = "Material Symbols";
        let library = self
            .get("library")
            .map(|json| self.world.literal(self.raw.file, json));
        let library = library
            .as_ref()
            .and_then(Json::as_str)
            .unwrap_or("Material Symbols Rounded");
        self.put(Key::Pack, &json!(library));
        self.pass("icon", Key::Icon);
        // The weight only means something to the ones that are a font.
        let weight = self.get("weight");
        if library.starts_with(MATERIAL) {
            self.put(Key::Weight, weight.unwrap_or(&json!(200)));
        }
        self.ink();
    }

    fn sticky(&mut self) {
        self.pass("content", Key::Text);
        let color = self.get("color");
        let color = color
            .and_then(|color| self.color(color))
            .unwrap_or_else(|| json!("#FEE484"));
        self.put(Key::Fill, &color);
    }

    fn script(&mut self) {
        self.pass("clip", Key::Clip);
        if let Some(from) = self.get("scriptUri").and_then(Json::as_str) {
            let asset = self.assets.bring(from, Use::Script, self.report);
            self.put(Key::Asset, &json!(asset.as_str()));
        }
        if let Some(Json::Object(inputs)) = self.get("inputs") {
            let inputs = self.inputs(inputs, false);
            self.put(Key::Inputs, &inputs);
        }
    }

    fn browser(&mut self) {
        self.border(true);
        self.pass("url", Key::Url);
        self.pass("zoom", Key::Zoom);
        let radius = self.get("cornerRadius");
        self.put(Key::Radius, radius.unwrap_or(&json!(16)));
        let (x, y) = (self.get("scrollX"), self.get("scrollY"));
        let (x, y) = (self.fixed(x), self.fixed(y));
        if x.is_some() || y.is_some() {
            self.put(Key::Scroll, &json!([x.unwrap_or(0.0), y.unwrap_or(0.0)]));
        }
        if let Some(device) = self.get("deviceId").and_then(Json::as_str) {
            if Device::from_word(device).is_some() {
                self.put(Key::Device, &json!(device));
            } else {
                self.note(format!("Zoba has no device called `{device}`"));
            }
        }
    }

    /// Keeps whatever nothing above had a use for.
    fn keep_the_rest(&mut self) {
        let raw = self.raw;
        for (key, json) in &raw.keys {
            if !self.used.contains(key.as_str()) {
                self.keep(key, json);
            }
        }
        if !self.kept.is_empty() {
            let kept = Json::Object(std::mem::take(&mut self.kept));
            self.put(Key::Pen, &kept);
        }
    }
}

/// The value that undoes what a component says for a key. `None` for keys
/// that nothing can undo.
pub(crate) fn plain(key: Key) -> Option<Value> {
    let json = match key {
        Key::W | Key::H => json!("hug"),
        Key::Fill | Key::Stroke | Key::Effects => json!([]),
        Key::Rotate
        | Key::Tracking
        | Key::LineHeight
        | Key::Hole
        | Key::Gap
        | Key::Padding
        | Key::Radius => json!(0),
        Key::Opacity | Key::Zoom => json!(1),
        Key::Weight => json!(400),
        Key::Flip => json!("none"),
        Key::Place => json!("flow"),
        Key::Hidden | Key::Clip | Key::Slot | Key::Italic | Key::Underline | Key::Strike => {
            json!(false)
        }
        Key::Arc => json!([0, 360]),
        Key::Scroll => json!([0, 0]),
        Key::Justify | Key::Align => json!("start"),
        _ => return None,
    };
    key.read(&json).ok()
}

#[cfg(test)]
#[path = "convert_tests.rs"]
mod tests;
