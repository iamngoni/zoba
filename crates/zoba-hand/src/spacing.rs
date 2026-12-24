//
//  Zoba
//  spacing.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Changing the spaces of a layout where they are: the gaps between layers,
//! and the padding around them.
//!
//! Each space has a handle in its middle while the pointer is in the layer
//! that is selected. ⇧ goes in tens, ⌥ changes the other side too, or both
//! kinds of gaps, and both keys together change all sides.

use zoba_doc::{Draft, EditError, Layout, Rect};
use zoba_draw::Place;
use zoba_file::{Bind, Edges, Gap, Key, LayoutMode, Real, Value};
use zoba_layout::{Space, SpaceKind, spaces};
use zoba_view::Affine;

use crate::{
    drag::{Drag, Part},
    easel::{Easel, Hang, Pen, label, number},
    event::Keys,
    hand::{Base, Hand, STILL},
    show::Inks,
};

/// How far the handle of some padding is from its side at least, in points.
/// Closer to it is what resizes the layer.
const INSIDE: f64 = 10.0;
/// How long a handle is.
const LONG: f64 = 16.0;
/// How close to it the pointer has to be.
const REACH: f64 = 5.0;
/// In what steps ⇧ goes.
const STEP: f64 = 10.0;

/// The handle of a space: a short line along its middle.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bar {
    pub kind: SpaceKind,
    /// Its ends, on the canvas.
    pub ends: [Place; 2],
}

impl Bar {
    fn middle(&self) -> Place {
        let [from, to] = self.ends;
        (f64::midpoint(from.0, to.0), f64::midpoint(from.1, to.1))
    }

    /// How far a point of the canvas is from it.
    fn away(&self, (x, y): Place) -> f64 {
        let [from, to] = self.ends;
        let (w, h) = (to.0 - from.0, to.1 - from.1);
        let done = (x - from.0) * w + (y - from.1) * h;
        let share = (done / (w * w + h * h).max(1e-9)).clamp(0.0, 1.0);
        (from.0 + w * share - x).hypot(from.1 + h * share - y)
    }
}

/// Whether a space is dragged to the left and right, not up and down.
pub(crate) const fn goes_across(kind: SpaceKind) -> bool {
    matches!(
        kind,
        SpaceKind::Columns | SpaceKind::Left | SpaceKind::Right
    )
}

/// How large a space is.
const fn size_of(layout: &Layout, kind: SpaceKind) -> f64 {
    match kind {
        SpaceKind::Columns => layout.column_gap,
        SpaceKind::Rows => layout.row_gap,
        SpaceKind::Top => layout.padding.top,
        SpaceKind::Right => layout.padding.right,
        SpaceKind::Bottom => layout.padding.bottom,
        SpaceKind::Left => layout.padding.left,
    }
}

/// The spaces that change together with one, with the keys that are held.
fn along_with(kind: SpaceKind, keys: Keys) -> Vec<SpaceKind> {
    use SpaceKind::{Bottom, Columns, Left, Right, Rows, Top};
    let other = match kind {
        Columns => Rows,
        Rows => Columns,
        Top => Bottom,
        Bottom => Top,
        Left => Right,
        Right => Left,
    };
    match kind {
        _ if !keys.alt => vec![kind],
        Columns | Rows => vec![kind, other],
        _ if keys.shift => vec![Top, Right, Bottom, Left],
        _ => vec![kind, other],
    }
}

/// The handles of a layer's spaces. `seen` is what one sees of it, in its own
/// space.
fn bars_of(all: &[Space], size: (f64, f64), way: &Affine, seen: &Rect) -> Vec<Bar> {
    let zoom = way.scale().max(1e-9);
    let inside = INSIDE / zoom;
    let bar = |space: &Space| {
        let area = &space.area;
        let across = goes_across(space.kind);
        let (start, end) = if across {
            (area.y.max(seen.y), area.bottom().min(seen.bottom()))
        } else {
            (area.x.max(seen.x), area.right().min(seen.right()))
        };
        // In the middle of what can be seen of it.
        let along = f64::midpoint(start, end);
        let half = (LONG / zoom).min((end - start) * 0.7) / 2.0;
        let (x, y) = area.center();
        let place = match space.kind {
            SpaceKind::Columns => x,
            SpaceKind::Rows => y,
            SpaceKind::Left => x.max(inside),
            SpaceKind::Top => y.max(inside),
            SpaceKind::Right => x.min(size.0 - inside),
            SpaceKind::Bottom => y.min(size.1 - inside),
        };
        let ends = [along - half, along + half].map(|along| {
            if across {
                way.apply(place, along)
            } else {
                way.apply(along, place)
            }
        });
        (half > 0.0).then_some(Bar {
            kind: space.kind,
            ends,
        })
    };
    all.iter().filter_map(bar).collect()
}

impl Hand {
    /// The layer whose spaces can be changed, when only one with a layout is
    /// selected, and nothing else goes on.
    fn spaced(&self) -> Option<Part> {
        let [only] = &self.picked[..] else {
            return None;
        };
        if !self.is_selecting() {
            return None;
        }
        let part = Part::new(self.view(), self.page, only)?;
        let node = part.node();
        let has_spaces = node.layout.mode != LayoutMode::Free && !node.locked;
        let is_roomy = self.frame().is_some_and(|own| own.is_roomy(&self.camera));
        (has_spaces && is_roomy).then_some(part)
    }

    /// The handles of the spaces of what is selected, while the pointer is in
    /// it.
    fn bars(&self) -> Vec<Bar> {
        let is_inside = || {
            let at = self.pointer.map(|at| self.camera.page(at));
            let frame = self.frame();
            at.is_some_and(|at| frame.is_some_and(|own| own.holds(at)))
        };
        let is_on = match &self.drag {
            None => is_inside(),
            Some(drag) => matches!(drag, Drag::Space(_)),
        };
        let Some(part) = is_on.then(|| self.spaced()).flatten() else {
            return Vec::new();
        };
        let way = self.camera.way().after(&part.placed().way);
        let canvas = Rect::new(0.0, 0.0, self.size.0, self.size.1);
        let seen = way.back().unwrap_or_default().around(&canvas);
        let node = part.node();
        bars_of(&spaces(node), (node.rect.w, node.rect.h), &way, &seen)
    }

    /// The handle of a space at a point of the canvas.
    pub(crate) fn bar_at(&self, at: Place) -> Option<Bar> {
        let near = self.bars().into_iter().map(|bar| (bar.away(at), bar));
        let near = near.filter(|(away, _)| *away <= REACH);
        let nearest = near.min_by(|one, other| one.0.total_cmp(&other.0));
        nearest.map(|(_, bar)| bar)
    }

    /// Draws the handles, and the spaces that change with the one the pointer
    /// has hold of or is over.
    pub(crate) fn draw_spaces(&mut self, easel: &Easel<'_>, inks: &Inks) {
        let bars = self.bars();
        let Some(part) = self.spaced().filter(|_| !bars.is_empty()) else {
            return;
        };
        let over = self.pointer.filter(|at| self.hold_at(*at).is_none());
        let held = match &self.drag {
            Some(Drag::Space(own)) => Some(own.kind),
            _ => over.and_then(|at| self.bar_at(at)).map(|bar| bar.kind),
        };
        let lit = held.map_or_else(Vec::new, |kind| along_with(kind, self.keys));
        let way = self.camera.way().after(&part.placed().way);
        let node = part.node();
        for space in spaces(node).iter().filter(|own| lit.contains(&own.kind)) {
            let pen = Pen::new(inks.near.with_alpha(110), 1.0);
            let inside = inks.near.with_alpha(44);
            easel.quad(&way.corners(&space.area), pen, Some(inside));
        }
        for bar in &bars {
            let [from, to] = bar.ends;
            let width = if lit.contains(&bar.kind) { 4.0 } else { 3.0 };
            easel.stick(from, to, Pen::new(inks.paper.with_alpha(220), width + 2.0));
            easel.stick(from, to, Pen::new(inks.near, width));
        }
        // While it is dragged, that is said beside the pointer.
        let near = over.and_then(|at| self.bar_at(at));
        if let Some(bar) = near.filter(|_| self.drag.is_none()) {
            let text = number(size_of(&node.layout, bar.kind));
            let set = label(&mut self.artist, &text, 500.0, None);
            let (x, y) = bar.middle();
            let (at, hang) = if goes_across(bar.kind) {
                ((x, y + LONG / 2.0 + 6.0), Hang::Below)
            } else {
                ((x + LONG / 2.0 + 14.0 + set.size.w / 2.0, y), Hang::Middle)
            };
            easel.tag(&set, at, hang, inks.near, inks.paper);
        }
    }
}

/// A space that somebody drags.
pub(crate) struct Spacing {
    base: Base,
    part: Part,
    pub kind: SpaceKind,
    /// Where the pointer went down on the canvas.
    start: Place,
    is_moved: bool,
}

impl Spacing {
    pub fn new(hand: &Hand, kind: SpaceKind, at: Place) -> Option<Self> {
        Some(Self {
            base: hand.base(),
            part: hand.spaced()?,
            kind,
            start: at,
            is_moved: false,
        })
    }

    pub fn moved(&mut self, hand: &mut Hand, to: Place) {
        let far = (to.0 - self.start.0).hypot(to.1 - self.start.1);
        if !self.is_moved && far < STILL {
            return;
        }
        self.is_moved = true;
        let way = hand.camera.way().after(&self.part.placed().way);
        let back = way.back().unwrap_or_default();
        let (from, to) = (
            back.apply(self.start.0, self.start.1),
            back.apply(to.0, to.1),
        );
        // Towards the middle of the layer there is more of it.
        let by = match self.kind {
            SpaceKind::Columns | SpaceKind::Left => to.0 - from.0,
            SpaceKind::Right => from.0 - to.0,
            SpaceKind::Rows | SpaceKind::Top => to.1 - from.1,
            SpaceKind::Bottom => from.1 - to.1,
        };
        let was = size_of(&self.part.node().layout, self.kind);
        let step = if hand.keys.shift && !hand.keys.alt {
            STEP
        } else {
            1.0
        };
        // Layers that overlap can go on doing so.
        let now = (((was + by) / step).round() * step).max(was.min(0.0));
        let kinds = along_with(self.kind, hand.keys);
        // What doesn't fit is told by nothing changing.
        let _ = hand.attempt(&self.base, |draft, _| self.write(draft, &kinds, now));
        hand.shows.says = Some(number(now));
    }

    fn write(&self, draft: &mut Draft, kinds: &[SpaceKind], now: f64) -> Result<(), EditError> {
        let own = draft.part(&self.part.path)?.layer;
        let now = Bind::Is(Real::new(now).unwrap_or(Real::ZERO));
        let layout = &self.part.node().layout;
        let is_gap = matches!(self.kind, SpaceKind::Columns | SpaceKind::Rows);
        let (key, value) = if is_gap {
            let mut gap = match own.get(Key::Gap) {
                Some(Value::Gap(gap)) => Gap::clone(gap),
                _ => Gap {
                    row: Bind::Is(Real::ZERO),
                    column: Bind::Is(Real::ZERO),
                },
            };
            // With a single line there is only one gap, so one number will do.
            let is_only = match layout.mode {
                LayoutMode::Column => true,
                LayoutMode::Row => !layout.wrap,
                _ => false,
            };
            if is_only || kinds.contains(&SpaceKind::Columns) {
                gap.column = now.clone();
            }
            if is_only || kinds.contains(&SpaceKind::Rows) {
                gap.row = now;
            }
            (Key::Gap, Value::Gap(gap.into()))
        } else {
            let mut sides = match own.get(Key::Padding) {
                Some(Value::Edges(edges)) => Edges::clone(edges),
                _ => Edges::all(Bind::Is(Real::ZERO)),
            };
            for kind in kinds {
                let side = match kind {
                    SpaceKind::Top => &mut sides.top,
                    SpaceKind::Right => &mut sides.right,
                    SpaceKind::Bottom => &mut sides.bottom,
                    _ => &mut sides.left,
                };
                *side = now.clone();
            }
            (Key::Padding, Value::Edges(sides.into()))
        };
        draft.set(&self.part.path, key, Some(value))
    }

    pub fn end(self, hand: &mut Hand) {
        let what = match self.kind {
            SpaceKind::Columns | SpaceKind::Rows => "gap",
            _ => "padding",
        };
        let called = hand.called(std::slice::from_ref(&self.part.path));
        hand.keep(format!("Changed the {what} of {called}"), None);
    }
}

#[cfg(test)]
#[path = "spacing_tests.rs"]
mod tests;
