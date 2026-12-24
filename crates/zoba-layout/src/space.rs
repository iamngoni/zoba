//
//  Zoba
//  space.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The spaces a layout keeps free, between its layers and around them.

use zoba_doc::{Node, Rect, Sides, Sizing};
use zoba_file::{Justify, LayoutMode};

use crate::{
    grid,
    place::{cells_of, flows, total},
};

/// How far two places may be apart and still count as the same.
const TINY: f64 = 1e-6;

/// What a space is between, or on which side of everything it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpaceKind {
    /// Between two columns, or two layers of a row.
    Columns,
    /// Between two rows, or two layers of a column.
    Rows,
    /// Above everything.
    Top,
    /// To the right of everything.
    Right,
    /// Below everything.
    Bottom,
    /// To the left of everything.
    Left,
}

/// A space a layout keeps free.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    /// Which one it is.
    pub kind: SpaceKind,
    /// Where it is, in the space of the frame.
    pub area: Rect,
}

impl Space {
    /// A space from one corner to another. Layers that overlap have one that
    /// goes backwards.
    fn new(kind: SpaceKind, from: (f64, f64), to: (f64, f64)) -> Self {
        let (w, h) = ((to.0 - from.0).abs(), (to.1 - from.1).abs());
        Self {
            kind,
            area: Rect::new(from.0.min(to.0), from.1.min(to.1), w, h),
        }
    }
}

/// The spaces of a frame that has been placed: its padding first, and then the
/// gaps between what is in it. Where layers are spread out over the room there
/// is, how far they are apart isn't the gap, so those aren't among them.
#[must_use]
pub fn spaces(node: &Node) -> Vec<Space> {
    let layout = &node.layout;
    let (w, h) = (node.rect.w, node.rect.h);
    let Sides {
        top,
        right,
        bottom,
        left,
    } = layout.padding;
    let inner = Rect::new(left, top, w - left - right, h - top - bottom);
    let mut all = vec![
        Space::new(SpaceKind::Top, (0.0, 0.0), (w, top)),
        Space::new(SpaceKind::Right, (w - right, 0.0), (w, h)),
        Space::new(SpaceKind::Bottom, (0.0, h - bottom), (w, h)),
        Space::new(SpaceKind::Left, (0.0, 0.0), (left, h)),
    ];
    match layout.mode {
        LayoutMode::Free => return Vec::new(),
        LayoutMode::Row => in_row(node, &inner, &mut all),
        LayoutMode::Column => in_column(node, &inner, &mut all),
        LayoutMode::Grid => in_grid(node, &inner, &mut all),
    }
    all
}

const fn is_spread(node: &Node) -> bool {
    matches!(
        node.layout.justify,
        Justify::Between | Justify::Around | Justify::Evenly
    )
}

/// The boxes of the layers a frame places, one after another.
fn boxes(node: &Node) -> impl Iterator<Item = Rect> {
    let flowing = node.children.iter().filter(|child| flows(node, child));
    flowing.map(Node::bounds)
}

fn in_row(node: &Node, inner: &Rect, all: &mut Vec<Space>) {
    let layout = &node.layout;
    let reach = |line: &[Rect]| {
        let top = line.iter().map(|own| own.y).fold(f64::MAX, f64::min);
        let bottom = line.iter().map(Rect::bottom).fold(f64::MIN, f64::max);
        (top, bottom)
    };
    let mut lines: Vec<Vec<Rect>> = Vec::new();
    for own in boxes(node) {
        // The next one of a line is no closer than the gap, and one that
        // starts a line is below all of the last.
        let is_new = |line: &Vec<Rect>| {
            let last = line.last().map_or(0.0, Rect::right);
            own.x < last + layout.column_gap - TINY && own.y >= reach(line).1 - TINY
        };
        match lines.last_mut() {
            Some(line) if !layout.wrap || !is_new(line) => line.push(own),
            _ => lines.push(vec![own]),
        }
    }
    for line in lines.iter().filter(|_| !is_spread(node)) {
        let (top, bottom) = if lines.len() == 1 {
            (inner.y, inner.bottom())
        } else {
            reach(line)
        };
        all.extend(line.windows(2).map(|pair| {
            let (from, to) = (pair[0].right(), pair[1].x);
            Space::new(SpaceKind::Columns, (from, top), (to, bottom))
        }));
    }
    all.extend(lines.windows(2).map(|pair| {
        let (from, to) = (reach(&pair[0]).1, reach(&pair[1]).0);
        Space::new(SpaceKind::Rows, (inner.x, from), (inner.right(), to))
    }));
}

fn in_column(node: &Node, inner: &Rect, all: &mut Vec<Space>) {
    if is_spread(node) {
        return;
    }
    let boxes: Vec<Rect> = boxes(node).collect();
    all.extend(boxes.windows(2).map(|pair| {
        let (from, to) = (pair[0].bottom(), pair[1].y);
        Space::new(SpaceKind::Rows, (inner.x, from), (inner.right(), to))
    }));
}

fn in_grid(node: &Node, inner: &Rect, all: &mut Vec<Space>) {
    let layout = &node.layout;
    let (cells, count) = cells_of(node);
    let flowing = || node.children.iter().filter(|child| flows(node, child));
    // A layer has the size it wished for by now, or that of its cell, which
    // comes to the same.
    let wishes: Vec<f64> = flowing()
        .map(|child| match child.w {
            Sizing::Fill => child.w_limits.0,
            _ => child.bounds().w,
        })
        .collect();
    let gap = (layout.column_gap, layout.row_gap);
    let widths = grid::column_widths(&layout.columns.0, &cells, &wishes, gap.0, Some(inner.w));
    let wishes: Vec<Option<f64>> = flowing()
        .map(|child| (child.h != Sizing::Fill).then(|| child.bounds().h))
        .collect();
    let heights = grid::row_heights(count, &cells, &wishes, gap.1, Some(inner.h));
    if heights.is_empty() {
        return;
    }
    let right = inner.x + total(widths.iter().copied(), gap.0);
    let bottom = inner.y + total(heights.iter().copied(), gap.1);
    let mut x = inner.x;
    for width in &widths[..widths.len() - 1] {
        x += width;
        let (from, to) = ((x, inner.y), (x + gap.0, bottom));
        all.push(Space::new(SpaceKind::Columns, from, to));
        x += gap.0;
    }
    let mut y = inner.y;
    for height in &heights[..heights.len() - 1] {
        y += height;
        let (from, to) = ((inner.x, y), (right, y + gap.1));
        all.push(Space::new(SpaceKind::Rows, from, to));
        y += gap.1;
    }
}

#[cfg(test)]
#[path = "space_tests.rs"]
mod tests;
