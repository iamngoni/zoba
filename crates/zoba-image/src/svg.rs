//
//  Zoba
//  svg.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns SVGs into layers.
//!
//! Shapes, borders, colours, shadows, masks, pictures and words become what a
//! person would have made in Zoba. What Zoba has no equal for, such as
//! patterns, becomes a small picture where it was.

mod effects;
mod paint;
mod patch;
mod shape;
mod words;

use std::{collections::BTreeSet, mem, str};

use resvg::{
    tiny_skia::{Rect, Transform},
    usvg::{
        BlendMode, Color, FillRule, Group, Mask, MaskType, Node, Paint, PaintOrder, Path, Stroke,
    },
};
use serde_json::{Value as Json, json};
use zoba_draw::read_svg;
use zoba_file::{Asset, JsonMap};
use zoba_layout::Measure;

use crate::take::CantTake;
use effects::{Look, look};
use paint::Border;
use shape::Shape;

/// How many letters the layers may take that something glows with. They are
/// there twice.
const MOST_TWICE: usize = 50_000;

/// An SVG as layers.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    /// How wide it is.
    pub width: f64,
    /// How high it is.
    pub height: f64,
    /// Its layers, from the bottom to the top, as Zoba's files write them.
    pub layers: Vec<Json>,
    /// The pictures they show.
    pub assets: Vec<Asset>,
    /// What it says it is called.
    pub title: Option<String>,
}

impl Drawing {
    /// All of it as one layer, which is as large as the drawing and hides what
    /// is outside it.
    #[must_use]
    pub fn framed(&self, name: &str) -> JsonMap {
        let mut frame = JsonMap::new();
        frame.insert("type".to_owned(), json!("frame"));
        frame.insert("name".to_owned(), json!(name));
        frame.insert("w".to_owned(), json!(self.width));
        frame.insert("h".to_owned(), json!(self.height));
        frame.insert("clip".to_owned(), json!(true));
        frame.insert("children".to_owned(), json!(self.layers));
        frame
    }

    /// The families its words are in.
    #[must_use]
    pub fn families(&self) -> BTreeSet<&str> {
        fn look<'a>(json: &'a Json, found: &mut BTreeSet<&'a str>) {
            match json {
                Json::Array(all) => all.iter().for_each(|one| look(one, found)),
                Json::Object(map) => {
                    found.extend(map.get("font").and_then(Json::as_str));
                    let inside = ["children", "runs"].into_iter();
                    inside
                        .filter_map(|key| map.get(key))
                        .for_each(|own| look(own, found));
                }
                _ => {}
            }
        }
        let mut found = BTreeSet::new();
        self.layers.iter().for_each(|layer| look(layer, &mut found));
        found
    }

    /// How many layers there are, with those in others.
    #[must_use]
    pub fn count(&self) -> usize {
        fn count(layers: &[Json]) -> usize {
            let inside = layers
                .iter()
                .filter_map(|layer| layer["children"].as_array());
            layers.len() + inside.map(|own| count(own)).sum::<usize>()
        }
        count(&self.layers)
    }
}

/// Turns an SVG into layers, as large as it says it is or as large as fits
/// into a `room`. Text has to be measured for its place.
///
/// # Errors
///
/// Says what is wrong with the SVG.
pub fn layers_of(
    svg: &[u8],
    room: Option<(f64, f64)>,
    measure: &mut dyn Measure,
) -> Result<Drawing, CantTake> {
    let tree = read_svg(svg).map_err(CantTake::Svg)?;
    let size = tree.size();
    let (width, height) = (f64::from(size.width()), f64::from(size.height()));
    let scale = room.map_or(1.0, |(wide, high)| (wide / width).min(high / height));
    let (width, height) = (tidy(width * scale), tidy(height * scale));
    let sheet = Rect::from_xywh(0.0, 0.0, small(width), small(height));
    let mut reader = Reader {
        at: Transform::from_scale(small(scale), small(scale)),
        sheet: sheet.ok_or(CantTake::Unknown)?,
        measure,
        assets: Vec::new(),
        is_light: false,
    };
    let layers = reader.children(tree.root());
    let assets = reader.assets;
    Ok(Drawing {
        width,
        height,
        layers,
        assets,
        title: title(svg),
    })
}

/// What stands in the first `<title>` of an SVG.
fn title(svg: &[u8]) -> Option<String> {
    let text = str::from_utf8(svg).ok()?;
    let (_, rest) = text.split_once("<title")?;
    let (_, rest) = rest.split_once('>')?;
    let (title, _) = rest.split_once("</title>")?;
    let words = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let signs = [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&amp;", "&"),
    ];
    let title = signs
        .iter()
        .fold(words, |words, (from, to)| words.replace(from, to));
    let is_short = (1..=60).contains(&title.chars().count());
    is_short.then_some(title)
}

struct Reader<'a> {
    /// How what is being read gets onto the page.
    at: Transform,
    /// The part of the page that can be seen.
    sheet: Rect,
    measure: &'a mut dyn Measure,
    assets: Vec<Asset>,
    /// Whether what is read says how much of other things is seen: the
    /// lighter it is, the more.
    is_light: bool,
}

/// What hides parts of a group.
enum Cut {
    Nothing,
    /// All of it is hidden.
    All,
    /// A layer that hides what is outside of it.
    By(Json),
}

impl Reader<'_> {
    fn children(&mut self, group: &Group) -> Vec<Json> {
        let nodes = group.children().iter();
        nodes.flat_map(|node| self.node(node)).collect()
    }

    fn node(&mut self, node: &Node) -> Vec<Json> {
        let made = match node {
            Node::Group(group) => self.within(group.transform(), |own| own.group(group)),
            Node::Path(path) => self.path(path),
            Node::Image(image) => self.image(image),
            Node::Text(text) => Some(self.text(text)),
        };
        made.unwrap_or_else(|| self.patch(node, None).into_iter().collect())
    }

    /// Reads something that is moved as a whole.
    fn within<T>(&mut self, by: Transform, read: impl FnOnce(&mut Self) -> T) -> T {
        let before = self.at;
        self.at = before.pre_concat(by);
        let read = read(self);
        self.at = before;
        read
    }

    /// A group, or only its layers when it does nothing. None when it does
    /// something Zoba can't.
    fn group(&mut self, group: &Group) -> Option<Vec<Json>> {
        let mut keys = JsonMap::new();
        let opacity = f64::from(group.opacity().get());
        if opacity < 1.0 {
            keys.insert("opacity".to_owned(), json!(tidy(opacity)));
        }
        if group.blend_mode() != BlendMode::Normal {
            let blend = paint::blend(group.blend_mode());
            keys.insert("blend".to_owned(), json!(blend));
        }
        let mut glow = None;
        if !group.filters().is_empty() {
            match look(group.filters(), self.at).filter(|_| !self.is_light)? {
                Look::Effects(effects) => _ = keys.insert("effects".to_owned(), json!(effects)),
                Look::Glow(blur) => glow = Some(blur),
            }
        }
        let cut = self.cut(group)?;
        let mut children = Vec::new();
        if !matches!(cut, Cut::All) {
            children = self.children(group);
        }
        if children.is_empty() {
            return Some(children);
        }
        if let Some(blur) = glow {
            if serde_json::to_string(&children).map_or(0, |text| text.len()) > MOST_TWICE {
                return None;
            }
            let copy = json!({"type": "group", "name": "Glow", "effects": [blur],
                "children": children.clone()});
            children.insert(0, copy);
        }
        let name = name(group.id());
        if let Cut::By(mask) = cut {
            children.insert(0, mask);
        } else {
            let is_given = match children.as_mut_slice() {
                [only] => give(only, &keys, name.as_ref()),
                _ => false,
            };
            if is_given || (keys.is_empty() && name.is_none()) {
                return Some(children);
            }
        }
        let mut layer = json!({"type": "group"});
        if let Json::Object(layer) = &mut layer {
            layer.extend(name.map(|name| ("name".to_owned(), json!(name))));
            layer.extend(keys);
        }
        layer["children"] = json!(children);
        Some(vec![layer])
    }

    /// What hides parts of a group. None when no layer can.
    fn cut(&mut self, group: &Group) -> Option<Cut> {
        let mut found = Vec::new();
        let mut above = json!({"type": "group"});
        match (group.clip_path(), group.mask()) {
            (None, None) => return Some(Cut::Nothing),
            (Some(clip), None) if clip.clip_path().is_none() => {
                let to = self.at.pre_concat(clip.transform());
                shape::all(clip.root(), to, &mut found)?;
                above = json!({"type": "group", "combine": "union", "fill": "#000000"});
            }
            (None, Some(mask)) if mask.mask().is_none() => found = self.mask(mask),
            _ => return None,
        }
        if let [only] = found.as_slice()
            && let Some(own) = shape::plain_box(only)
            && let Some(drawn) = reach(group).and_then(|drawn| drawn.transform(self.at))
        {
            let seen = self.sheet.intersect(&drawn);
            if holds(own, seen.unwrap_or(drawn)) {
                return Some(Cut::Nothing);
            }
        }
        let mut mask = match found.len() {
            0 => return Some(Cut::All),
            1 => found.remove(0),
            _ => {
                above["children"] = json!(found);
                above
            }
        };
        mask["name"] = json!("Mask");
        mask["mask"] = json!(true);
        Some(Cut::By(mask))
    }

    /// Layers that are as solid as a mask shows other things.
    fn mask(&mut self, mask: &Mask) -> Vec<Json> {
        let is_light = mask.kind() == MaskType::Luminance;
        let before = mem::replace(&mut self.is_light, is_light);
        let (root, room) = (mask.root(), mask.rect().to_rect());
        let is_inside = reach(root).is_none_or(|drawn| holds(room, drawn));
        let found = if is_inside && (!is_light || adds_up(root)) {
            self.within(root.transform(), |own| own.children(root))
        } else {
            let whole = Node::Group(Box::new(root.clone()));
            self.patch(&whole, Some(room)).into_iter().collect()
        };
        self.is_light = before;
        found
    }

    fn path(&mut self, path: &Path) -> Option<Vec<Json>> {
        let dashes = path.stroke().and_then(Stroke::dasharray);
        let shape = Shape::of(path.data(), self.at, dashes).filter(|_| path.is_visible());
        let Some(mut shape) = shape else {
            return Some(Vec::new());
        };
        let fill = match path.fill() {
            Some(fill) => {
                if fill.rule() == FillRule::EvenOdd {
                    shape.even_odd();
                }
                Some(self.paint(fill.paint(), fill.opacity(), shape.to, shape.bounds)?)
            }
            None => None,
        };
        let border = match path.stroke() {
            Some(stroke) => Some(self.border(path.data(), stroke, &shape)?),
            None => None,
        };
        let is_over = path.paint_order() == PaintOrder::FillAndStroke;
        let mut layer = shape.layer;
        let mut layers = match border {
            Some(Border::Own(stroke)) if is_over || fill.is_none() => {
                if let Some(fill) = fill {
                    layer["fill"] = fill;
                }
                layer["stroke"] = stroke;
                vec![layer]
            }
            border => {
                let border = border.map(|border| match border {
                    Border::Own(stroke) => {
                        let mut border = layer.clone();
                        border["stroke"] = stroke;
                        border
                    }
                    Border::Shape(shape) => shape,
                });
                let filled = fill.map(|fill| {
                    layer["fill"] = fill;
                    layer
                });
                let mut layers = [filled, border];
                if !is_over {
                    layers.reverse();
                }
                layers.into_iter().flatten().collect()
            }
        };
        if let Some(name) = name(path.id()) {
            for layer in &mut layers {
                layer["name"] = json!(name);
            }
        }
        Some(layers)
    }
}

/// The box around everything a group draws, with shadows.
fn reach(group: &Group) -> Option<Rect> {
    let boxes = group.children().iter().filter_map(|node| match node {
        Node::Group(group) => {
            let own = group.layer_bounding_box().to_rect();
            own.transform(group.transform())
        }
        node => Some(node.stroke_bounding_box()),
    });
    boxes.reduce(|a, b| a.join(&b).unwrap_or(a))
}

/// Whether the parts of a mask can each be as solid as they are light. A dark
/// one that lies over a light one can't.
fn adds_up(root: &Group) -> bool {
    fn look(group: &Group, are_white: &mut Vec<bool>) {
        let is_white = |paint: &Paint| matches!(paint, Paint::Color(own) if *own == Color::white());
        for node in group.children() {
            match node {
                Node::Group(group) => look(group, are_white),
                Node::Path(path) => {
                    are_white.extend(path.fill().map(|fill| is_white(fill.paint())));
                    are_white.extend(path.stroke().map(|stroke| is_white(stroke.paint())));
                }
                Node::Image(_) | Node::Text(_) => are_white.push(false),
            }
        }
    }
    let mut are_white = Vec::new();
    look(root, &mut are_white);
    are_white.len() < 2 || are_white.into_iter().all(|is_white| is_white)
}

/// Gives the one layer in a group what the group does, if it looks the same.
fn give(layer: &mut Json, keys: &JsonMap, name: Option<&String>) -> bool {
    // What falls behind a layer shows through one that isn't solid.
    let is_solid = layer["fill"].as_str().is_some_and(|fill| fill.len() == 7);
    let Json::Object(own) = layer else {
        return false;
    };
    let is_solid = is_solid && !own.contains_key("rotate");
    let is_free = |key: &str| !own.contains_key(key) && (key != "effects" || is_solid);
    let fits = keys.keys().all(|key| is_free(key)) && (name.is_none() || is_free("name"));
    if fits {
        own.extend(keys.clone());
        own.extend(name.map(|name| ("name".to_owned(), json!(name))));
    }
    fits
}

/// Whether a box is inside another.
fn holds(outer: Rect, inner: Rect) -> bool {
    const OFF: f32 = 0.01;
    outer.left() <= inner.left() + OFF
        && outer.top() <= inner.top() + OFF
        && outer.right() >= inner.right() - OFF
        && outer.bottom() >= inner.bottom() - OFF
}

/// A name somebody has given, and not one that a program has counted up.
fn name(id: &str) -> Option<String> {
    let mut said = String::new();
    let mut rest = id;
    // Illustrator writes `_x20_` for a space.
    while let Some((before, after)) = rest.split_once("_x") {
        said.push_str(before);
        let letter = after.split_once('_').and_then(|(code, after)| {
            let letter = u32::from_str_radix(code, 16)
                .ok()
                .and_then(char::from_u32)?;
            Some((letter, after))
        });
        if let Some((letter, after)) = letter {
            said.push(letter);
            rest = after;
        } else {
            said.push_str("_x");
            rest = after;
        }
    }
    said.push_str(rest);
    let said = said.replace('_', " ");
    let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
    let word = said.trim_end_matches(|part: char| part.is_ascii_digit() || " .:-".contains(part));
    let is_counted = [
        "a",
        "b",
        "c",
        "circle",
        "clip",
        "clip path",
        "clip-path",
        "clippath",
        "d",
        "ellipse",
        "e",
        "f",
        "fill",
        "frame",
        "g",
        "group",
        "image",
        "isolation mode",
        "layer",
        "line",
        "path",
        "polygon",
        "polyline",
        "rect",
        "rectangle",
        "shape",
        "stroke",
        "svg",
        "svgid",
        "text",
        "tspan",
        "use",
        "vector",
    ]
    .contains(&word.to_lowercase().as_str());
    let is_name = word.chars().any(char::is_alphabetic) && said.chars().count() < 60;
    (!is_counted && is_name).then_some(said)
}

/// Lengths are kept to a thousandth.
fn tidy(value: f64) -> f64 {
    // A zero has no sign.
    (value * 1000.0).round() / 1000.0 + 0.0
}

/// The same for the numbers of an SVG.
fn number(value: f32) -> Json {
    json!(tidy(f64::from(value)))
}

#[expect(clippy::cast_possible_truncation, reason = "SVGs count like that")]
fn small(value: f64) -> f32 {
    value as f32
}

#[cfg(test)]
#[path = "svg_tests.rs"]
mod tests;
