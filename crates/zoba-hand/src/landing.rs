//
//  Zoba
//  landing.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What a layer that is dragged or drawn ends up in, and where in it.

use zoba_doc::{At, Node, Rect, Shape};
use zoba_file::{Id, Key, LayoutMode, Path};
use zoba_view::{Affine, Placed, View};

use crate::pick;

/// Where layers go when they are let go of.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Landing {
    /// What they will be in: a page, a frame, or a slot of a use.
    pub into: Path,
    /// Where among what is in it already.
    pub at: At,
    /// Whether its layout says where they are.
    pub flows: bool,
    /// From the space inside it to the page's.
    pub way: Affine,
    /// How big it is. A page has no size.
    pub room: Option<(f64, f64)>,
    /// A line on the page where they would go between others.
    pub line: Option<[(f64, f64); 2]>,
}

/// What is dragged, or about to be drawn.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Cargo<'a> {
    /// The layers that move. They can't end up in themselves.
    pub moving: &'a [Path],
    /// Whether copies of them move, so that they are still where they were.
    pub copies: bool,
    /// How big it is. It doesn't fall into what is smaller.
    pub size: (f64, f64),
    /// Whether there is a screen in it. Those only go into what is larger
    /// both ways.
    pub is_screen: bool,
    /// What it is in now. However small that is, it can stay there.
    pub home: Option<&'a Path>,
}

impl Landing {
    /// On the page itself.
    pub fn on_page(page: Id) -> Self {
        Self {
            into: page.into(),
            at: At::End,
            flows: false,
            way: Affine::HERE,
            room: None,
            line: None,
        }
    }

    /// In a layer, with everything that is in it already below.
    fn over(placed: Placed<'_>) -> Self {
        let node = placed.node;
        Self {
            into: node.path.clone(),
            at: At::End,
            flows: false,
            way: placed
                .way
                .after(&Affine::moved(node.origin.0, node.origin.1)),
            room: Some((node.rect.w, node.rect.h)),
            line: None,
        }
    }

    /// In the innermost frame at a point of the page.
    pub fn at(view: &View, page: Id, at: (f64, f64), cargo: &Cargo<'_>) -> Self {
        let tops = view.page(page);
        let found = tops
            .iter()
            .rev()
            .find_map(|laid| innermost(view, laid.placed(), at, cargo));
        found.map_or_else(
            || Self::on_page(page),
            |placed| Self::inside(placed, at, cargo),
        )
    }

    /// In a certain layer, near a point of the page.
    pub fn into(view: &View, into: &Path, at: (f64, f64), cargo: &Cargo<'_>) -> Option<Self> {
        let laid = view.holder(into)?;
        Some(Self::inside(laid.find(into)?, at, cargo))
    }

    fn inside(placed: Placed<'_>, at: (f64, f64), cargo: &Cargo<'_>) -> Self {
        let mut landing = Self::over(placed);
        if placed.node.layout.mode != LayoutMode::Free {
            landing.flows = true;
            let (x, y) = placed.way.back().unwrap_or_default().apply(at.0, at.1);
            let gone = if cargo.copies { &[] } else { cargo.moving };
            let (among, line) = among(placed.node, (x, y), gone);
            landing.at = among;
            landing.line = line.map(|line| line.map(|(x, y)| placed.way.apply(x, y)));
        }
        landing
    }

    /// Where a layer is now.
    pub fn of(view: &View, page: Id, path: &Path) -> Option<Self> {
        let laid = view.holder(path)?;
        let line = laid.line(path);
        let own = line.last()?;
        let Some(parent) = own.parent else {
            return Some(Self::on_page(page));
        };
        let around = line[line.len() - 2];
        let mut landing = Self::over(around);
        landing.flows = parent.layout.mode != LayoutMode::Free && !own.node.free;
        Some(landing)
    }
}

/// The innermost frame at a point that layers can be put in.
fn innermost<'a>(
    view: &View,
    placed: Placed<'a>,
    at: (f64, f64),
    cargo: &Cargo<'_>,
) -> Option<Placed<'a>> {
    let node = placed.node;
    if node.opacity <= 0.0 || node.locked || cargo.moving.contains(&node.path) {
        return None;
    }
    let (x, y) = placed.way.back()?.apply(at.0, at.1);
    let is_group = matches!(node.shape, Shape::Group { combine: None });
    if !placed.own().holds(x, y) && !is_group {
        return None;
    }
    let inner = placed
        .children()
        .rev()
        .find_map(|child| innermost(view, child, at, cargo));
    if inner.is_some() {
        return inner;
    }
    let (w, h) = cargo.size;
    let is_big_enough = cargo.home == Some(&node.path)
        || if cargo.is_screen {
            node.rect.w > w && node.rect.h > h
        } else {
            node.rect.w * node.rect.h > w * h
        };
    let holds = if node.path.as_id().is_none() {
        // Of a component, a use can only fill the slots.
        let layer = view.doc().layer(node.path.last());
        layer.is_some_and(|layer| layer.is_on(Key::Slot))
    } else {
        // A group is as big as what is in it. Only what was in it stays in it.
        let is_own = || {
            let children = node.children.iter();
            children
                .map(|child| &child.path)
                .any(|own| cargo.moving.contains(own))
        };
        match &node.shape {
            Shape::Frame => node.of.is_none() && (is_own() || !is_artwork(node)),
            Shape::Group { .. } => is_own() && placed.own().holds(x, y),
            _ => false,
        }
    };
    (holds && is_big_enough).then_some(placed)
}

/// Whether a frame is a drawing, such as a logo: only shapes, on nothing, and
/// at least one of them drawn. What is dragged across it doesn't become a part
/// of it.
fn is_artwork(node: &Node) -> bool {
    fn look(node: &Node, has_path: &mut bool) -> bool {
        *has_path |= matches!(node.shape, Shape::Path { .. });
        match node.shape {
            Shape::Rect | Shape::Ellipse { .. } | Shape::Polygon { .. } | Shape::Path { .. } => {
                true
            }
            Shape::Group { .. } => node.children.iter().all(|own| look(own, has_path)),
            _ => false,
        }
    }
    let is_bare = node.fills.is_empty() && node.borders.is_empty();
    let is_free = node.layout.mode == LayoutMode::Free;
    let mut has_path = false;
    is_bare && is_free && node.children.iter().all(|own| look(own, &mut has_path)) && has_path
}

/// Where in a layout something at a point goes, and the line that shows it, in
/// the space of the frame.
fn among(node: &Node, (x, y): (f64, f64), gone: &[Path]) -> (At, Option<[(f64, f64); 2]>) {
    let layout = &node.layout;
    let inner = Rect::new(
        layout.padding.left,
        layout.padding.top,
        (node.rect.w - layout.padding.left - layout.padding.right).max(0.0),
        (node.rect.h - layout.padding.top - layout.padding.bottom).max(0.0),
    );
    let flowing = node.children.iter().filter(|child| !child.free);
    let boxes: Vec<(Id, Rect)> = flowing
        .filter(|child| !gone.contains(&child.path))
        .map(|child| (child.path.last(), child.bounds()))
        .collect();
    if boxes.is_empty() {
        return (At::End, None);
    }
    if layout.mode == LayoutMode::Column {
        let next = boxes.iter().position(|(_, own)| y < own.center().1);
        let edge = edge(next, layout.row_gap, inner.y, boxes.len(), |at| {
            (boxes[at].1.y, boxes[at].1.bottom())
        });
        let line = [(inner.x, edge), (inner.right(), edge)];
        return (before(&boxes, next), Some(line));
    }
    let lines = lines(&boxes);
    let holds = |range: &std::ops::Range<usize>| {
        let bottom = boxes[range.clone()].iter().map(|(_, own)| own.bottom());
        y < bottom.fold(f64::MIN, f64::max) + layout.row_gap / 2.0
    };
    let row = lines.iter().find(|range| holds(range)).or(lines.last());
    let Some(row) = row.cloned() else {
        return (At::End, None);
    };
    let own = &boxes[row.clone()];
    let next = own.iter().position(|(_, own)| x < own.center().0);
    let edge = edge(next, layout.column_gap, inner.x, own.len(), |at| {
        (own[at].1.x, own[at].1.right())
    });
    // A single row is as high as the frame, and others as what is in them.
    let (top, bottom) = if lines.len() == 1 {
        (inner.y, inner.bottom())
    } else {
        let around = own.iter().map(|(_, own)| *own);
        let around = around.reduce(|all, one| all.union(&one)).unwrap_or(inner);
        (around.y, around.bottom())
    };
    let next = next.map(|at| at + row.start);
    let next = next.or_else(|| (row.end < boxes.len()).then_some(row.end));
    (before(&boxes, next), Some([(edge, top), (edge, bottom)]))
}

fn before(boxes: &[(Id, Rect)], next: Option<usize>) -> At {
    next.map_or(At::End, |next| At::Before(boxes[next].0))
}

/// Where the line goes: in the middle between two, or beside the outer ones.
fn edge(
    next: Option<usize>,
    gap: f64,
    start: f64,
    count: usize,
    span: impl Fn(usize) -> (f64, f64),
) -> f64 {
    match next {
        Some(0) => (span(0).0 - gap / 2.0).max(start.min(span(0).0) / 2.0),
        Some(at) => f64::midpoint(span(at - 1).1, span(at).0),
        None => span(count - 1).1 + gap / 2.0,
    }
}

/// The rows that boxes in reading order are in.
fn lines(boxes: &[(Id, Rect)]) -> Vec<std::ops::Range<usize>> {
    let mut lines = Vec::new();
    let mut start = 0;
    for at in 1..boxes.len() {
        if boxes[at].1.x <= boxes[at - 1].1.x {
            lines.push(start..at);
            start = at;
        }
    }
    lines.push(start..boxes.len());
    lines
}

/// What is dragged, when it is these layers. `home` is what all of them are
/// in.
pub(crate) fn cargo<'a>(view: &View, moving: &'a [Path], home: Option<&'a Path>) -> Cargo<'a> {
    let mut is_screen = false;
    let mut around: Option<Rect> = None;
    for path in moving {
        let Some(laid) = view.holder(path) else {
            continue;
        };
        let Some(placed) = laid.find(path) else {
            continue;
        };
        is_screen |= laid.node.path == *path && pick::is_screen(&laid);
        let bounds = placed.bounds();
        around = Some(around.map_or(bounds, |around| around.union(&bounds)));
    }
    Cargo {
        moving,
        copies: false,
        size: around.map_or((0.0, 0.0), |around| (around.w, around.h)),
        is_screen,
        home,
    }
}

#[cfg(test)]
#[path = "landing_tests.rs"]
mod tests;
