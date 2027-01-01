//
//  Zoba
//  moving.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Layers that move with the pointer.
//!
//! They line up with what is around them, and go into the frame the pointer
//! is over. In a layout they take their place between the others while they
//! are still being held. ⌥ leaves them where they are and moves copies, ⇧
//! keeps them on one line, ⌃ keeps them from catching on anything, and the
//! space bar keeps them in what they are in.

use std::sync::Arc;

use serde_json::Value as Json;
use zoba_doc::{At, Draft, EditError, Node, Rect, Shape, Sizing};
use zoba_file::{Flip, JsonMap, Path, Real};
use zoba_view::{Affine, View, shifted};

use super::{Ghost, neat, part::Part};
use crate::{
    event::Keys,
    hand::{Base, Hand},
    landing::{Cargo, Landing, cargo},
    pick,
    snap::{Around, Snapped, Spots, snap},
};

/// How close things have to be to catch on each other, in points.
pub(crate) const CATCH: f64 = 6.0;

pub(crate) struct Moving {
    base: Base,
    /// Where it started on the page.
    from: (f64, f64),
    parts: Vec<Part>,
    paths: Vec<Path>,
    /// What was selected at the start.
    picked: Vec<Path>,
    /// The box around all of them on the page.
    bounds: Rect,
    /// What they are in, when all are in the same thing.
    home: Option<Landing>,
    /// Whether what is shown now are copies.
    copies: bool,
}

impl Moving {
    pub fn new(hand: &Hand, at: (f64, f64)) -> Option<Self> {
        let base = hand.base();
        let view = &base.view;
        let picked = pick::outermost(view, &hand.picked);
        let parts = Part::all(view, hand.page, &picked);
        let bounds = parts.iter().map(|part| part.placed().bounds());
        let bounds = bounds.reduce(|all, one| all.union(&one))?;
        let first = parts.first()?;
        let is_together = parts.iter().all(|part| part.parent == first.parent);
        let home = is_together
            .then(|| Landing::of(view, hand.page, &first.path))
            .flatten();
        Some(Self {
            from: hand.camera.page(at),
            paths: parts.iter().map(|part| part.path.clone()).collect(),
            parts,
            picked: hand.picked.clone(),
            bounds,
            home,
            copies: false,
            base,
        })
    }

    pub fn moved(&mut self, hand: &mut Hand, to: (f64, f64)) {
        let keys = hand.keys;
        let at = hand.camera.page(to);
        let mut by = (at.0 - self.from.0, at.1 - self.from.1);
        if keys.shift {
            if by.0.abs() < by.1.abs() {
                by.0 = 0.0;
            } else {
                by.1 = 0.0;
            }
        }
        let landing = self.landing(hand, at, keys);
        let landing = landing.as_ref();
        let is_free = self.parts.iter().all(|part| is_free(part, landing));
        if is_free && !keys.control {
            let snapped = self.snap(hand, landing, by, keys);
            by = (by.0 + snapped.by.0, by.1 + snapped.by.1);
            hand.shows.caught = snapped.marks;
        }
        let made = hand.attempt(&self.base, |draft, _| {
            self.change(draft, landing, by, keys.alt)
        });
        self.copies = keys.alt && made.is_ok();
        hand.picked = match made {
            Ok(copies) if keys.alt => copies,
            _ => self.picked.clone(),
        };
        let Some(landing) = landing else { return };
        let is_new = self
            .home
            .as_ref()
            .is_none_or(|home| home.into != landing.into);
        if is_new && landing.into.as_id() != Some(hand.page) {
            hand.shows.into = Some(landing.into.clone());
        }
        if is_free {
            return;
        }
        hand.shows.line = landing.line;
        let flowing = self
            .parts
            .iter()
            .filter(|part| !self::is_free(part, Some(landing)));
        hand.shows.ghosts = flowing
            .map(|part| Ghost {
                laid: Arc::clone(&part.laid),
                path: part.path.clone(),
                by,
            })
            .collect();
    }

    /// Where they go. `None` when each stays in what it is in.
    fn landing(&self, hand: &Hand, at: (f64, f64), keys: Keys) -> Option<Landing> {
        let home = self.home.as_ref()?;
        // Parts of a use can't leave it, but copies of them can.
        if !keys.alt && self.paths.iter().any(|path| path.as_id().is_none()) {
            return None;
        }
        let view = &self.base.view;
        let cargo = Cargo {
            copies: keys.alt,
            ..cargo(view, &self.paths, Some(&home.into))
        };
        let there = Landing::at(view, hand.page, at, &cargo);
        if keys.space && there.into != home.into {
            return Landing::into(view, &home.into, at, &cargo).or_else(|| Some(home.clone()));
        }
        Some(there)
    }

    fn snap(&self, hand: &Hand, landing: Option<&Landing>, by: (f64, f64), keys: Keys) -> Snapped {
        let now = self.bounds.moved(by.0, by.1);
        // The originals of copies are something to line up with too.
        let is_own = |path: &Path| !keys.alt && self.paths.contains(path);
        let into = landing.map(|landing| &landing.into);
        let around = around(hand, &self.base.view, into, is_own);
        let mut snapped = snap(&now, &Spots::ALL, &around, CATCH / hand.camera.zoom);
        // What ⇧ holds stays on its line.
        let (is_x_held, is_y_held) = (keys.shift && by.0 == 0.0, keys.shift && by.1 == 0.0);
        if is_x_held {
            snapped.by.0 = 0.0;
        }
        if is_y_held {
            snapped.by.1 = 0.0;
        }
        // Whole numbers read better, and sides stay sharp.
        let inside = landing.map_or(Affine::HERE, |landing| landing.way);
        let back = inside.back().unwrap_or_default();
        let (x, y) = back.apply(now.x + snapped.by.0, now.y + snapped.by.1);
        let (x, y) = inside.apply(x.round(), y.round());
        if !is_x_held && !snapped.is_caught.0 {
            snapped.by.0 = x - now.x;
        }
        if !is_y_held && !snapped.is_caught.1 {
            snapped.by.1 = y - now.y;
        }
        snapped
    }

    /// Makes the change, and says which layers have moved.
    fn change(
        &self,
        draft: &mut Draft,
        landing: Option<&Landing>,
        by: (f64, f64),
        copies: bool,
    ) -> Result<Vec<Path>, EditError> {
        let mut now = Vec::new();
        let mut made = Vec::new();
        for part in &self.parts {
            let node = part.node();
            let into = landing.map_or(&part.parent, |landing| &landing.into);
            let mut own = part.path.clone();
            let is_home = *into == part.parent;
            let shifts = is_home && is_free(part, landing);
            if copies {
                let at = match landing {
                    Some(landing) if !shifts => landing.at,
                    _ if part.path.as_id().is_some() => At::After(part.path.last()),
                    _ => At::End,
                };
                let copy = draft.copy(&part.path, into, at, &JsonMap::new())?;
                made.extend(part.path.as_id().map(|from| (from, copy)));
                own = copy.into();
            }
            let keys = match landing {
                _ if shifts => {
                    let mut keys = shifted(node, part.step(by));
                    if copies {
                        // A use of a component starts at its corner.
                        keys.entry("x").or_insert_with(|| neat(node.x));
                        keys.entry("y").or_insert_with(|| neat(node.y));
                    }
                    keys
                }
                Some(landing) => {
                    if !copies {
                        draft.move_to(&own, into, landing.at)?;
                    }
                    settled(part, landing, by)
                }
                // Its layout says where it is, and it has nowhere to go.
                None => JsonMap::new(),
            };
            if !keys.is_empty() {
                draft.update(&own, &keys)?;
            }
            now.push(own);
        }
        draft.link_copies(&made);
        Ok(now)
    }

    pub fn end(self, hand: &mut Hand) {
        let called = hand.called(&self.paths);
        let what = if self.copies {
            hand.copied = Some((self.paths, hand.picked.clone()));
            format!("Copied {called}")
        } else {
            format!("Moved {called}")
        };
        hand.keep(what, None);
    }

    pub fn undone(self, hand: &mut Hand) {
        hand.picked = self.picked;
    }
}

/// Whether a layer is where it was put, rather than where a layout puts it.
fn is_free(part: &Part, landing: Option<&Landing>) -> bool {
    landing.map_or(!part.flows, |landing| {
        !landing.flows || (part.node().free && part.parent == landing.into)
    })
}

/// The keys of a layer that is somewhere else now. `by` is how far it has
/// moved on the page.
pub(crate) fn settled(part: &Part, landing: &Landing, by: (f64, f64)) -> JsonMap {
    let node = part.node();
    let mut keys = JsonMap::new();
    for name in ["pin", "place", "x", "y"] {
        keys.insert(name.into(), Json::Null);
    }
    // It looks the same way as before, however what it is in is turned.
    let back = landing.way.back().unwrap_or_default();
    let (rotate, flip) = back.after(&part.placed().way).turned(node.flip);
    if upright(rotate - node.rotate).abs() > 1e-6 {
        keys.insert("rotate".into(), neat(upright(rotate)));
    }
    if flip != node.flip.filter(|flip| *flip != Flip::None) {
        let flip = flip.map_or(Json::Null, |flip| flip.word().into());
        keys.insert("flip".into(), flip);
    }
    if landing.flows {
        return keys;
    }
    // Its middle stays where it is on the page.
    let (x, y) = node.rect.center();
    let (x, y) = part.outside.apply(x, y);
    let (x, y) = back.apply(x + by.0, y + by.1);
    let x = x - node.rect.w / 2.0 + node.origin.0;
    let y = y - node.rect.h / 2.0 + node.origin.1;
    keys.insert("x".into(), neat(x));
    keys.insert("y".into(), neat(y));
    if !matches!(node.shape, Shape::Group { .. }) {
        if node.w == Sizing::Fill {
            keys.insert("w".into(), neat(node.rect.w));
        }
        if node.h == Sizing::Fill {
            keys.insert("h".into(), neat(node.rect.h));
        }
    }
    keys
}

/// The same angle, as close to 0 as it can be.
pub(crate) fn upright(angle: f64) -> f64 {
    let angle = angle.rem_euclid(360.0);
    if angle > 180.0 { angle - 360.0 } else { angle }
}

/// What there is to line up with in what something is in. `None` stands for
/// the page.
pub(crate) fn around(
    hand: &Hand,
    view: &View,
    into: Option<&Path>,
    is_own: impl Fn(&Path) -> bool,
) -> Around {
    let seen = hand.camera.seen(hand.size);
    let is_seen = |bounds: &Rect| hand.size == (0.0, 0.0) || bounds.overlaps(&seen);
    let is_beside = |node: &Node, bounds: &Rect| {
        !is_own(&node.path) && node.opacity > 0.0 && bounds.w + bounds.h > 0.0 && is_seen(bounds)
    };
    let mut around = Around::default();
    let laid = into.and_then(|into| view.holder(into));
    let placed = laid
        .as_ref()
        .zip(into)
        .and_then(|(laid, into)| laid.find(into));
    if let Some(placed) = placed {
        if !matches!(placed.node.shape, Shape::Group { .. }) {
            around.holder = Some(placed.bounds());
        }
        let children = placed.children().map(|child| (child.node, child.bounds()));
        let beside = children.filter(|(node, bounds)| is_beside(node, bounds));
        around.boxes = beside.map(|(_, bounds)| bounds).collect();
    } else {
        let tops = view.page(hand.page);
        let bounds = tops.iter().map(|laid| (&laid.node, laid.node.bounds()));
        let beside = bounds.filter(|(node, bounds)| is_beside(node, bounds));
        around.boxes = beside.map(|(_, bounds)| bounds).collect();
    }
    let page = view.doc().page(hand.page);
    if let Some(page) = page.filter(|_| hand.extras.guides) {
        around.upright = page.guides.x.iter().copied().map(Real::get).collect();
        around.level = page.guides.y.iter().copied().map(Real::get).collect();
    }
    around
}
