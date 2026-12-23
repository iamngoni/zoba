//
//  Zoba
//  fit.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Whether things fit where they are.

use std::sync::Arc;

use zoba_doc::{Node, Rect, Shape, Sizing};
use zoba_file::{Id, LayoutMode};

use super::{Edge, Finding, Problem};
use crate::{Laid, check::sight::shared, laid::Placed};

/// How far something may stick out before anybody sees it.
const SLACK: f64 = 1.0;

/// How big a frame has to be to count as a screen.
const SCREEN: f64 = 120.0;

/// Whether a layer that should be seen has no size.
pub(super) fn no_size(placed: Placed<'_>) -> Option<Problem> {
    let node = placed.node;
    let (w, h) = (node.rect.w, node.rect.h);
    let (is_thin, is_flat) = (w < 0.01, h < 0.01);
    if !is_thin && !is_flat {
        return None;
    }
    // A line has only one size.
    if is_thin != is_flat && !node.borders.is_empty() {
        return None;
    }
    let is_meant = is_thin && node.w == Sizing::Is(0.0) || is_flat && node.h == Sizing::Is(0.0);
    let shows = match &node.shape {
        Shape::Frame => {
            !node.fills.is_empty() || !node.borders.is_empty() || !node.children.is_empty()
        }
        Shape::Rect
        | Shape::Ellipse { .. }
        | Shape::Polygon { .. }
        | Shape::Path { .. }
        | Shape::Icon(_)
        | Shape::Script { .. }
        | Shape::Web { .. } => true,
        Shape::Group { .. } | Shape::Text(_) | Shape::Note { .. } | Shape::Missing(_) => false,
    };
    if is_meant || !shows {
        return None;
    }
    let is_shared = is_thin && node.w == Sizing::Fill || is_flat && node.h == Sizing::Fill;
    Some(Problem::NoSize {
        w,
        h,
        is_squeezed: is_shared && placed.parent.is_some(),
    })
}

/// A frame that has too little room for what is laid out in it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Full {
    /// Where it sticks out.
    pub side: Edge,
    /// The box around everything in it, in the frame's own space.
    pub all: Rect,
    needs: f64,
    has: f64,
    is_padding: bool,
}

impl Full {
    pub const fn problem(&self, is_cut: bool) -> Problem {
        Problem::TooFull {
            needs: self.needs,
            has: self.has,
            side: self.side,
            is_cut,
            is_padding: self.is_padding,
        }
    }
}

/// Whether what is laid out in a frame needs more than there is, across and
/// down.
pub(super) fn too_full(node: &Node) -> Vec<Full> {
    if !matches!(node.shape, Shape::Frame) || node.layout.mode == LayoutMode::Free {
        return Vec::new();
    }
    let flow = node.children.iter().filter(|child| !child.free);
    let all = flow
        .map(Node::bounds)
        .reduce(|all, child| all.union(&child));
    let Some(all) = all else {
        return Vec::new();
    };
    let pad = node.layout.padding;
    let judge = |(start, needs): (f64, f64),
                 size: f64,
                 (before, after): (f64, f64),
                 (first, last): (Edge, Edge)| {
        let (early, late) = (before - start, start + needs - (size - after));
        (early.max(0.0) + late.max(0.0) > SLACK).then(|| Full {
            side: if late >= early { last } else { first },
            all,
            needs,
            has: (size - before - after).max(0.0),
            is_padding: start >= -SLACK && start + needs <= size + SLACK,
        })
    };
    let across = judge(
        (all.x, all.w),
        node.rect.w,
        (pad.left, pad.right),
        (Edge::Left, Edge::Right),
    );
    let down = judge(
        (all.y, all.h),
        node.rect.h,
        (pad.top, pad.bottom),
        (Edge::Top, Edge::Bottom),
    );
    across.into_iter().chain(down).collect()
}

/// Whether a layer is entirely outside the frame that would cut it off.
pub(super) fn out_of_sight(frame: &Node, child: &Node) -> Option<Problem> {
    let bounds = child.bounds();
    if frame.rect.w < SLACK || frame.rect.h < SLACK || bounds.w < SLACK || bounds.h < SLACK {
        return None;
    }
    // What is laid out one after another may be scrolled to.
    if !child.free && frame.layout.mode != LayoutMode::Free {
        return None;
    }
    let own = Rect::new(-frame.origin.0, -frame.origin.1, frame.rect.w, frame.rect.h);
    (!own.overlaps(&bounds)).then(|| Problem::OutOfSight(frame.into()))
}

/// Finds screens that are partly on top of each other. At least one of each
/// pair is in `tops`.
pub(super) fn screens(page: &[Arc<Laid>], tops: &[Id], found: &mut Vec<Finding>) {
    let is_screen = |laid: &&Arc<Laid>| {
        let Rect { w, h, .. } = laid.node.rect;
        matches!(laid.node.shape, Shape::Frame) && w >= SCREEN && h >= SCREEN
    };
    let screens: Vec<&Arc<Laid>> = page.iter().filter(is_screen).collect();
    let is_asked = |laid: &Laid| tops.contains(&laid.node.path.first());
    for (at, one) in screens.iter().enumerate() {
        for other in &screens[at + 1..] {
            if !is_asked(one) && !is_asked(other) {
                continue;
            }
            let (a, b) = (one.node.bounds(), other.node.bounds());
            let both = shared(&a, &b);
            if both.w <= SLACK || both.h <= SLACK {
                continue;
            }
            // One that is all inside another was put there.
            let is_all = |of: &Rect| both.w >= of.w - SLACK && both.h >= of.h - SLACK;
            if is_all(&a) || is_all(&b) {
                continue;
            }
            found.push(Finding::new(
                &other.node,
                Problem::ScreensOverlap {
                    other: (&one.node).into(),
                    w: both.w,
                    h: both.h,
                },
            ));
        }
    }
}

#[cfg(test)]
#[path = "fit_tests.rs"]
mod tests;
