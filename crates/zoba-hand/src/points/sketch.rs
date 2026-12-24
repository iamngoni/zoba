//
//  Zoba
//  sketch.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The pencil: a line the way a hand draws it.
//!
//! While the button is down it is only a trace. Once the pencil is lifted it
//! becomes a smooth line with a few points, which can be changed like those of
//! any other path.

use serde_json::json;
use zoba_draw::{Curve, Knot, Place, Strand};

use super::pulling::insert;
use crate::{
    hand::{Base, Hand},
    landing::{Cargo, Landing},
    tool::Shape,
};

/// How far the smooth line may be from the trace, in points.
const LOOSE: f64 = 1.6;
/// How close the ends have to be to each other to be the same, in points.
const CLOSED: f64 = 9.0;
/// How long two steps in nearly the same direction are together. This is for
/// 45 degrees between them.
const NEARLY: f64 = 1.848;
/// How far the pencil has to move before the trace goes on, in points.
const STEP: f64 = 1.0;

pub(crate) struct Sketch {
    base: Base,
    landing: Landing,
    /// Where it has been, on the page.
    trace: Vec<Place>,
}

impl Sketch {
    pub fn new(hand: &Hand, at: Place) -> Self {
        let base = hand.base();
        let at = hand.camera.page(at);
        Self {
            landing: Landing::at(&base.view, hand.page, at, &Cargo::default()),
            base,
            trace: vec![at],
        }
    }

    pub fn moved(&mut self, hand: &mut Hand, to: Place) {
        let at = hand.camera.page(to);
        let last = self.trace.last().copied().unwrap_or(at);
        if (at.0 - last.0).hypot(at.1 - last.1) * hand.camera.zoom >= STEP {
            self.trace.push(at);
        }
        hand.shows.trace.clone_from(&self.trace);
        if self.landing.into.as_id() != Some(hand.page) {
            hand.shows.into = Some(self.landing.into.clone());
        }
    }

    pub fn end(self, hand: &mut Hand) {
        let point = 1.0 / hand.camera.zoom;
        if self.trace.len() < 2 {
            return;
        }
        let strand = smooth(self.trace, point);
        let back = self.landing.way.back().unwrap_or_default();
        let curve = Curve {
            strands: vec![strand],
        };
        let curve = curve.map(|(x, y)| back.apply(x, y));
        let mut look = Shape::Line.layer();
        look.insert(
            "stroke".into(),
            json!({"paint": "#000000", "width": 2, "align": "center", "cap": "round", "join": "round"}),
        );
        let made = hand.attempt(&self.base, |draft, _| {
            insert(draft, &self.landing, &curve, &look)
        });
        if let Ok(path) = made {
            hand.picked = vec![path];
            hand.keep("Drew a line", None);
        }
    }
}

fn apart(a: Place, b: Place) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// The line somebody meant. When it ends where it started it goes round.
/// `point` is how large a point of the canvas is on the page.
fn smooth(mut trace: Vec<Place>, point: f64) -> Strand {
    let (first, last) = (trace[0], trace[trace.len() - 1]);
    let near = CLOSED * point;
    let far = trace.iter().map(|place| apart(*place, first));
    let is_round = far.fold(0.0, f64::max) > near * 2.0 && apart(first, last) <= near;
    if is_round {
        trace.push(first);
    }
    let mut strand = Strand::past(&trace, LOOSE * point);
    if !is_round || strand.knots.len() < 3 {
        return strand;
    }
    let before = strand.knots.pop().and_then(|last| last.before);
    strand.is_closed = true;
    strand.knots[0].before = before;
    even(&mut strand.knots[0]);
    strand
}

/// Makes a point smooth when it nearly is.
fn even(knot: &mut Knot) {
    let (Some(before), Some(after)) = (knot.before, knot.after) else {
        return;
    };
    let (came, goes) = (apart(before, knot.at), apart(after, knot.at));
    if came < 1e-6 || goes < 1e-6 {
        return;
    }
    let came_by = ((knot.at.0 - before.0) / came, (knot.at.1 - before.1) / came);
    let goes_by = ((after.0 - knot.at.0) / goes, (after.1 - knot.at.1) / goes);
    let way = (came_by.0 + goes_by.0, came_by.1 + goes_by.1);
    let long = way.0.hypot(way.1);
    // Two steps that go the same way are twice as long together as one.
    if long < NEARLY {
        return;
    }
    let way = (way.0 / long, way.1 / long);
    knot.before = Some((knot.at.0 - way.0 * came, knot.at.1 - way.1 * came));
    knot.after = Some((knot.at.0 + way.0 * goes, knot.at.1 + way.1 * goes));
}

#[cfg(test)]
#[path = "sketch_tests.rs"]
mod tests;
