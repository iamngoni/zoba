//
//  Zoba
//  rows.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The list of layers: which rows it has, in which order, and where something
//! goes that is dropped on it.
//!
//! What a layout places is listed the way it is read, from first to last. In
//! everything else the layer in front is at the top. The screens of a page are
//! listed in the order they were made, because they don't cover each other.

use std::{collections::HashSet, hash::BuildHasher, sync::Arc};

use zoba_doc::{At, Document, Part, expand, words_of};
use zoba_file::{Combine, Id, Key, Kind, Layer, LayoutMode, PaintKind, Path, Value};
use zoba_hand::name_of;

use crate::search::{Fit, Wanted, best};

/// The most layers a search lists.
const MOST: usize = 400;

/// What a layer is, for the icon in front of its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mark {
    /// A frame that places nothing.
    Frame,
    /// A frame that places what is in it side by side.
    Row,
    /// One that places it one under another.
    Column,
    /// One that does both.
    Grid,
    /// Layers that belong together.
    Group,
    /// Shapes that are joined into one.
    Joined(Combine),
    /// A rectangle.
    Rect,
    /// A rectangle with a picture in it.
    Picture,
    /// An ellipse.
    Ellipse,
    /// A shape with corners.
    Polygon,
    /// A path.
    Path,
    /// Words.
    Text,
    /// An icon.
    Icon,
    /// A component.
    Component,
    /// The variants of a component.
    Variants,
    /// A component where it is used.
    Use,
    /// Drawn by a script.
    Script,
    /// A web page.
    Web,
    /// A note.
    Note,
    /// Something a newer Zoba made.
    Other,
}

impl Mark {
    /// What a layer is.
    #[must_use]
    pub fn of(layer: &Layer) -> Self {
        if layer.get(Key::Variants).is_some() {
            return Self::Variants;
        }
        if layer.is_component() {
            return Self::Component;
        }
        match layer.kind {
            Kind::Frame => match layer.get(Key::Layout) {
                Some(Value::Layout(LayoutMode::Row)) => Self::Row,
                Some(Value::Layout(LayoutMode::Column)) => Self::Column,
                Some(Value::Layout(LayoutMode::Grid)) => Self::Grid,
                _ => Self::Frame,
            },
            Kind::Group => match layer.get(Key::Combine) {
                Some(Value::Combine(combine)) => Self::Joined(*combine),
                _ => Self::Group,
            },
            Kind::Rect if has_picture(layer) => Self::Picture,
            Kind::Rect => Self::Rect,
            Kind::Ellipse => Self::Ellipse,
            Kind::Polygon => Self::Polygon,
            Kind::Path => Self::Path,
            Kind::Text => Self::Text,
            Kind::Icon => Self::Icon,
            Kind::Use => Self::Use,
            Kind::Script => Self::Script,
            Kind::Web => Self::Web,
            Kind::Note => Self::Note,
            Kind::Other(_) => Self::Other,
        }
    }

    /// The Lucide icon for it.
    #[must_use]
    pub const fn icon(self) -> &'static str {
        match self {
            Self::Frame => "frame",
            Self::Row => "columns-2",
            Self::Column => "rows-2",
            Self::Grid => "layout-grid",
            Self::Group => "group",
            Self::Joined(Combine::Union) => "squares-unite",
            Self::Joined(Combine::Subtract) => "squares-subtract",
            Self::Joined(Combine::Intersect) => "squares-intersect",
            Self::Joined(Combine::Exclude) => "squares-exclude",
            Self::Rect => "square",
            Self::Picture => "image",
            Self::Ellipse => "circle",
            Self::Polygon => "triangle",
            Self::Path => "spline",
            Self::Text => "type",
            Self::Icon => "star",
            Self::Component | Self::Variants => "component",
            Self::Use => "diamond",
            Self::Script => "braces",
            Self::Web => "globe",
            Self::Note => "sticky-note",
            Self::Other => "square-dashed",
        }
    }

    /// Whether it is a component, or shows one.
    #[must_use]
    pub const fn is_reuse(self) -> bool {
        matches!(self, Self::Component | Self::Variants | Self::Use)
    }
}

fn has_picture(layer: &Layer) -> bool {
    let is_picture = |kind: &PaintKind| matches!(kind, PaintKind::Image { .. });
    matches!(layer.get(Key::Fill), Some(Value::Paints(paints))
        if paints.0.iter().any(|paint| is_picture(&paint.kind)))
}

/// One row of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The layer, or the part of a use.
    pub path: Path,
    /// How far in it is.
    pub depth: usize,
    /// What it is called.
    pub name: Arc<str>,
    /// What it is.
    pub mark: Mark,
    /// Whether it has rows of its own, and whether they are shown.
    pub opens: Option<bool>,
    /// A few words at the end of the row.
    pub note: Option<Arc<str>>,
    /// Whether it isn't drawn.
    pub is_hidden: bool,
    /// Whether it can't be seen because of something it is in.
    pub is_faint: bool,
    /// Whether it can't be picked on the canvas.
    pub is_locked: bool,
}

impl Row {
    fn new(doc: &Document, layer: &Layer, path: Path, depth: usize) -> Self {
        let mark = Mark::of(layer);
        let note = (mark == Mark::Variants).then(|| {
            let count = doc.variants(layer.id).count();
            format!("{count} variant{}", if count == 1 { "" } else { "s" }).into()
        });
        Self {
            path,
            depth,
            name: name_of(doc, layer).into(),
            mark,
            opens: None,
            note,
            is_hidden: layer.is_on(Key::Hidden),
            is_faint: false,
            is_locked: layer.is_on(Key::Locked),
        }
    }
}

/// Whether the layer in front is listed first.
fn is_front_first(layer: &Layer) -> bool {
    !matches!(
        layer.get(Key::Layout),
        Some(Value::Layout(
            LayoutMode::Row | LayoutMode::Column | LayoutMode::Grid
        ))
    )
}

struct List<'a, S> {
    doc: &'a Document,
    open: &'a HashSet<Path, S>,
    rows: Vec<Row>,
}

impl<S: BuildHasher> List<'_, S> {
    fn layer(&mut self, id: Id, depth: usize, is_faint: bool) {
        let Some(layer) = self.doc.layer(id) else {
            return;
        };
        if layer.kind == Kind::Use {
            // What a use shows has to be put together first.
            if let Some(part) = expand(self.doc, id) {
                self.part(&part, depth, is_faint);
            }
            return;
        }
        let path = Path::from(id);
        let children = self.doc.children(&path);
        let mut row = Row::new(self.doc, layer, path.clone(), depth);
        let is_open = self.open.contains(&path);
        row.is_faint = is_faint;
        row.opens = (!children.is_empty()).then_some(is_open);
        let is_faint = is_faint || row.is_hidden;
        self.rows.push(row);
        if !is_open {
            return;
        }
        let mut children: Vec<Id> = children.to_vec();
        if is_front_first(layer) {
            children.reverse();
        }
        for child in children {
            self.layer(child, depth + 1, is_faint);
        }
    }

    fn part(&mut self, part: &Part<'_>, depth: usize, is_faint: bool) {
        let mut row = Row::new(part.doc, &part.layer, part.path.clone(), depth);
        if part.of.is_some() {
            row.mark = Mark::Use;
            row.note = part
                .shows
                .is_empty()
                .then(|| Arc::from("component missing"));
        }
        let is_open = self.open.contains(&part.path);
        row.is_faint = is_faint;
        row.opens = (!part.children.is_empty()).then_some(is_open);
        let is_faint = is_faint || row.is_hidden;
        self.rows.push(row);
        if !is_open {
            return;
        }
        let mut show = |child: &Part<'_>| self.part(child, depth + 1, is_faint);
        if is_front_first(&part.layer) {
            part.children.iter().rev().for_each(&mut show);
        } else {
            part.children.iter().for_each(&mut show);
        }
    }
}

/// The rows of a page, with those inside the layers that are `open`.
#[must_use]
pub fn rows<S: BuildHasher>(doc: &Document, page: Id, open: &HashSet<Path, S>) -> Vec<Row> {
    let mut list = List {
        doc,
        open,
        rows: Vec::new(),
    };
    for top in doc.children(&page.into()) {
        list.layer(*top, 0, false);
    }
    list.rows
}

/// The layers somebody looks for, on this page and then on the others. Each
/// says where it is.
#[must_use]
pub fn found(doc: &Document, page: Id, wanted: &Wanted) -> Vec<Row> {
    let others = doc.pages().iter().map(|page| page.id);
    let pages = std::iter::once(page).chain(others.filter(|other| *other != page));
    let mut all = Vec::new();
    for own in pages {
        let left = MOST.saturating_sub(all.len());
        if left == 0 {
            break;
        }
        let fits = fits(doc, own, wanted).into_iter().take(left);
        all.extend(fits.map(|(layer, _)| row_found(doc, &layer, own != page)));
    }
    all
}

/// The layers that fit some words best, on whichever page they are. Of two
/// that fit as well, the one on this page comes first. Each says where it is.
#[must_use]
pub fn fitting(doc: &Document, page: Id, wanted: &Wanted, most: usize) -> Vec<(Row, Fit)> {
    let others = doc.pages().iter().map(|page| page.id);
    let pages = std::iter::once(page).chain(others.filter(|other| *other != page));
    let all = pages.flat_map(|own| {
        let fits = fits(doc, own, wanted).into_iter();
        fits.map(move |(layer, fit)| (own, layer, fit))
    });
    let mut all: Vec<_> = all.collect();
    all.sort_by_key(|(.., fit)| std::cmp::Reverse(fit.score));
    all.truncate(most);
    all.into_iter()
        .map(|(own, layer, fit)| (row_found(doc, &layer, own != page), fit))
        .collect()
}

/// The layers of a page that fit some words, the best first. What a text says
/// counts as well, when it has a name of its own.
fn fits(doc: &Document, page: Id, wanted: &Wanted) -> Vec<(Arc<Layer>, Fit)> {
    let mut layers = Vec::new();
    doc.walk(&page.into(), &mut |layer, _| {
        layers.push(Arc::clone(layer));
        true
    });
    best(wanted, layers, |layer| {
        let kind = layer.kind.name();
        let others = match words_of(layer) {
            Some(words) => format!("{kind} {words}"),
            None => kind.to_owned(),
        };
        (name_of(doc, layer), others)
    })
}

/// A layer that was found, with the screen it is in, or the page when that is
/// another one.
fn row_found(doc: &Document, layer: &Layer, is_elsewhere: bool) -> Row {
    let mut row = Row::new(doc, layer, layer.id.into(), 0);
    let place = if is_elsewhere {
        let page = doc.page_of(layer.id).and_then(|page| doc.page(page));
        page.map(|page| page.name.to_string())
    } else {
        let top = doc.top_of(layer.id).filter(|top| *top != layer.id);
        let top = top.and_then(|top| doc.layer(top));
        top.map(|top| name_of(doc, top))
    };
    row.note = place.map(Arc::from);
    row
}

/// Everything a layer or part is in, the outermost first, without the page.
#[must_use]
pub fn holders(doc: &Document, path: &Path) -> Vec<Path> {
    let id = path.first();
    let mut all: Vec<Path> = doc.above(id).map(|layer| layer.id.into()).collect();
    all.reverse();
    if path.as_id().is_some() {
        // What fills a slot is in a part of a use, and that in others.
        let within = doc
            .layer(id)
            .map(|layer| layer.parent.clone())
            .filter(|parent| parent.as_id().is_none());
        if let Some(parent) = within {
            all.extend(inside(doc, &parent));
            all.push(parent);
        }
        return all;
    }
    all.push(id.into());
    all.extend(inside(doc, path));
    all
}

/// A use and the parts of it on the way to another part, which is the last.
/// Empty when it isn't there.
pub(crate) fn chain<'p, 'a>(whole: &'p Part<'a>, path: &Path) -> Vec<&'p Part<'a>> {
    fn line<'p, 'a>(part: &'p Part<'a>, path: &Path, way: &mut Vec<&'p Part<'a>>) -> bool {
        way.push(part);
        if part.path == *path || part.children.iter().any(|child| line(child, path, way)) {
            return true;
        }
        way.pop();
        false
    }
    let mut way = Vec::new();
    line(whole, path, &mut way);
    way
}

/// The parts of a use that hold another part, without the use.
fn inside(doc: &Document, path: &Path) -> Vec<Path> {
    let Some(whole) = expand(doc, path.first()) else {
        return Vec::new();
    };
    let mut way = chain(&whole, path);
    way.pop();
    way.iter().skip(1).map(|part| part.path.clone()).collect()
}

/// Which part of a row the pointer is over while something is dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    /// Its upper edge.
    Top,
    /// Its middle.
    Middle,
    /// Its lower edge.
    Bottom,
}

/// Where something goes that is let go of over the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Landing {
    /// What it goes into: a page or a layer.
    pub into: Path,
    /// Where among what is in there.
    pub at: At,
}

/// Where something goes that is let go of over a row. `None` when nothing can
/// go there.
#[must_use]
pub fn landing(doc: &Document, row: &Row, over: Over) -> Option<Landing> {
    // The parts of a use belong to its component.
    let id = row.path.as_id()?;
    let layer = doc.layer(id)?;
    let holds = matches!(layer.kind, Kind::Frame | Kind::Group);
    let is_open = row.opens == Some(true);
    if holds && (over == Over::Middle || (over == Over::Bottom && is_open)) {
        // Where its first row is, when they are shown.
        let is_first = !is_front_first(layer) && over == Over::Bottom;
        return Some(Landing {
            into: row.path.clone(),
            at: if is_first { At::Start } else { At::End },
        });
    }
    let parent = &layer.parent;
    let is_reversed = parent
        .as_id()
        .and_then(|parent| doc.layer(parent))
        .is_some_and(|parent| is_front_first(parent));
    // Above in the list is later in the design when the front comes first.
    let is_before = matches!(over, Over::Top) != is_reversed;
    Some(Landing {
        into: parent.clone(),
        at: if is_before {
            At::Before(id)
        } else {
            At::After(id)
        },
    })
}

#[cfg(test)]
#[path = "rows_tests.rs"]
mod tests;
