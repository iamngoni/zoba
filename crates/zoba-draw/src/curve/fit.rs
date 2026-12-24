//
//  Zoba
//  fit.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Finds the smooth line that a hand meant to draw.
//!
//! A pencil leaves hundreds of places. This finds a few points and handles
//! whose line goes past all of them, the way Philip J. Schneider described in
//! "An Algorithm for Automatically Fitting Digitized Curves" (1990).

use super::{Knot, Piece, Place, Strand, apart};

/// How sharp a turn has to be to be meant as a corner, in degrees.
const CORNER: f64 = 65.0;

/// How often the places are moved along a curve to fit it better.
const TRIES: usize = 12;

fn minus(a: Place, b: Place) -> Place {
    (a.0 - b.0, a.1 - b.1)
}

fn times(a: Place, b: Place) -> f64 {
    a.0 * b.0 + a.1 * b.1
}

/// The same direction with a length of one.
fn unit(way: Place) -> Place {
    let long = way.0.hypot(way.1);
    if long > 1e-12 {
        (way.0 / long, way.1 / long)
    } else {
        (0.0, 0.0)
    }
}

fn moved(at: Place, way: Place, far: f64) -> Place {
    (at.0 + way.0 * far, at.1 + way.1 * far)
}

impl Strand {
    /// A smooth line past some places. None of them is farther from it than
    /// `most`.
    #[must_use]
    pub fn past(places: &[Place], most: f64) -> Self {
        // Places on top of each other have no direction.
        let mut all: Vec<Place> = Vec::with_capacity(places.len());
        for place in places {
            if all
                .last()
                .is_none_or(|last| apart(*last, *place) > most / 4.0)
            {
                all.push(*place);
            }
        }
        if let (Some(last), Some(end)) = (all.last().copied(), places.last())
            && last != *end
        {
            // It ends where the pencil was lifted.
            if all.len() > 1 {
                all.pop();
            }
            all.push(*end);
        }
        let mut pieces = Vec::new();
        let mut start = 0;
        let end = all.len().saturating_sub(1);
        for end in corners(&all, most).into_iter().chain([end]) {
            if end > start {
                let run = &all[start..=end];
                let (first, last) = (heading(run, most), heading_back(run, most));
                fit(run, first, last, most, &mut pieces);
                start = end;
            }
        }
        let mut own = Self::default();
        own.knots.extend(all.first().map(|first| Knot::new(*first)));
        for piece in pieces {
            if let (Some(last), Some([b, _])) = (own.knots.last_mut(), piece.handles) {
                last.after = Some(b);
            }
            own.knots.push(Knot {
                at: piece.to,
                before: piece.handles.map(|own| own[1]),
                after: None,
            });
        }
        own
    }
}

/// Which way a line sets off. A few places together say more than two that are
/// next to each other.
fn heading(run: &[Place], most: f64) -> Place {
    let start = run[0];
    let far = run
        .iter()
        .find(|place| apart(start, **place) > most * 3.0)
        .or(run.last());
    far.map_or((0.0, 0.0), |far| unit(minus(*far, start)))
}

/// The same from its end.
fn heading_back(run: &[Place], most: f64) -> Place {
    let back: Vec<Place> = run.iter().rev().copied().collect();
    heading(&back, most)
}

/// The places where the pencil turned sharply.
fn corners(places: &[Place], most: f64) -> Vec<usize> {
    let reach = most * 4.0;
    let turn = |at: usize| {
        let here = places[at];
        let before = places[..at].iter().rev();
        let mut before = before.skip_while(|own| apart(**own, here) < reach);
        let mut after = places[at + 1..]
            .iter()
            .skip_while(|own| apart(**own, here) < reach);
        let (before, after) = (before.next()?, after.next()?);
        let (came, goes) = (unit(minus(here, *before)), unit(minus(*after, here)));
        Some(times(came, goes).clamp(-1.0, 1.0).acos().to_degrees())
    };
    let turns: Vec<f64> = (0..places.len())
        .map(|at| turn(at).unwrap_or_default())
        .collect();
    let mut corners: Vec<usize> = Vec::new();
    for (at, own) in turns.iter().enumerate() {
        if *own < CORNER {
            continue;
        }
        // Around a corner every place turns. The sharpest one is it.
        match corners.last_mut() {
            Some(last) if apart(places[*last], places[at]) < reach => {
                if *own > turns[*last] {
                    *last = at;
                }
            }
            _ => corners.push(at),
        }
    }
    corners
}

/// Finds pieces past some places that set off and arrive in given directions.
fn fit(run: &[Place], first: Place, last: Place, most: f64, pieces: &mut Vec<Piece>) {
    let (from, to) = (run[0], run[run.len() - 1]);
    if run.len() == 2 {
        let third = apart(from, to) / 3.0;
        pieces.push(Piece {
            from,
            handles: Some([moved(from, first, third), moved(to, last, third)]),
            to,
        });
        return;
    }
    let mut along = lengths(run);
    let mut piece = best(run, &along, first, last);
    let mut worst = farthest(run, &along, &piece);
    for _ in 0..TRIES {
        if worst.1 <= most {
            break;
        }
        for (own, place) in along.iter_mut().zip(run) {
            *own = closer(&piece, *own, *place);
        }
        let next = best(run, &along, first, last);
        let next_worst = farthest(run, &along, &next);
        if next_worst.1 >= worst.1 {
            break;
        }
        (piece, worst) = (next, next_worst);
    }
    if worst.1 <= most {
        pieces.push(piece);
        return;
    }
    // One piece isn't enough, so there are two that meet where it was worst.
    let at = worst.0.clamp(1, run.len() - 2);
    let before = heading_back(&run[..=at], most);
    let after = heading(&run[at..], most);
    let way = unit(minus(before, after));
    let way = if way == (0.0, 0.0) { before } else { way };
    fit(&run[..=at], first, way, most, pieces);
    fit(&run[at..], (-way.0, -way.1), last, most, pieces);
}

/// How far along the way each place is, from 0 to 1.
fn lengths(run: &[Place]) -> Vec<f64> {
    let mut sum = 0.0;
    let mut along = vec![0.0];
    for pair in run.windows(2) {
        sum += apart(pair[0], pair[1]);
        along.push(sum);
    }
    let whole = if sum > 0.0 { sum } else { 1.0 };
    along.iter().map(|own| own / whole).collect()
}

/// The piece whose handles are as long as fits the places best.
fn best(run: &[Place], along: &[f64], first: Place, last: Place) -> Piece {
    let (from, to) = (run[0], run[run.len() - 1]);
    // The least squares of how far the places are away.
    let (mut aa, mut ab, mut bb, mut ax, mut bx) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (place, t) in run.iter().zip(along) {
        let s = 1.0 - t;
        let (b1, b2) = (3.0 * s * s * t, 3.0 * s * t * t);
        let (near, far) = (s * s * s + b1, t * t * t + b2);
        let (a, b) = (moved((0.0, 0.0), first, b1), moved((0.0, 0.0), last, b2));
        let rest = (
            place.0 - from.0 * near - to.0 * far,
            place.1 - from.1 * near - to.1 * far,
        );
        aa += times(a, a);
        ab += times(a, b);
        bb += times(b, b);
        ax += times(a, rest);
        bx += times(b, rest);
    }
    let under = aa * bb - ab * ab;
    let whole = apart(from, to);
    let (one, other) = if under.abs() > 1e-12 {
        ((ax * bb - bx * ab) / under, (aa * bx - ab * ax) / under)
    } else {
        (0.0, 0.0)
    };
    // Handles that point backwards, or have no length, make loops.
    let least = whole * 1e-3;
    let (one, other) = if one > least && other > least {
        (one, other)
    } else {
        (whole / 3.0, whole / 3.0)
    };
    Piece {
        from,
        handles: Some([moved(from, first, one), moved(to, last, other)]),
        to,
    }
}

/// The place that is farthest from a piece, and how far that is.
fn farthest(run: &[Place], along: &[f64], piece: &Piece) -> (usize, f64) {
    let far = run.iter().zip(along);
    let far = far.map(|(place, along)| apart(piece.at(*along), *place));
    let worst = far.enumerate().max_by(|a, b| a.1.total_cmp(&b.1));
    worst.unwrap_or_default()
}

/// A step towards where on a piece a place is closest to it.
fn closer(piece: &Piece, along: f64, place: Place) -> f64 {
    let step = 1e-4;
    let (low, high) = ((along - step).max(0.0), (along + step).min(1.0));
    let far = |at: f64| {
        let away = minus(piece.at(at), place);
        times(away, away)
    };
    let (a, b, c) = (far(low), far(along), far(high));
    let half = (high - low) / 2.0;
    let slope = (c - a) / (2.0 * half);
    let turn = (a - 2.0 * b + c) / (half * half);
    if turn <= 1e-9 {
        return along;
    }
    (along - slope / turn).clamp(0.0, 1.0)
}

#[cfg(test)]
#[path = "fit_tests.rs"]
mod tests;
