//
//  Zoba
//  page.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Layers as web pages.
//!
//! First each layer becomes an [`Element`] that says only what a browser
//! wouldn't come to by itself. Those are then written with a style sheet of
//! their own, or with Tailwind's classes.

mod element;
mod flow;
mod ink;
mod layout;
mod names;
mod own;
mod paint;
mod pictures;
mod place;
mod shape;
mod sheet;
mod size;
mod style;
mod tailwind;
mod text;
mod vars;
mod whole;

use std::collections::HashMap;

use zoba_doc::{Node, Part, Rect, Shape};
use zoba_draw::{Artist, Look};
use zoba_file::{LayoutMode, TextAlign};
use zoba_layout::flows;

pub use self::own::styles;
use self::{
    element::{Element, Inside, Place},
    layout::Room,
    names::{class_for, label_for, own_name, tag_for},
    own::Asked,
    pictures::Pictures,
    place::Around,
    shape::Form,
    size::{Extent, Side},
    style::Style,
    text::tag_of_words,
    vars::{Said, Vars},
    whole::Faces,
};
pub(crate) use self::{flow::flow, pictures::FOLDER, whole::pages};
#[cfg(test)]
pub(crate) use self::{pictures::Picture, whole::Pages};
use crate::vars::css::attribute;

/// Writes layers as the parts of a page.
pub(crate) struct Writer<'a, 'l> {
    artist: &'l mut Artist,
    look: Look<'l>,
    vars: Vars<'a>,
    pictures: Pictures,
    faces: Faces,
    /// How big browsers make layers that nobody says anything about, by where
    /// those are in memory.
    naturals: HashMap<(usize, Side), f64>,
    /// Whether something on the page is in a theme of its own.
    has_themes: bool,
    /// Whether elements say which layers they are.
    says_layers: bool,
    /// The layers whose own styles somebody wants to have.
    asked: Asked,
    /// What isn't quite as it is in the design.
    notes: Vec<String>,
}

/// A layer that has been written.
struct Drawn {
    element: Element,
    /// Whether a browser draws it, or something in it, over everything around
    /// it that isn't lifted.
    is_lifted: bool,
}

/// The parts of a layer. Its nodes are in the same order, without those that
/// can't be seen.
struct Parts<'p, 'a>(&'p [Part<'a>]);

impl<'p, 'a> Parts<'p, 'a> {
    fn of(part: Said<'p, 'a>) -> Self {
        Self(part.map_or(&[], |part| &part.children))
    }

    /// The part for the next node.
    fn next(&mut self, node: &Node) -> Said<'p, 'a> {
        let at = self.0.iter().position(|part| part.path == node.path)?;
        let part = &self.0[at];
        self.0 = &self.0[at + 1..];
        Some(part)
    }
}

/// Whether browsers draw an element over those around it that say none of
/// this, whatever comes first.
fn lifts(style: &Style) -> bool {
    let mut all = [
        "position",
        "opacity",
        "translate",
        "rotate",
        "scale",
        "filter",
        "backdrop-filter",
        "mix-blend-mode",
        "clip-path",
        "mask",
    ]
    .into_iter();
    all.any(|property| style.has(property))
}

/// The element that says best what a layer is.
fn tag(node: &Node, form: Form, part: Said<'_, '_>, around: Around<'_>) -> &'static str {
    // There can only be words and drawings in a button.
    let plain = if around.is_pressed { "span" } else { "div" };
    match form {
        Form::Words => tag_of_words(node, around),
        Form::Photo => "img",
        Form::Icon | Form::Drawing => "svg",
        Form::Box if node.children.is_empty() || around.is_pressed => plain,
        Form::Box => {
            let mut names = own_name(&node.name).into_iter().chain(shown_by(part));
            let usual = if around.parent.is_none() {
                "main"
            } else {
                "div"
            };
            names.find_map(tag_for).unwrap_or(usual)
        }
        Form::Line | Form::Web | Form::Gap => plain,
    }
}

/// What a note calls a layer.
fn called(node: &Node) -> String {
    own_name(&node.name).map_or_else(
        || format!("the {} `{}`", node.name, node.path),
        |name| format!("\"{name}\""),
    )
}

/// What the component that a layer shows is called, and the set it is one of.
fn shown_by<'a>(part: Said<'_, 'a>) -> Vec<&'a str> {
    let mut names = Vec::new();
    for shown in part.map_or(&[][..], |part| &part.shows) {
        names.push(shown.layer.name());
        let set = shown.doc.variant_set(shown.layer);
        names.extend(set.map(|set| set.name()));
    }
    names
}

/// The class for a layer that has a name. Uses go by the name of their
/// component, so that those that look the same share one.
fn class_of(node: &Node, part: Said<'_, '_>) -> Option<String> {
    let Some(shown) = part.and_then(|part| part.shows.first()) else {
        return own_name(&node.name).map(class_for);
    };
    let name = own_name(shown.layer.name()).map(class_for);
    let set = shown.doc.variant_set(shown.layer);
    let set = set.and_then(|set| own_name(set.name())).map(class_for);
    match (set, name) {
        (Some(set), Some(name)) if !name.starts_with(&*set) => {
            Some(class_for(&format!("{set} {name}")))
        }
        (set, name) => name.or(set).or_else(|| own_name(&node.name).map(class_for)),
    }
}

/// What a button is called that doesn't say it itself.
fn label_of(button: &Node) -> Option<String> {
    let (mut has_words, mut icon) = (false, None);
    button.walk(&mut |node| match &node.shape {
        Shape::Text(words) => has_words |= !words.text().trim().is_empty(),
        Shape::Icon(own) => icon = icon.or(Some(own.name.as_ref())),
        _ => {}
    });
    let name = own_name(&button.name).unwrap_or_default();
    label_for(name, icon).filter(|_| !has_words)
}

/// Whether the things in a layer say themselves where they are.
fn is_free(node: &Node) -> bool {
    matches!(node.shape, Shape::Group { .. }) || node.layout.mode == LayoutMode::Free
}

impl<'a, 'l> Writer<'a, 'l> {
    fn new(artist: &'l mut Artist, look: Look<'l>, vars: Vars<'a>) -> Self {
        Self {
            artist,
            look,
            vars,
            pictures: Pictures::default(),
            faces: Faces::default(),
            naturals: HashMap::new(),
            has_themes: false,
            says_layers: false,
            asked: Asked::default(),
            notes: Vec::new(),
        }
    }

    /// Says once that something isn't as it is in the design.
    fn note(&mut self, words: String) {
        if !self.notes.contains(&words) {
            self.notes.push(words);
        }
    }

    /// Writes a layer that is on the page itself, and everything in it.
    fn top(&mut self, node: &Node, part: Said<'_, 'a>) -> Element {
        // Layers of another page may have been in the same place.
        self.naturals.clear();
        let around = Around {
            parent: None,
            room: &Room::default(),
            is_first: true,
            is_pressed: false,
            name: "screen",
        };
        let drawn = self.layer(node, part, around);
        drawn.map_or_else(|| Element::new("div", "screen"), |drawn| drawn.element)
    }

    /// Writes a layer and everything in it. `None` when nothing is left of it.
    fn layer(&mut self, node: &Node, part: Said<'_, 'a>, around: Around<'_>) -> Option<Drawn> {
        let form = self.form(node, around.parent);
        let is_placed = around.parent.is_some_and(|parent| flows(parent, node));
        if form == Form::Gap && !is_placed {
            return None;
        }
        let own = class_of(node, part);
        let name = own.clone();
        let name = name.unwrap_or_else(|| format!("{}-{}", around.name, form.word(node)));
        let mut element = Element::new(tag(node, form, part, around), name);
        self.themed(&mut element, part);
        if self.says_layers {
            element.put(flow::LAYER, node.path.to_string());
        }
        self.put(&mut element, node, part, around);
        let mut holds_lifted = false;
        match form {
            Form::Box => {
                // What has no name is called after the nearest thing that has one.
                let name = own.as_deref().unwrap_or(around.name);
                holds_lifted = self.boxed(&mut element, node, part, Around { name, ..around });
            }
            Form::Words => self.words(&mut element, node, part, around),
            Form::Photo => self.framed(&mut element, node, part, around.parent),
            Form::Icon => self.icon(&mut element, node, part),
            Form::Line => self.line_as_box(&mut element, node, part),
            Form::Drawing => self.drawing(&mut element, node, part),
            Form::Web => self.web(&mut element, node, part),
            Form::Gap => {}
        }
        if form != Form::Gap {
            self.mix(&mut element.style, node, part);
        }
        if !matches!(form, Form::Gap | Form::Drawing) {
            self.soften(&mut element.style, node);
        }
        let is_held = |inside: &Inside| matches!(inside, Inside::Element(inside) if inside.style.get("position") == Some("absolute"));
        let holds_free = !element.sheets.is_empty() || element.inside.iter().any(is_held);
        if holds_free && !element.style.has("position") {
            element.style.put("position", "relative");
        }
        self.asked.hear(node, &element);
        let is_lifted = holds_lifted || lifts(&element.style);
        Some(Drawn { element, is_lifted })
    }

    /// Says which theme a layer is in, when it says so itself.
    fn themed(&mut self, element: &mut Element, part: Said<'_, 'a>) {
        let Some(theme) = part.and_then(|part| part.layer.theme()) else {
            return;
        };
        let axes = &self.vars.sheet.tokens.axes;
        for (axis, value) in &theme.0 {
            if axes.iter().any(|(own, _)| own == axis) {
                let (name, value) = attribute(axis, value);
                element.put(name, value);
                self.has_themes = true;
            }
        }
    }

    /// Writes a box, with everything in it. Says whether a browser lifts some
    /// of that.
    fn boxed(
        &mut self,
        element: &mut Element,
        node: &Node,
        part: Said<'_, 'a>,
        around: Around<'_>,
    ) -> bool {
        if element.tag == "button" {
            element.put("type", "button");
            if let Some(label) = label_of(node) {
                element.put("aria-label", label);
            }
            if self.shows_where_words_begin(node) {
                element.style.put("text-align", "left");
            }
        }
        self.paint(element, node, part, false);
        let room = self.lay_out(&mut element.style, node, part, around.parent);
        if node.clip && !node.children.is_empty() {
            element.style.put("overflow", "hidden");
        }
        let inside = Around {
            parent: Some(node),
            room: &room,
            is_first: true,
            is_pressed: around.is_pressed || element.tag == "button",
            name: around.name,
        };
        self.children(element, node, part, inside)
    }

    /// Whether it can be seen that words in a layer start at the left. Browsers
    /// put those in a button in the middle.
    fn shows_where_words_begin(&mut self, node: &Node) -> bool {
        // Boxes in a column can be wider in a browser than they are here.
        let is_row = node.layout.mode == LayoutMode::Row;
        node.children.iter().any(|child| {
            let Shape::Text(words) = &child.shape else {
                return self.shows_where_words_begin(child);
            };
            let is_wide = !is_row || self.extent(Some(node), child, Side::Wide) != Extent::Hugs;
            let mut lines = || self.artist.set(words, Some(child.rect.w)).lines.len();
            words.align == TextAlign::Left && (is_wide || lines() > 1)
        })
    }

    /// Writes what is in a layer. Says whether a browser lifts any of it.
    ///
    /// In a design whatever comes later lies over what comes before. Browsers
    /// put some things over all others, so what comes after those has to be
    /// lifted too when they touch.
    fn children(
        &mut self,
        element: &mut Element,
        node: &Node,
        part: Said<'_, 'a>,
        mut around: Around<'_>,
    ) -> bool {
        let mut parts = Parts::of(part);
        let has_sheet = element.sheets.iter().any(|own| own.place == Place::Before);
        let mut lifted: Vec<Rect> = Vec::new();
        if has_sheet {
            lifted.extend(paint::edges(node));
        }
        let mut is_lifted = false;
        // What holds the layers that a mask cuts, the innermost last.
        let mut holders: Vec<Element> = Vec::new();
        let mut masks: Vec<&Node> = Vec::new();
        for child in &node.children {
            let own = parts.next(child);
            if let Some(mut drawn) = self.layer(child, own, around) {
                let bounds = child.bounds();
                let style = &mut drawn.element.style;
                for mask in &masks {
                    self.cut(style, mask, child);
                }
                let is_under = lifted.iter().any(|above| touches(above, &bounds));
                if is_under && !lifts(style) {
                    style.put("position", "relative");
                }
                if drawn.is_lifted || lifts(style) {
                    is_lifted = true;
                    lifted.push(self.artist.reach(child));
                }
                if flows(node, child) {
                    around.is_first = false;
                }
                let holder = holders.last_mut().unwrap_or(&mut *element);
                holder.inside.push(Inside::Element(drawn.element));
            }
            if child.mask {
                if is_free(node) {
                    holders.push(self.holder(node, child, around.name));
                } else {
                    masks.push(child);
                }
            }
        }
        while let Some(last) = holders.pop() {
            is_lifted = true;
            let holder = holders.last_mut().unwrap_or(&mut *element);
            holder.inside.push(Inside::Element(last));
        }
        is_lifted
    }
}

/// Whether two things share more than an edge.
fn touches(one: &Rect, other: &Rect) -> bool {
    one.grown(-0.01).overlaps(other)
}

#[cfg(test)]
#[path = "page_tests.rs"]
mod tests;
