//
//  Zoba
//  curve.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Lines as the points they go through.
//!
//! Skia knows how to draw a path, but not how somebody changes one. Here a
//! line is a row of points, and each has handles that bend the line on both
//! sides of it.

mod fit;

use std::fmt::Write as _;

use skia_safe::{Path, PathBuilder, PathVerb, Point};
use zoba_doc::Rect;

use crate::num::{px, read_path};

/// Where something is, across and down.
pub type Place = (f64, f64);

/// Two places closer than this are the same.
const SAME: f64 = 1e-3;

/// At how many places a piece is looked at to find where it comes closest.
const STEPS: u32 = 48;

/// A point a line goes through.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Knot {
    /// Where it is.
    pub at: Place,
    /// The handle that bends the line before it. Without one it comes
    /// straight.
    pub before: Option<Place>,
    /// The handle that bends the line after it.
    pub after: Option<Place>,
}

/// How the two handles of a point go together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bond {
    /// They have nothing to do with each other, so there is a corner.
    Loose,
    /// They point away from each other, so the line is smooth.
    Smooth,
    /// They are as long as each other as well.
    Even,
}

/// A line through some points.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Strand {
    /// The points, in order.
    pub knots: Vec<Knot>,
    /// Whether it goes on from the last one to the first.
    pub is_closed: bool,
}

/// Lines that are one shape together.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Curve {
    /// The lines.
    pub strands: Vec<Strand>,
}

/// One point of a curve: which line it is on, and which of its points it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Spot {
    /// The line.
    pub strand: usize,
    /// The point.
    pub knot: usize,
}

/// The line between two points that follow each other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    /// Where it starts.
    pub from: Place,
    /// What bends it at both ends, unless it is straight.
    pub handles: Option<[Place; 2]>,
    /// Where it ends.
    pub to: Place,
}

/// The closest place on a curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Near {
    /// The point the piece starts at.
    pub spot: Spot,
    /// How far along that piece it is, from 0 to 1.
    pub along: f64,
    /// Where it is.
    pub at: Place,
    /// How far away it is.
    pub away: f64,
}

/// A place so far of the way from one to another.
fn between(a: Place, b: Place, share: f64) -> Place {
    (a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share)
}

fn apart(a: Place, b: Place) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

fn is_same(a: Place, b: Place) -> bool {
    apart(a, b) < SAME
}

impl Spot {
    /// A point of a line.
    #[must_use]
    pub const fn new(strand: usize, knot: usize) -> Self {
        Self { strand, knot }
    }
}

impl Knot {
    /// A corner.
    #[must_use]
    pub const fn new(at: Place) -> Self {
        Self {
            at,
            before: None,
            after: None,
        }
    }

    /// A smooth point, with one of its handles here and the other across from
    /// it.
    #[must_use]
    pub fn pulled(at: Place, after: Place) -> Self {
        Self {
            at,
            before: Some(across(at, after, None)),
            after: Some(after),
        }
    }

    /// How its handles go together.
    #[must_use]
    pub fn bond(&self) -> Bond {
        let (Some(before), Some(after)) = (self.before, self.after) else {
            return Bond::Loose;
        };
        let (one, other) = (apart(self.at, before), apart(self.at, after));
        if one < SAME || other < SAME {
            return Bond::Loose;
        }
        let straight = between(before, after, one / (one + other));
        if apart(straight, self.at) > (one.min(other) * 0.02).max(SAME * 2.0) {
            Bond::Loose
        } else if (one - other).abs() > (one.max(other) * 0.02).max(SAME * 2.0) {
            Bond::Smooth
        } else {
            Bond::Even
        }
    }

    /// The same with every place of it somewhere else.
    #[must_use]
    pub fn map(&self, to: impl Fn(Place) -> Place) -> Self {
        Self {
            at: to(self.at),
            before: self.before.map(&to),
            after: self.after.map(&to),
        }
    }

    /// The same point on a line that goes the other way.
    #[must_use]
    pub const fn turned_round(self) -> Self {
        Self {
            at: self.at,
            before: self.after,
            after: self.before,
        }
    }

    /// Moves one of its handles, and the other one with it.
    pub fn pull(&mut self, is_after: bool, to: Place, bond: Bond) {
        let far = |other: Option<Place>| other.map(|other| apart(self.at, other));
        let (own, other) = if is_after {
            (&mut self.after, &mut self.before)
        } else {
            (&mut self.before, &mut self.after)
        };
        *own = Some(to);
        match bond {
            Bond::Loose => {}
            Bond::Even => *other = Some(across(self.at, to, None)),
            Bond::Smooth => *other = Some(across(self.at, to, far(*other))),
        }
    }
}

/// The place across a point from another one: as far away, or this far.
fn across(at: Place, from: Place, far: Option<f64>) -> Place {
    let away = apart(at, from);
    let share = far.filter(|_| away > SAME).map_or(1.0, |far| far / away);
    (
        at.0 - (from.0 - at.0) * share,
        at.1 - (from.1 - at.1) * share,
    )
}

impl Piece {
    /// What bends it, wherever that is. A straight one has its handles on the
    /// line.
    fn bends(&self) -> [Place; 2] {
        self.handles.unwrap_or_else(|| {
            [
                between(self.from, self.to, 1.0 / 3.0),
                between(self.from, self.to, 2.0 / 3.0),
            ]
        })
    }

    /// The place so far along it, from 0 to 1.
    #[must_use]
    pub fn at(&self, along: f64) -> Place {
        let [b, c] = self.bends();
        let (a, d, t, s) = (self.from, self.to, along, 1.0 - along);
        let way = |a: f64, b: f64, c: f64, d: f64| {
            a * s * s * s + 3.0 * b * s * s * t + 3.0 * c * s * t * t + d * t * t * t
        };
        (way(a.0, b.0, c.0, d.0), way(a.1, b.1, c.1, d.1))
    }

    /// The two pieces on both sides of a place.
    #[must_use]
    pub fn split(&self, along: f64) -> (Self, Self) {
        let middle = self.at(along);
        let Some([b, c]) = self.handles else {
            let part = |from, to| Self {
                from,
                handles: None,
                to,
            };
            return (part(self.from, middle), part(middle, self.to));
        };
        let (ab, bc, cd) = (
            between(self.from, b, along),
            between(b, c, along),
            between(c, self.to, along),
        );
        let (abc, bcd) = (between(ab, bc, along), between(bc, cd, along));
        (
            Self {
                from: self.from,
                handles: Some([ab, abc]),
                to: middle,
            },
            Self {
                from: middle,
                handles: Some([bcd, cd]),
                to: self.to,
            },
        )
    }

    /// The place on it that is closest to another, and how far along that is.
    #[must_use]
    pub fn nearest(&self, to: Place) -> (f64, Place) {
        let far = |along: f64| apart(self.at(along), to);
        if self.handles.is_none() {
            let (x, y) = (self.to.0 - self.from.0, self.to.1 - self.from.1);
            let long = x * x + y * y;
            let along = if long > 0.0 {
                ((to.0 - self.from.0) * x + (to.1 - self.from.1) * y) / long
            } else {
                0.0
            };
            let along = along.clamp(0.0, 1.0);
            return (along, between(self.from, self.to, along));
        }
        // Wherever some places along it come closer than those beside them,
        // the closest around there.
        let step = 1.0 / f64::from(STEPS);
        let places: Vec<(f64, f64)> = (0..=STEPS)
            .map(|at| f64::from(at) * step)
            .map(|along| (along, far(along)))
            .collect();
        let mut best = places[0];
        for (at, own) in places.iter().enumerate() {
            let before = at.checked_sub(1).and_then(|at| places.get(at));
            let around = [before, places.get(at + 1)];
            if around.into_iter().flatten().any(|other| other.1 < own.1) {
                continue;
            }
            let (mut low, mut high) = ((own.0 - step).max(0.0), (own.0 + step).min(1.0));
            for _ in 0..40 {
                let third = (high - low) / 3.0;
                if far(low + third) < far(high - third) {
                    high -= third;
                } else {
                    low += third;
                }
            }
            let along = f64::midpoint(low, high);
            // The very ends are never quite reached that way.
            for found in [*own, (along, far(along))] {
                if found.1 < best.1 {
                    best = found;
                }
            }
        }
        (best.0, self.at(best.0))
    }

    /// Whether a place is certainly farther from it than this. A box around
    /// its handles tells, without looking at the line itself.
    fn is_farther(&self, (x, y): Place, than: f64) -> bool {
        let [b, c] = self.bends();
        let out = |at: f64, sides: [f64; 4]| {
            let low = sides.into_iter().fold(f64::INFINITY, f64::min);
            let high = sides.into_iter().fold(f64::NEG_INFINITY, f64::max);
            (low - at).max(at - high).max(0.0)
        };
        let across = out(x, [self.from.0, b.0, c.0, self.to.0]);
        let down = out(y, [self.from.1, b.1, c.1, self.to.1]);
        across.hypot(down) > than
    }

    /// The box around it.
    #[must_use]
    pub fn bounds(&self) -> Rect {
        let mut bounds = Rect::new(self.from.0, self.from.1, 0.0, 0.0);
        let mut take = |(x, y): Place| bounds = bounds.union(&Rect::new(x, y, 0.0, 0.0));
        take(self.to);
        if let Some([b, c]) = self.handles {
            let turns = [
                turns(self.from.0, b.0, c.0, self.to.0),
                turns(self.from.1, b.1, c.1, self.to.1),
            ];
            for along in turns.into_iter().flatten().flatten() {
                take(self.at(along));
            }
        }
        bounds
    }

    /// The same bent so that the place so far along it is somewhere else. Both
    /// ends stay.
    #[must_use]
    pub fn bent(&self, along: f64, to: Place) -> Self {
        let along = along.clamp(0.05, 0.95);
        let now = self.at(along);
        let by = (to.0 - now.0, to.1 - now.1);
        // Close to an end only the handle there moves, and in the middle both.
        let share = if along <= 1.0 / 6.0 {
            0.0
        } else if along <= 0.5 {
            ((6.0 * along - 1.0) / 2.0).powi(3) / 2.0
        } else if along <= 5.0 / 6.0 {
            0.5 + (1.0 - ((6.0 * (1.0 - along) - 1.0) / 2.0).powi(3)) / 2.0
        } else {
            1.0
        };
        let rest = 1.0 - along;
        let first = (1.0 - share) / (3.0 * along * rest * rest);
        let second = share / (3.0 * along * along * rest);
        let [b, c] = self.bends();
        Self {
            handles: Some([
                (b.0 + by.0 * first, b.1 + by.1 * first),
                (c.0 + by.0 * second, c.1 + by.1 * second),
            ]),
            ..*self
        }
    }
}

/// How far along a curve turns back, one way.
fn turns(a: f64, b: f64, c: f64, d: f64) -> [Option<f64>; 2] {
    let (square, line, rest) = (d - a + 3.0 * (b - c), 2.0 * (a - 2.0 * b + c), b - a);
    let is_inside = |along: &f64| *along > 0.0 && *along < 1.0;
    if square.abs() < 1e-12 {
        let only = (line.abs() > 1e-12).then(|| -rest / line);
        return [only.filter(is_inside), None];
    }
    let under = line * line - 4.0 * square * rest;
    if under < 0.0 {
        return [None, None];
    }
    let root = under.sqrt();
    [-root, root].map(|root| Some((root - line) / (2.0 * square)).filter(is_inside))
}

impl Strand {
    /// How many pieces it has.
    #[must_use]
    pub const fn pieces(&self) -> usize {
        match self.knots.len() {
            0 | 1 => 0,
            count if self.is_closed => count,
            count => count - 1,
        }
    }

    /// The piece that starts at a point.
    #[must_use]
    pub fn piece(&self, knot: usize) -> Option<Piece> {
        if knot >= self.pieces() {
            return None;
        }
        let from = self.knots.get(knot)?;
        let to = self.knots.get((knot + 1) % self.knots.len())?;
        let handles = (from.after.is_some() || to.before.is_some())
            .then(|| [from.after.unwrap_or(from.at), to.before.unwrap_or(to.at)]);
        Some(Piece {
            from: from.at,
            handles,
            to: to.at,
        })
    }

    /// Changes the piece that starts at a point. Its ends stay where they are.
    pub fn bend(&mut self, knot: usize, handles: Option<[Place; 2]>) {
        if knot >= self.pieces() {
            return;
        }
        let next = (knot + 1) % self.knots.len();
        self.knots[knot].after = handles.map(|own| own[0]);
        self.knots[next].before = handles.map(|own| own[1]);
    }

    /// Makes a point on it where there was none. The line stays as it is.
    /// Gives back which one that is.
    pub fn cut(&mut self, knot: usize, along: f64) -> Option<usize> {
        let piece = self.piece(knot)?;
        let (one, other) = piece.split(along);
        let new = Knot {
            at: one.to,
            before: one.handles.map(|own| own[1]),
            after: other.handles.map(|own| own[0]),
        };
        let next = (knot + 1) % self.knots.len();
        self.knots[knot].after = one.handles.map(|own| own[0]);
        self.knots[next].before = other.handles.map(|own| own[1]);
        self.knots.insert(knot + 1, new);
        Some(knot + 1)
    }

    /// Makes it go the other way.
    pub fn turn_round(&mut self) {
        self.knots.reverse();
        for knot in &mut self.knots {
            *knot = knot.turned_round();
        }
    }

    /// Makes a point smooth, with handles that follow its neighbours.
    pub fn smooth(&mut self, knot: usize) {
        let count = self.knots.len();
        let Some(own) = self.knots.get(knot).copied() else {
            return;
        };
        let around = |by: usize, is_there: bool| {
            is_there
                .then(|| self.knots.get((knot + by) % count))
                .flatten()
                .map(|other| other.at)
        };
        let last = around(count - 1, self.is_closed || knot > 0);
        let next = around(1, self.is_closed || knot + 1 < count);
        let (Some(last), Some(next)) = (last, next) else {
            // An end bends towards what is next to it.
            if let Some(next) = next {
                self.knots[knot].after = Some(between(own.at, next, 1.0 / 3.0));
            } else if let Some(last) = last {
                self.knots[knot].before = Some(between(own.at, last, 1.0 / 3.0));
            }
            return;
        };
        let way = (next.0 - last.0, next.1 - last.1);
        let long = way.0.hypot(way.1);
        if long < SAME {
            return;
        }
        let handle = |to: Place, sign: f64| {
            let far = apart(own.at, to) / 3.0 * sign / long;
            Some((own.at.0 + way.0 * far, own.at.1 + way.1 * far))
        };
        self.knots[knot].before = handle(last, -1.0);
        self.knots[knot].after = handle(next, 1.0);
    }

    fn write(&self, out: &mut String) {
        let Some(first) = self.knots.first() else {
            return;
        };
        let put = |out: &mut String, letter: char, places: &[Place]| {
            out.push(letter);
            for (at, (x, y)) in places.iter().enumerate() {
                let space = if at == 0 { "" } else { " " };
                let _ = write!(out, "{space}{} {}", neat(*x), neat(*y));
            }
        };
        put(out, 'M', &[first.at]);
        for at in 0..self.pieces() {
            let Some(piece) = self.piece(at) else { break };
            match piece.handles {
                Some([b, c]) => put(out, 'C', &[b, c, piece.to]),
                // Closing it draws the last straight piece.
                None if self.is_closed && at + 1 == self.pieces() => {}
                None => put(out, 'L', &[piece.to]),
            }
        }
        if self.is_closed {
            out.push('Z');
        }
    }
}

/// A length as a file has it.
fn neat(length: f64) -> f64 {
    (length * 1000.0).round() / 1000.0 + 0.0
}

impl Curve {
    /// Reads the path of an SVG.
    #[must_use]
    pub fn read(data: &str) -> Option<Self> {
        let path = read_path(data).filter(Path::is_finite)?;
        Some(Self::from(&path))
    }

    /// The path of an SVG.
    #[must_use]
    pub fn svg(&self) -> String {
        let mut out = String::new();
        for strand in &self.strands {
            strand.write(&mut out);
        }
        out
    }

    /// The same for drawing.
    #[must_use]
    pub fn path(&self) -> Path {
        let point = |(x, y): Place| Point::new(px(x), px(y));
        let mut path = PathBuilder::new();
        for strand in &self.strands {
            let Some(first) = strand.knots.first() else {
                continue;
            };
            path.move_to(point(first.at));
            for piece in (0..strand.pieces()).filter_map(|at| strand.piece(at)) {
                match piece.handles {
                    Some([b, c]) => path.cubic_to(point(b), point(c), point(piece.to)),
                    None => path.line_to(point(piece.to)),
                };
            }
            if strand.is_closed {
                path.close();
            }
        }
        path.detach()
    }

    /// The same with every place of it somewhere else.
    #[must_use]
    pub fn map(&self, to: impl Fn(Place) -> Place) -> Self {
        let strands = self.strands.iter().map(|strand| Strand {
            knots: strand.knots.iter().map(|knot| knot.map(&to)).collect(),
            is_closed: strand.is_closed,
        });
        Self {
            strands: strands.collect(),
        }
    }

    /// The box around its lines. Handles don't count.
    #[must_use]
    pub fn bounds(&self) -> Option<Rect> {
        let pieces = self.strands.iter().flat_map(|strand| {
            let pieces = (0..strand.pieces()).filter_map(|at| strand.piece(at));
            pieces.map(|piece| piece.bounds())
        });
        pieces.reduce(|all, one| all.union(&one))
    }

    /// One of its points.
    #[must_use]
    pub fn knot(&self, spot: Spot) -> Option<&Knot> {
        self.strands.get(spot.strand)?.knots.get(spot.knot)
    }

    /// The same, to change it.
    pub fn knot_mut(&mut self, spot: Spot) -> Option<&mut Knot> {
        self.strands.get_mut(spot.strand)?.knots.get_mut(spot.knot)
    }

    /// All of its points.
    pub fn spots(&self) -> impl Iterator<Item = (Spot, &Knot)> {
        self.strands.iter().enumerate().flat_map(|(strand, own)| {
            let knots = own.knots.iter().enumerate();
            knots.map(move |(knot, own)| (Spot { strand, knot }, own))
        })
    }

    /// Whether a point is at the end of a line that isn't closed.
    #[must_use]
    pub fn is_end(&self, spot: Spot) -> bool {
        self.strands.get(spot.strand).is_some_and(|strand| {
            !strand.is_closed && (spot.knot == 0 || spot.knot + 1 == strand.knots.len())
        })
    }

    /// The place on its lines that is closest to another, when it is no
    /// farther than `most`.
    #[must_use]
    pub fn nearest(&self, to: Place, most: f64) -> Option<Near> {
        let mut best: Option<Near> = None;
        for (at, strand) in self.strands.iter().enumerate() {
            for knot in 0..strand.pieces() {
                let Some(piece) = strand.piece(knot) else {
                    break;
                };
                let reach = best.map_or(most, |best| best.away);
                if piece.is_farther(to, reach) {
                    continue;
                }
                let (along, place) = piece.nearest(to);
                let away = apart(place, to);
                if away <= reach {
                    best = Some(Near {
                        spot: Spot { strand: at, knot },
                        along,
                        at: place,
                        away,
                    });
                }
            }
        }
        best
    }

    /// Takes points out. What was on both sides of one is joined, and a line
    /// with a single point left goes too.
    pub fn remove(&mut self, spots: &[Spot]) {
        for (at, strand) in self.strands.iter_mut().enumerate() {
            let mut knot = 0;
            strand.knots.retain(|_| {
                let spot = Spot { strand: at, knot };
                knot += 1;
                !spots.contains(&spot)
            });
            if strand.knots.len() < 3
                && strand.is_closed
                && strand.knots.iter().all(|own| own.bond() == Bond::Loose)
            {
                strand.is_closed = false;
            }
        }
        self.strands.retain(|strand| strand.knots.len() > 1);
    }

    /// Joins the ends of two lines with a new piece, or closes a line when
    /// both are its own. Gives back where the second one is now.
    pub fn join(&mut self, from: Spot, to: Spot) -> Option<Spot> {
        if !self.is_end(from) || !self.is_end(to) || from == to {
            return None;
        }
        if from.strand == to.strand {
            self.strands[from.strand].is_closed = true;
            return Some(to);
        }
        // The first one ends where the second one starts.
        if from.knot == 0 {
            self.strands[from.strand].turn_round();
        }
        if to.knot != 0 {
            self.strands[to.strand].turn_round();
        }
        let other = self.strands.remove(to.strand);
        let strand = from.strand - usize::from(to.strand < from.strand);
        let own = &mut self.strands[strand];
        let knot = own.knots.len();
        own.knots.extend(other.knots);
        Some(Spot { strand, knot })
    }
}

impl From<&Path> for Curve {
    fn from(path: &Path) -> Self {
        let mut strands: Vec<Strand> = Vec::new();
        let points = path.points().iter();
        let mut places = points.map(|point| (f64::from(point.x), f64::from(point.y)));
        let mut weights = path.conic_weights().iter().map(|own| f64::from(*own));
        let mut now = Strand::default();
        for verb in path.verbs() {
            let mut next = || places.next().unwrap_or_default();
            let last = now.knots.last().map_or((0.0, 0.0), |knot| knot.at);
            let (handles, to) = match verb {
                PathVerb::Move => {
                    strands.push(std::mem::take(&mut now));
                    now.knots.push(Knot::new(next()));
                    continue;
                }
                PathVerb::Close => {
                    now.close();
                    let start = now.knots.first().copied().unwrap_or_default();
                    strands.push(std::mem::take(&mut now));
                    now.knots.push(Knot::new(start.at));
                    continue;
                }
                PathVerb::Line => (None, next()),
                PathVerb::Quad => {
                    let (bend, to) = (next(), next());
                    let share = 2.0 / 3.0;
                    let handles = [between(last, bend, share), between(to, bend, share)];
                    (Some(handles), to)
                }
                PathVerb::Conic => {
                    let (bend, to) = (next(), next());
                    // Goes through the same middle, the same way.
                    let weight = weights.next().unwrap_or(1.0);
                    let share = 4.0 * weight / (3.0 * (1.0 + weight));
                    let handles = [between(last, bend, share), between(to, bend, share)];
                    (Some(handles), to)
                }
                PathVerb::Cubic => {
                    let handles = [next(), next()];
                    (Some(handles), next())
                }
            };
            let [after, before] = handles.map_or([None, None], |[b, c]| {
                [
                    Some(b).filter(|own| !is_same(*own, last)),
                    Some(c).filter(|own| !is_same(*own, to)),
                ]
            });
            // A line that goes nowhere has no points of its own.
            if is_same(to, last) && after.is_none() && before.is_none() {
                continue;
            }
            if let Some(knot) = now.knots.last_mut() {
                knot.after = after;
            }
            now.knots.push(Knot {
                at: to,
                before,
                after: None,
            });
        }
        strands.push(now);
        strands.retain(|strand| strand.knots.len() > 1);
        Self { strands }
    }
}

impl Strand {
    /// Joins its last point to its first. When they are in the same place
    /// already they become one.
    fn close(&mut self) {
        self.is_closed = true;
        let count = self.knots.len();
        if count > 2 && is_same(self.knots[0].at, self.knots[count - 1].at) {
            let last = self.knots.pop();
            self.knots[0].before = last.and_then(|last| last.before);
        }
    }
}

#[cfg(test)]
#[path = "curve_tests.rs"]
mod tests;
