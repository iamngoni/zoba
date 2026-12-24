//
//  Zoba
//  guiding.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Guides: lines from one end of a page to the other that things line up with.
//!
//! One is pulled out of a ruler, dragged like anything else, and gone again
//! once it is dropped back on its ruler. It catches on the sides and the
//! middle of layers; ⌃ keeps it from doing that.

use zoba_doc::{Draft, EditError};
use zoba_draw::Place;
use zoba_file::{Guides, Id, Path, Real};

use crate::{
    drag::CATCH,
    easel::{Easel, Pen, number},
    hand::{Base, Hand, STILL},
    show::{Inks, RULER},
};

/// How close to a guide the pointer has to be, in points.
const REACH: f64 = 4.0;

/// One guide of the page that is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Guide {
    /// Whether it goes from top to bottom.
    pub is_upright: bool,
    /// How far right or down it is.
    pub at: Real,
}

impl Guide {
    /// Those of a page that go the same way.
    const fn among(is_upright: bool, guides: &Guides) -> &Vec<Real> {
        if is_upright { &guides.x } else { &guides.y }
    }
}

/// The part of a point that says where a guide is.
const fn along((x, y): Place, is_upright: bool) -> f64 {
    if is_upright { x } else { y }
}

impl Hand {
    /// All guides that can be seen.
    fn guides(&self) -> Vec<Guide> {
        let page = self.view().doc().page(self.page);
        let Some(page) = page.filter(|_| self.extras.guides) else {
            return Vec::new();
        };
        [true, false]
            .into_iter()
            .flat_map(|is_upright| {
                let all = Guide::among(is_upright, &page.guides).iter();
                all.map(move |at| Guide {
                    is_upright,
                    at: *at,
                })
            })
            .collect()
    }

    /// The guide at a point of the canvas.
    pub(crate) fn guide_at(&self, at: Place) -> Option<Guide> {
        let away = |guide: &Guide| {
            let place = self.camera.canvas((guide.at.get(), guide.at.get()));
            (along(place, guide.is_upright) - along(at, guide.is_upright)).abs()
        };
        let guides = self.guides().into_iter();
        let near = guides.filter(|guide| away(guide) <= REACH);
        near.min_by(|one, other| away(one).total_cmp(&away(other)))
    }

    /// Whether a point of the canvas is on a ruler. The one on the left has
    /// upright guides.
    pub(crate) fn ruler_at(&self, (x, y): Place) -> Option<bool> {
        let (is_left, is_top) = (x < RULER, y < RULER);
        (self.extras.rulers && is_left != is_top).then_some(is_left)
    }

    /// Whether a point is under the rulers, where nothing else can be.
    pub(crate) fn is_under_ruler(&self, (x, y): Place) -> bool {
        self.extras.rulers && (x < RULER || y < RULER)
    }

    /// Selects a guide, and no layers.
    pub(crate) fn pick_guide(&mut self, guide: Guide) {
        self.picked.clear();
        self.guide = Some(guide);
    }

    /// Lets go of a guide that isn't there any more.
    pub(crate) fn settle_guide(&mut self) {
        let guides = self.guides();
        self.guide = self.guide.filter(|own| guides.contains(own));
    }

    /// Takes the selected guide away. Says whether there is one.
    pub(crate) fn remove_guide(&mut self) -> bool {
        let Some(guide) = self.guide.take() else {
            return false;
        };
        let page = self.page;
        self.change("Removed a guide", |draft, _| {
            write(draft, page, guide.is_upright, Some(guide.at), None)
        })
    }

    /// Takes all guides of the page away.
    pub(crate) fn clear_guides(&mut self) {
        let page = self.page;
        self.change("Removed all guides", |draft, _| {
            put(draft, page, &Guides::default())
        });
    }

    /// Whether the page has guides.
    pub(crate) fn has_guides(&self) -> bool {
        let page = self.view().doc().page(self.page);
        page.is_some_and(|page| !page.guides.is_empty())
    }

    /// Moves the selected guide with the arrow keys. Says whether there is
    /// one.
    pub(crate) fn nudge_guide(&mut self, by: Place) -> bool {
        let Some(guide) = self.guide else {
            return false;
        };
        let to = guide.at.get() + along(by, guide.is_upright);
        let Some(to) = Real::new(to).filter(|to| *to != guide.at) else {
            return true;
        };
        let (page, is_upright) = (self.page, guide.is_upright);
        self.guide = Some(Guide { is_upright, at: to });
        let own = self.guide;
        self.change_again("nudge guide", "Moved a guide", |draft, _| {
            write(draft, page, is_upright, Some(guide.at), Some(to))
        });
        self.guide = own;
        true
    }

    pub(crate) fn draw_guides(&self, easel: &Easel<'_>, inks: &Inks) {
        let is_free = self.drag.is_none() && self.is_selecting();
        let over = self.pointer.filter(|at| is_free && !self.is_on_handle(*at));
        let over = over.and_then(|at| self.guide_at(at));
        for guide in self.guides() {
            let place = self.camera.canvas((guide.at.get(), guide.at.get()));
            let at = along(place, guide.is_upright);
            let pen = if self.guide == Some(guide) {
                Pen::new(inks.pick, 1.0)
            } else if over == Some(guide) {
                Pen::new(inks.near, 2.0)
            } else {
                Pen::new(inks.near.with_alpha(170), 1.0)
            };
            if guide.is_upright {
                easel.line((at, 0.0), (at, self.size.1), pen);
            } else {
                easel.line((0.0, at), (self.size.0, at), pen);
            }
        }
    }
}

/// Writes down the guides of a page.
fn put(draft: &mut Draft, page: Id, guides: &Guides) -> Result<(), EditError> {
    let list = |all: &[Real]| all.iter().copied().map(Real::to_json).collect();
    let mut own = zoba_file::JsonMap::new();
    own.insert("x".into(), list(&guides.x));
    own.insert("y".into(), list(&guides.y));
    let mut keys = zoba_file::JsonMap::new();
    keys.insert("guides".into(), own.into());
    draft.update_page(page, &keys)
}

/// Puts one guide in the place of another. Two at the same place are one.
fn write(
    draft: &mut Draft,
    page: Id,
    is_upright: bool,
    was: Option<Real>,
    now: Option<Real>,
) -> Result<(), EditError> {
    let own = draft.doc().page(page);
    let mut guides = own.map_or_default(|page| page.guides.clone());
    let list = if is_upright {
        &mut guides.x
    } else {
        &mut guides.y
    };
    list.retain(|at| Some(*at) != was && Some(*at) != now);
    list.extend(now);
    list.sort_by(|one, other| one.get().total_cmp(&other.get()));
    put(draft, page, &guides)
}

/// A guide that somebody drags.
pub(crate) struct Guiding {
    base: Base,
    page: Id,
    pub is_upright: bool,
    /// Where it was. A new one was nowhere.
    was: Option<Real>,
    /// Where it is now. On a ruler it is gone.
    now: Option<Real>,
    /// Where the pointer went down on the canvas.
    start: Place,
    is_moved: bool,
    /// Where the sides and the middles of layers are, in order.
    sides: Vec<f64>,
    /// The layers that were selected.
    picked: Vec<Path>,
}

impl Guiding {
    pub fn new(hand: &Hand, is_upright: bool, was: Option<Real>, at: Place) -> Self {
        Self {
            base: hand.base(),
            page: hand.page,
            is_upright,
            was,
            now: was,
            start: at,
            is_moved: false,
            sides: sides(hand, is_upright),
            picked: hand.picked.clone(),
        }
    }

    pub fn moved(&mut self, hand: &mut Hand, to: Place) {
        let far = (to.0 - self.start.0).hypot(to.1 - self.start.1);
        if !self.is_moved && far < STILL {
            return;
        }
        self.is_moved = true;
        hand.picked.clear();
        let limit = if hand.extras.rulers { RULER } else { 0.0 };
        let is_gone = along(to, self.is_upright) < limit;
        self.now = (!is_gone).then(|| {
            let at = along(hand.camera.page(to), self.is_upright);
            let near = CATCH / hand.camera.zoom;
            let caught = self.nearest(at).filter(|_| !hand.keys.control);
            let caught = caught.filter(|side| (side - at).abs() <= near);
            Real::new(caught.unwrap_or_else(|| at.round())).unwrap_or(Real::ZERO)
        });
        let (page, is_upright) = (self.page, self.is_upright);
        let (was, now) = (self.was, self.now);
        // What doesn't fit is told by the guide staying where it is.
        let _ = hand.attempt(&self.base, |draft, _| {
            write(draft, page, is_upright, was, now)
        });
        hand.guide = now.map(|at| Guide { is_upright, at });
        hand.shows.says = now.map(|at| number(at.get()));
    }

    /// The side or middle of a layer that is closest.
    fn nearest(&self, at: f64) -> Option<f64> {
        let next = self.sides.partition_point(|side| *side < at);
        let around = [next.checked_sub(1), Some(next)];
        let sides = around.into_iter().flatten();
        let sides = sides.filter_map(|own| self.sides.get(own).copied());
        sides.min_by(|one, other| (one - at).abs().total_cmp(&(other - at).abs()))
    }

    pub fn end(self, hand: &mut Hand) {
        if self.now == self.was {
            // A new one that never left its ruler, or one that came back.
            self.undone(hand);
            hand.trial = None;
            return;
        }
        let what = match (self.was, self.now) {
            (None, _) => "Added a guide",
            (_, None) => "Removed a guide",
            _ => "Moved a guide",
        };
        hand.keep(what, None);
    }

    pub fn undone(self, hand: &mut Hand) {
        let is_upright = self.is_upright;
        hand.guide = self.was.map(|at| Guide { is_upright, at });
        hand.picked = self.picked;
    }
}

/// Where the sides and the middles of the layers are that can be seen.
fn sides(hand: &Hand, is_upright: bool) -> Vec<f64> {
    let seen = hand.camera.seen(hand.size);
    let mut sides = Vec::new();
    for laid in hand.view().page(hand.page) {
        let mut waiting = vec![laid.placed()];
        while let Some(placed) = waiting.pop() {
            let bounds = placed.bounds();
            if !bounds.overlaps(&seen) {
                continue;
            }
            let (start, end) = (
                along((bounds.x, bounds.y), is_upright),
                along((bounds.right(), bounds.bottom()), is_upright),
            );
            sides.extend([start, f64::midpoint(start, end), end]);
            waiting.extend(placed.children());
        }
    }
    sides.sort_by(f64::total_cmp);
    sides.dedup();
    sides
}

#[cfg(test)]
#[path = "guiding_tests.rs"]
mod tests;
