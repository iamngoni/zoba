//
//  Zoba
//  steady.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Keeps things that are turned where they are.
//!
//! A layer turns about the middle of its box, and the box of a group is as
//! big as what is in it. When one thing in a turned group changes, the middle
//! of the group is somewhere else, and everything in it would move along.

use std::{cmp::Reverse, collections::BTreeSet, iter};

use zoba_doc::{Delta, Document, Draft, EditError, Node, Shape};
use zoba_file::{Flip, Id, Key, Kind, Layer, LayoutMode, Path, Pin, PinX, PinY};

use crate::{Affine, View, Views, arrange::shifted};

/// What says where a layer is, and how big.
const PLACE: [Key; 8] = [
    Key::X,
    Key::Y,
    Key::W,
    Key::H,
    Key::Pin,
    Key::Place,
    Key::Rotate,
    Key::Flip,
];

/// Whether a layer may move when its box changes. It is only a guess, for
/// leaving out most of those that don't.
fn may_drift(layer: &Layer) -> bool {
    let says = |key| layer.get(key).is_some();
    // A use is turned the way its component is.
    says(Key::Rotate) || says(Key::Flip) || says(Key::Pin) || layer.kind == Kind::Use
}

/// Whether it does.
fn drifts(node: &Node) -> bool {
    let is_turned = node.rotate != 0.0 || !matches!(node.flip, None | Some(Flip::None));
    let is_group = matches!(node.shape, Shape::Group { .. });
    is_turned || is_group && node.pin != Pin::TOP_LEFT
}

/// The point of a layer that stays where it is, in the space of what it is
/// in. For a group that is where its layers are measured from.
fn anchor(node: &Node) -> (f64, f64) {
    let (x, y) = if matches!(node.shape, Shape::Group { .. }) {
        node.origin
    } else {
        let x = match node.pin.x {
            PinX::Left => 0.0,
            PinX::Center => 0.5,
            PinX::Right => 1.0,
        };
        let y = match node.pin.y {
            PinY::Top => 0.0,
            PinY::Middle => 0.5,
            PinY::Bottom => 1.0,
        };
        (node.rect.w * x, node.rect.h * y)
    };
    Affine::of(node).apply(x, y)
}

/// The layers that changed or hold something that did, and that may drift.
/// Those that are deepest inside others come first, because they are what
/// makes the others bigger.
fn suspects(before: &Document, now: &Document) -> Vec<Id> {
    let delta = Delta::between(before, now);
    let changed = delta.layers().map(|(id, _)| id);
    let holders = delta.children().map(|(path, _)| path.first());
    let mut seen = BTreeSet::new();
    for id in changed.chain(holders) {
        for doc in [before, now] {
            let own = doc.layer(id).into_iter();
            let all = own.chain(doc.above(id)).filter(|layer| may_drift(layer));
            seen.extend(all.map(|layer| layer.id));
        }
    }
    let mut found: Vec<Id> = seen.into_iter().collect();
    found.sort_by_cached_key(|id| Reverse(now.above(*id).count()));
    found
}

impl Views {
    /// Keeps turned and mirrored layers in place when a change made their
    /// boxes bigger or smaller. Those that the change itself moves or resizes
    /// are left alone, and so are those in `placed`.
    ///
    /// # Errors
    ///
    /// Never, as long as the draft started from the version of `before`.
    pub fn steady(
        &self,
        draft: &mut Draft,
        before: &View,
        placed: &[Path],
    ) -> Result<(), EditError> {
        for id in suspects(before.doc(), draft.doc()) {
            let path = Path::from(id);
            let own = iter::zip(before.doc().layer(id), draft.doc().layer(id)).next();
            let is_as_before = own.is_some_and(|(was, is)| {
                was.parent == is.parent && PLACE.iter().all(|key| was.get(*key) == is.get(*key))
            });
            if !is_as_before || placed.contains(&path) {
                continue;
            }
            let now = self.of(draft.doc());
            let (Some(was), Some(is)) = (before.holder(&path), now.holder(&path)) else {
                continue;
            };
            let (Some(was), Some(is)) = (was.find(&path), is.find(&path)) else {
                continue;
            };
            let flows = is
                .parent
                .is_some_and(|parent| parent.layout.mode != LayoutMode::Free && !is.node.free);
            if flows || !drifts(is.node) {
                continue;
            }
            let (was, now) = (anchor(was.node), anchor(is.node));
            let by = (was.0 - now.0, was.1 - now.1);
            if by.0.hypot(by.1) > 1e-4 {
                draft.update(&path, &shifted(is.node, by))?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "steady_tests.rs"]
mod tests;
