//
//  Zoba
//  tree.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A page as its browser laid it out: boxes in boxes, and lines of text.

use std::{cell::Cell, collections::HashMap, sync::Arc};

use serde::Deserialize;
use serde_json::Value as Json;
use zoba_doc::Rect;

use crate::style::Style;

/// The attribute that says which element of the script's this one is.
const MARK: &str = "data-zoba";

/// What a box holds.
#[derive(Clone, Debug)]
#[expect(clippy::large_enum_variant, reason = "most of a page is elements")]
pub(crate) enum Kid {
    Element(Element),
    Text(Text),
}

/// A box of a page, and what is in it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Element {
    /// `div`, `button` or `::before`.
    pub tag: String,
    /// Which one it is for the script on the page. What styles add to an
    /// element has the number of that.
    pub number: Option<usize>,
    pub attributes: Vec<(String, String)>,
    /// Where it is on the page, with its border.
    pub rect: Rect,
    /// Where all of it is, when this is only the part of it on one line.
    pub whole: Option<Rect>,
    pub style: Style,
    /// When it is painted. What comes later lies on top.
    pub paint: i64,
    pub kids: Vec<Kid>,
    pub extra: Extra,
}

/// Some text of a page, as one node has it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Text {
    /// The element whose text it is, for the browser.
    pub node: i64,
    /// The same for the script on the page, and which of the texts in it this
    /// is.
    pub place: Option<(usize, usize)>,
    /// As it is shown, in UTF-16.
    pub shown: Vec<u16>,
    /// As it is written. The same letters, unless a style changes them.
    pub written: Vec<u16>,
    /// The parts of it on each line.
    pub slices: Vec<Slice>,
    /// Whether there is a space before it that nobody sees, because a line
    /// ends there.
    pub is_apart: bool,
    pub style: Style,
    pub paint: i64,
}

/// A part of a text that is on one line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Slice {
    pub start: usize,
    pub end: usize,
    pub rect: Rect,
}

/// What only a script on the page can tell about an element.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Extra {
    /// Its sizes and places as its styles have them, such as `50%`, where they
    /// say anything.
    pub said: HashMap<String, String>,
    /// How it is turned.
    pub way: Option<Way>,
    /// An SVG that stands in the page, as a file.
    pub svg: Option<String>,
    pub picture: Option<Source>,
    pub shown: Shown,
    pub value: Option<Value>,
    /// Whether it is an item of a list whose sign the browser chooses.
    pub sign: bool,
    /// What there is to say about the boxes that styles add to it, by their
    /// names.
    added: HashMap<String, Self>,
    /// Whether what is in it is folded away.
    folded: bool,
    /// Where each line of its texts is, for those in columns.
    lines: Vec<Vec<[f64; 4]>>,
    /// What the code of the page calls it.
    #[serde(skip)]
    pub component: Option<String>,
}

/// What can show what an element looks like.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Shown {
    #[default]
    Layers,
    /// Only a picture of it.
    Picture,
    /// The outlines of its letters: it is only a sign from a font of icons,
    /// which no other font has.
    Glyph,
}

/// How an element is turned, moved and made larger.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub(crate) enum Way {
    /// The six numbers of its matrix, and the point that stays.
    By([f64; 8]),
    /// In a way that no layer can be.
    Odd(String),
}

/// A picture of a page.
#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct Source {
    pub address: String,
    pub size: [f64; 2],
}

/// The words in a field.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Value {
    pub text: String,
    /// Whether it opens a list to choose from.
    pub is_list: bool,
    /// Whether the words stand in the middle, as in a button.
    pub is_middle: bool,
    /// Whether they go over several lines.
    pub is_long: bool,
    /// How a hint looks, which is there until somebody types.
    pub color: Option<String>,
    pub opacity: Option<f64>,
}

#[derive(Deserialize)]
struct Snapshot {
    documents: Vec<Document>,
    strings: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Document {
    nodes: Nodes,
    layout: Layout,
    text_boxes: Boxes,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Nodes {
    parent_index: Vec<i64>,
    node_type: Vec<i64>,
    node_name: Vec<i64>,
    node_value: Vec<i64>,
    backend_node_id: Vec<i64>,
    attributes: Vec<Vec<i64>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Layout {
    node_index: Vec<usize>,
    styles: Vec<Vec<i64>>,
    bounds: Vec<[f64; 4]>,
    text: Vec<i64>,
    #[serde(default)]
    paint_orders: Vec<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Boxes {
    layout_index: Vec<usize>,
    bounds: Vec<[f64; 4]>,
    start: Vec<usize>,
    length: Vec<usize>,
}

const fn rect([x, y, w, h]: [f64; 4]) -> Rect {
    Rect::new(x, y, w, h)
}

/// What is known about the nodes of a document, while it is put together.
struct Reader {
    strings: Vec<Arc<str>>,
    own: Document,
    /// The nodes in each node.
    inside: Vec<Vec<usize>>,
    /// The boxes of each node.
    boxes: Vec<Vec<usize>>,
    /// The parts of each text.
    slices: Vec<Vec<Slice>>,
    numbers: Vec<Option<usize>>,
    extras: Vec<Extra>,
    /// Whether a text of nothing but spaces came last, which isn't seen.
    has_space: Cell<bool>,
}

/// Reads what the browser says about a page. The element that is wanted has
/// the number 0.
pub(crate) fn read(snapshot: Json, extras: Vec<Extra>) -> Option<Element> {
    let snapshot: Snapshot = serde_json::from_value(snapshot).ok()?;
    let own = snapshot.documents.into_iter().next()?;
    let strings: Vec<Arc<str>> = snapshot.strings.into_iter().map(Arc::from).collect();
    let count = own.nodes.parent_index.len();
    let mut reader = Reader {
        inside: vec![Vec::new(); count],
        boxes: vec![Vec::new(); count],
        slices: vec![Vec::new(); own.layout.node_index.len()],
        numbers: vec![None; count],
        has_space: Cell::new(false),
        strings,
        own,
        extras,
    };
    reader.sort();
    let root = reader.numbers.iter().position(|own| *own == Some(0))?;
    let mut found = Vec::new();
    reader.node(root, &mut found);
    found.into_iter().find_map(|kid| match kid {
        Kid::Element(own) => Some(own),
        Kid::Text(_) => None,
    })
}

impl Reader {
    fn string(&self, at: i64) -> &str {
        let own = usize::try_from(at).ok().and_then(|at| self.strings.get(at));
        own.map_or("", |own| &**own)
    }

    /// Finds out what is in what.
    fn sort(&mut self) {
        for (at, parent) in self.own.nodes.parent_index.iter().enumerate() {
            if let Ok(parent) = usize::try_from(*parent) {
                self.inside[parent].push(at);
            }
        }
        for (at, node) in self.own.layout.node_index.iter().enumerate() {
            if let Some(own) = self.boxes.get_mut(*node) {
                own.push(at);
            }
        }
        let boxes = &self.own.text_boxes;
        for (at, layout) in boxes.layout_index.iter().enumerate() {
            let (start, length) = (boxes.start[at], boxes.length[at]);
            if let Some(own) = self.slices.get_mut(*layout) {
                own.push(Slice {
                    start,
                    end: start + length,
                    rect: rect(boxes.bounds[at]),
                });
            }
        }
        // Browsers tell from the left what is on a line, which isn't how all of
        // it is read.
        for own in &mut self.slices {
            own.sort_by_key(|own| own.start);
        }
        for at in 0..self.own.nodes.parent_index.len() {
            let mark = self.attributes(at).find(|(name, _)| *name == MARK);
            self.numbers[at] = mark.and_then(|(_, own)| own.parse().ok());
        }
    }

    fn attributes(&self, node: usize) -> impl Iterator<Item = (&str, &str)> {
        let own = self.own.nodes.attributes.get(node);
        let own = own.map_or(&[][..], Vec::as_slice);
        let (pairs, _) = own.as_chunks::<2>();
        pairs
            .iter()
            .map(|[name, value]| (self.string(*name), self.string(*value)))
    }

    /// The nodes that are shown in a node, in order. What is put into a custom
    /// element is in the slot that shows it.
    fn kids(&self, node: usize) -> Vec<usize> {
        let mut kids = self.inside[node].clone();
        // Browsers name what styles add before anything else that is there.
        let place = |kid: &usize| match self.string(self.own.nodes.node_name[*kid]) {
            "::marker" => 0,
            "::before" => 1,
            "::after" => 3,
            _ => 2,
        };
        kids.sort_by_key(place);
        kids
    }

    fn style(&self, layout: usize) -> Style {
        let own = self.own.layout.styles[layout].iter();
        Style::new(own.map(|at| {
            let own = usize::try_from(*at)
                .ok()
                .and_then(|at| self.strings.get(at));
            own.cloned().unwrap_or_else(|| Arc::from(""))
        }))
    }

    fn text(&self, node: usize, layout: usize) -> Option<Text> {
        let slices = &self.slices[layout];
        let shown = self.string(self.own.layout.text[layout]);
        if slices.is_empty() {
            if !shown.is_empty() && shown.trim().is_empty() {
                self.has_space.set(true);
            }
            return None;
        }
        let shown: Vec<u16> = shown.encode_utf16().collect();
        let written = self.string(self.own.nodes.node_value[node]);
        let written: Vec<u16> = written.encode_utf16().collect();
        let parent = self.own.nodes.parent_index[node];
        let parent = usize::try_from(parent).unwrap_or(node);
        let mut texts = self.inside[parent].iter();
        let texts = texts
            .by_ref()
            .filter(|kid| self.own.nodes.node_type[**kid] == 3);
        let nth = texts.take_while(|kid| **kid != node).count();
        let place = self.numbers[parent].map(|number| (number, nth));
        let mut slices = slices.clone();
        let lines = place.and_then(|(number, nth)| self.extras.get(number)?.lines.get(nth));
        if let Some(lines) = lines.filter(|own| own.len() == slices.len()) {
            for (slice, line) in slices.iter_mut().zip(lines) {
                slice.rect = rect(*line);
            }
        }
        Some(Text {
            node: self.own.nodes.backend_node_id[parent],
            place,
            written: if written.len() == shown.len() {
                written
            } else {
                shown.clone()
            },
            shown,
            slices,
            is_apart: self.has_space.take(),
            style: self.style(layout),
            paint: self.paint(layout),
        })
    }

    /// Which one a node is for the script on the page, and what that says
    /// about it.
    fn known(&self, node: usize, tag: &str) -> (Option<usize>, Option<&Extra>) {
        let extra = |own: usize| self.extras.get(own);
        if !is_added(tag) {
            let number = self.numbers[node];
            return (number, number.and_then(extra));
        }
        let parent = usize::try_from(self.own.nodes.parent_index[node]).ok();
        let number = parent.and_then(|own| self.numbers[own]);
        let holder = number.and_then(extra);
        (number, holder.and_then(|own| own.added.get(tag)))
    }

    fn paint(&self, layout: usize) -> i64 {
        let own = self.own.layout.paint_orders.get(layout);
        own.copied().unwrap_or(0)
    }

    /// Whether something in a `details` is there while that is folded: what
    /// opens it, which the script has marked, and what styles add.
    fn is_outside(&self, kid: usize) -> bool {
        let name = self.string(self.own.nodes.node_name[kid]);
        name.starts_with("::") || (name == "SUMMARY" && self.numbers[kid].is_some())
    }

    /// Puts together what a node shows. Those without a box of their own only
    /// hold others.
    fn node(&self, node: usize, to: &mut Vec<Kid>) {
        let boxes = &self.boxes[node];
        let nodes = &self.own.nodes;
        let Some(first) = boxes.first().copied() else {
            for kid in self.kids(node) {
                self.node(kid, to);
            }
            return;
        };
        if nodes.node_type[node] == 3 {
            to.extend(self.text(node, first).map(Kid::Text));
            return;
        }
        let tag = self.string(nodes.node_name[node]).to_lowercase();
        let (number, extra) = self.known(node, &tag);
        let mut own = Element {
            tag,
            number,
            attributes: self
                .attributes(node)
                .filter(|(name, _)| *name != MARK)
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .collect(),
            rect: rect(self.own.layout.bounds[first]),
            whole: None,
            style: self.style(first),
            paint: self.paint(first),
            kids: Vec::new(),
            extra: extra.cloned().unwrap_or_default(),
        };
        // What styles add has its words beside its box.
        let words = boxes[1..].iter();
        let words = words.filter_map(|layout| self.text(node, *layout));
        own.kids.extend(words.map(Kid::Text));
        let mut kids = self.kids(node);
        if own.extra.folded {
            kids.retain(|kid| own.tag == "details" && self.is_outside(*kid));
        }
        for kid in kids {
            self.node(kid, &mut own.kids);
        }
        to.push(Kid::Element(own));
    }
}

/// Whether styles add something with this name before or after what is in an
/// element.
fn is_added(tag: &str) -> bool {
    matches!(tag, "::before" | "::after")
}

impl Element {
    /// What it is called for the script on the page when it is something that
    /// styles add, and nothing otherwise.
    pub fn added(&self) -> &str {
        Some(self.tag.as_str())
            .filter(|tag| is_added(tag))
            .unwrap_or_default()
    }

    pub fn attribute(&self, name: &str) -> Option<&str> {
        let own = self.attributes.iter().find(|(own, _)| own == name);
        own.map(|(_, value)| value.as_str())
    }

    /// A size or place as its styles have it.
    pub fn said(&self, name: &str) -> &str {
        self.extra.said.get(name).map_or("", String::as_str)
    }

    /// The elements in it.
    pub fn elements(&self) -> impl Iterator<Item = &Self> {
        self.kids.iter().filter_map(|kid| match kid {
            Kid::Element(own) => Some(own),
            Kid::Text(_) => None,
        })
    }

    /// Looks at it and everything in it.
    pub fn walk<'a>(&'a self, look: &mut impl FnMut(&'a Self)) {
        look(self);
        self.elements().for_each(|own| own.walk(look));
    }

    /// The box inside of its border and padding.
    pub fn room(&self) -> Rect {
        let (border, padding) = (self.style.borders(), self.style.padding());
        let side = |at: usize| border[at] + padding[at];
        Rect::new(
            self.rect.x + side(3),
            self.rect.y + side(0),
            (self.rect.w - side(1) - side(3)).max(0.0),
            (self.rect.h - side(0) - side(2)).max(0.0),
        )
    }

    /// The words in it, in few letters.
    pub fn words(&self, most: usize) -> String {
        fn gather(own: &Element, most: usize, words: &mut String, end: &mut Option<Rect>) {
            for kid in &own.kids {
                if words.len() >= most * 4 {
                    return;
                }
                match kid {
                    Kid::Element(own) => gather(own, most, words, end),
                    Kid::Text(own) => {
                        let start = own.slices.first().map(|slice| slice.rect);
                        // A word can be in several elements.
                        if !matches!((&*end, start), (Some(end), Some(own)) if goes_on(end, &own)) {
                            words.push(' ');
                        }
                        words.push_str(&String::from_utf16_lossy(&own.written));
                        *end = own.slices.last().map(|slice| slice.rect);
                    }
                }
            }
        }
        let mut words = String::new();
        gather(self, most, &mut words, &mut None);
        let mut words = words.split_whitespace().collect::<Vec<_>>().join(" ");
        if let Some((end, _)) = words.char_indices().nth(most) {
            words.truncate(end);
        }
        words
    }
}

/// Whether letters are right beside others on the same line, without room for
/// a space.
fn goes_on(before: &Rect, after: &Rect) -> bool {
    let high = before.h.min(after.h);
    let shared = before.bottom().min(after.bottom()) - before.y.max(after.y);
    let gap = (after.x - before.right()).max(before.x - after.right());
    shared > high * 0.5 && gap.abs() < high * 0.1
}

#[cfg(test)]
#[path = "tree_tests.rs"]
mod tests;
