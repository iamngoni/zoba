//
//  Zoba
//  turning.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Layers that turn with the pointer, and corners that get rounder.

use serde_json::json;
use zoba_doc::{Draft, EditError, Rect};
use zoba_file::{JsonMap, Path};

use super::{moving::upright, neat, part::Part};
use crate::{
    frame::{Frame, Grip, way_of},
    hand::{Base, Hand},
    pick,
};

/// How many degrees ⇧ turns something at once.
const STEP: f64 = 15.0;

pub(crate) struct Turning {
    base: Base,
    parts: Vec<Part>,
    /// What they turn about, on the page.
    middle: (f64, f64),
    /// Which way the pointer was from there, in degrees.
    from: f64,
    /// How far they were turned already.
    start: f64,
    /// Which way the corner was that somebody has hold of.
    corner: f64,
}

impl Turning {
    pub fn new(hand: &Hand, frame: &Frame, grip: Grip, at: (f64, f64)) -> Self {
        let base = hand.base();
        let picked = pick::outermost(&base.view, &hand.picked);
        let parts = Part::all(&base.view, hand.page, &picked);
        let middle = frame.center();
        let start = match &parts[..] {
            [only] => only.node().rotate,
            _ => 0.0,
        };
        Self {
            from: direction(middle, hand.camera.page(at)),
            base,
            parts,
            middle,
            start,
            corner: way_of(&frame.way, grip),
        }
    }

    /// Which way that corner is now, in degrees clockwise from the right.
    pub fn corner(&self, hand: &Hand) -> f64 {
        let at = hand.pointer.unwrap_or_default();
        self.corner + direction(self.middle, hand.camera.page(at)) - self.from
    }

    pub fn moved(&self, hand: &mut Hand, to: (f64, f64)) {
        let by = direction(self.middle, hand.camera.page(to)) - self.from;
        // Mirrored, everything turns the other way.
        let is_mirrored = self.parts.len() == 1 && self.parts[0].outside.is_mirrored();
        let by = if is_mirrored { -by } else { by };
        let step = if hand.keys.shift { STEP } else { 1.0 };
        let now = upright(((self.start + by) / step).round() * step);
        let by = now - self.start;
        let _ = hand.attempt(&self.base, |draft, _| {
            turned(draft, &self.parts, self.middle, by)
        });
        hand.shows.says = Some(format!("{now}°"));
    }

    pub fn end(self, hand: &mut Hand) {
        let paths: Vec<_> = self.parts.into_iter().map(|part| part.path).collect();
        let what = format!("Turned {}", hand.called(&paths));
        hand.keep(what, None);
    }
}

/// Turns layers by so many degrees about a point of the page.
pub(crate) fn turned(
    draft: &mut Draft,
    parts: &[Part],
    middle: (f64, f64),
    by: f64,
) -> Result<(), EditError> {
    for part in parts {
        let node = part.node();
        let mut keys = JsonMap::new();
        let own = if part.outside.is_mirrored() && parts.len() > 1 {
            -by
        } else {
            by
        };
        keys.insert("rotate".into(), neat(upright(node.rotate + own)));
        draft.update(&part.path, &keys)?;
        if parts.len() == 1 {
            continue;
        }
        let (x, y) = node.rect.center();
        let (x, y) = part.outside.apply(x, y);
        let (sin, cos) = by.to_radians().sin_cos();
        let (x, y) = (x - middle.0, y - middle.1);
        let (x, y) = (middle.0 + x * cos - y * sin, middle.1 + x * sin + y * cos);
        let (x, y) = part.outside.back().unwrap_or_default().apply(x, y);
        let Rect { w, h, .. } = node.rect;
        let to = Rect::new(x - w / 2.0, y - h / 2.0, w, h);
        part.put(draft, &to, (false, false))?;
    }
    Ok(())
}

/// Which way one point is from another, in degrees clockwise from the right.
fn direction(from: (f64, f64), to: (f64, f64)) -> f64 {
    (to.1 - from.1).atan2(to.0 - from.0).to_degrees()
}

/// Corners that somebody makes rounder.
pub(crate) struct Rounding {
    base: Base,
    path: Path,
    frame: Frame,
    grip: Grip,
    /// How round they were, clockwise from the top left.
    start: [f64; 4],
    /// How far from the corner the handle was, across and down alike.
    inset: f64,
}

impl Rounding {
    pub fn new(hand: &Hand, frame: Frame, grip: Grip) -> Option<Self> {
        let [path] = &hand.picked[..] else {
            return None;
        };
        let start = hand.handles().round?;
        let corner = Grip::CORNERS.iter().position(|own| *own == grip)?;
        let handle = frame.round_handle(&hand.camera, grip, start[corner]);
        Some(Self {
            base: hand.base(),
            path: path.clone(),
            inset: inset(&frame, grip, handle),
            frame,
            grip,
            start,
        })
    }

    pub fn moved(&self, hand: &mut Hand, to: (f64, f64)) {
        let at = hand.camera.page(to);
        let back = self.frame.way.back().unwrap_or_default();
        let own = Grip::CORNERS.iter().position(|own| *own == self.grip);
        let own = own.unwrap_or_default();
        let by = inset(&self.frame, self.grip, back.apply(at.0, at.1)) - self.inset;
        let most = self.frame.w.min(self.frame.h) / 2.0;
        let radius = (self.start[own].min(most) + by).round().clamp(0.0, most);
        let radius = (radius * 1000.0).round() / 1000.0;
        let value = if hand.keys.alt {
            // Only the corner that is held.
            let mut all = self.start;
            all[own] = radius;
            json!(all)
        } else {
            json!(radius)
        };
        let mut keys = JsonMap::new();
        keys.insert("radius".into(), value);
        let _ = hand.attempt(&self.base, |draft, _| draft.update(&self.path, &keys));
        hand.shows.says = Some(format!("Radius {radius}"));
    }

    pub fn end(self, hand: &mut Hand) {
        let what = format!("Rounded {}", hand.called(&[self.path]));
        hand.keep(what, None);
    }
}

/// How far a point of a box is from one of its corners, across and down on
/// average.
fn inset(frame: &Frame, grip: Grip, (x, y): (f64, f64)) -> f64 {
    let (left, top) = grip.of(frame.w, frame.h);
    let across = (left - x) * f64::from(grip.across);
    let down = (top - y) * f64::from(grip.down);
    f64::midpoint(across, down)
}
