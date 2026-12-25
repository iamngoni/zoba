//
//  Zoba
//  curves.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns the points along an edge into corners, straight lines and curves.
//!
//! What a person would draw comes out: a corner is where two sides meet, not
//! the pixels that round it off; a line that is nearly level is level; a
//! circle is a circle; and curves have few points, the outermost ones where
//! they turn.

use std::{
    f64::consts::PI,
    ops::{Add, Mul, Sub},
};

use super::fit;

/// How far the points are apart in which edges are looked at.
const STEP: f64 = 0.75;
/// The points from here on, on both sides of a corner, show where its sides
/// run. Those closer are rounded off by the pixels.
const NEAR: usize = 2;
/// The last points looked at on both sides of a corner.
const FAR: usize = 6;
/// A straight part that starts so close to a corner starts at it.
const TOUCH: usize = 2 * NEAR;
/// The least a corner turns.
const TURN: f64 = 0.5;
/// How many points a straight line needs between two round corners.
const SHORT: usize = 16;
/// How many it needs to be one wherever it is.
const LONG: usize = 64;

/// A place on a picture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Point {
    pub(crate) x: f64,
    pub(crate) y: f64,
}

impl Point {
    pub(crate) const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub(super) fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y
    }

    pub(super) fn cross(self, other: Self) -> f64 {
        self.x * other.y - self.y * other.x
    }

    pub(super) fn length(self) -> f64 {
        self.x.hypot(self.y)
    }

    pub(super) fn away(self, other: Self) -> f64 {
        (self - other).length()
    }

    /// The same way, one long.
    pub(super) fn unit(self) -> Self {
        let length = self.length();
        if length > 1e-9 {
            self * (1.0 / length)
        } else {
            Self::new(1.0, 0.0)
        }
    }

    /// The way to its right hand. Down is positive.
    pub(super) fn right(self) -> Self {
        Self::new(-self.y, self.x)
    }

    pub(super) fn toward(self, other: Self, part: f64) -> Self {
        self + (other - self) * part
    }
}

impl Add for Point {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }
}

impl Sub for Point {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }
}

impl Mul<f64> for Point {
    type Output = Self;

    fn mul(self, by: f64) -> Self {
        Self::new(self.x * by, self.y * by)
    }
}

/// What an outline does next, from where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Piece {
    Line(Point),
    Curve(Point, Point, Point),
}

impl Piece {
    pub(super) fn end(&self) -> Point {
        match self {
            Self::Line(end) | Self::Curve(_, _, end) => *end,
        }
    }
}

/// A closed outline.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Outline {
    pub(crate) start: Point,
    pub(crate) pieces: Vec<Piece>,
}

impl Outline {
    /// The outline of a whole picture.
    #[expect(clippy::cast_precision_loss, reason = "the sides of a picture")]
    pub(super) fn sheet(width: usize, height: usize) -> Self {
        let (width, height) = (width as f64, height as f64);
        let corners = [(width, 0.0), (width, height), (0.0, height), (0.0, 0.0)];
        Self {
            start: Point::default(),
            pieces: corners.map(|(x, y)| Piece::Line(Point::new(x, y))).to_vec(),
        }
    }

    /// How far it goes: its left and top, then its right and bottom.
    pub(super) fn bounds(&self) -> (Point, Point) {
        let (mut least, mut most) = (self.start, self.start);
        let mut reach = |x: f64, y: f64| {
            (least.x, most.x) = (least.x.min(x), most.x.max(x));
            (least.y, most.y) = (least.y.min(y), most.y.max(y));
        };
        let mut from = self.start;
        for piece in &self.pieces {
            let to = piece.end();
            reach(to.x, to.y);
            if let Piece::Curve(a, b, _) = piece {
                for x in turns([from.x, a.x, b.x, to.x]) {
                    reach(x, to.y);
                }
                for y in turns([from.y, a.y, b.y, to.y]) {
                    reach(to.x, y);
                }
            }
            from = to;
        }
        (least, most)
    }

    /// The same outline the other way round.
    pub(super) fn back(&self) -> Self {
        let ends = self.pieces.iter().map(Piece::end);
        let from: Vec<Point> = [self.start].into_iter().chain(ends).collect();
        let pieces = self.pieces.iter().zip(&from).rev();
        let pieces = pieces.map(|(piece, from)| match piece {
            Piece::Line(_) => Piece::Line(*from),
            Piece::Curve(a, b, _) => Piece::Curve(*b, *a, *from),
        });
        Self {
            start: from.last().copied().unwrap_or_default(),
            pieces: pieces.collect(),
        }
    }

    /// The same outline somewhere else.
    pub(super) fn moved(&self, by: Point) -> Self {
        let pieces = self.pieces.iter().map(|piece| match piece {
            Piece::Line(to) => Piece::Line(*to + by),
            Piece::Curve(a, b, to) => Piece::Curve(*a + by, *b + by, *to + by),
        });
        Self {
            start: self.start + by,
            pieces: pieces.collect(),
        }
    }
}

/// Where a curve turns back in one direction, from the places of its four
/// points in it.
fn turns([from, a, b, to]: [f64; 4]) -> impl Iterator<Item = f64> {
    let (first, second, third) = (a - from, b - a, to - b);
    // Where first (1-t)² + 2 second (1-t)t + third t² is nothing.
    let square = first - 2.0 * second + third;
    let half = second - first;
    let parts = if square.abs() < 1e-12 {
        [-first / (2.0 * half), f64::NAN]
    } else {
        let root = (half * half - square * first).sqrt();
        [(-half + root) / square, (-half - root) / square]
    };
    let at = move |t: f64| {
        let u = 1.0 - t;
        u * u * u * from + 3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t * to
    };
    let parts = parts.into_iter().filter(|t| (0.0..=1.0).contains(t));
    parts.map(at)
}

/// A straight line through some points.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Line {
    through: Point,
    way: Point,
}

impl Line {
    /// The line that is closest to all points, going from the first to the
    /// last.
    fn along(points: &[Point]) -> Self {
        #[expect(clippy::cast_precision_loss, reason = "a few points")]
        let share = 1.0 / points.len().max(1) as f64;
        let through = points.iter().fold(Point::default(), |sum, p| sum + *p) * share;
        let (mut wide, mut high, mut both) = (0.0, 0.0, 0.0);
        for point in points {
            let off = *point - through;
            wide += off.x * off.x;
            high += off.y * off.y;
            both += off.x * off.y;
        }
        let angle = 0.5 * (2.0 * both).atan2(wide - high);
        let mut way = Point::new(angle.cos(), angle.sin());
        if let (Some(first), Some(last)) = (points.first(), points.last())
            && (*last - *first).dot(way) < 0.0
        {
            way = way * -1.0;
        }
        Self { through, way }
    }

    /// How far a point is off to its side.
    fn off(&self, point: Point) -> f64 {
        self.way.cross(point - self.through)
    }

    /// The point on it that is closest to another.
    fn closest(&self, point: Point) -> Point {
        self.through + self.way * self.way.dot(point - self.through)
    }

    fn meets(&self, other: &Self) -> Option<Point> {
        let turn = self.way.cross(other.way);
        if turn.abs() < 0.05 {
            return None;
        }
        let along = (other.through - self.through).cross(other.way) / turn;
        Some(self.through + self.way * along)
    }

    /// Makes a line that is nearly level or upright exactly so.
    fn squared(mut self, length: f64) -> Self {
        let slack = (0.5 / length.max(1.0)).clamp(0.004, 0.06);
        if self.way.y.abs() < slack {
            self.way = Point::new(self.way.x.signum(), 0.0);
        } else if self.way.x.abs() < slack {
            self.way = Point::new(0.0, self.way.y.signum());
        }
        self
    }
}

/// The outline along points that go around something, for which `within` says
/// how far it may be off.
pub(super) fn closed(points: &[Point], within: f64) -> Option<Outline> {
    let even = evenly(points, true);
    if even.len() < 4 {
        return None;
    }
    let corners = corners(&even, true);
    if let Some(first) = corners.first() {
        // Starts at a corner, so that every side is between two of them.
        let start = first.at;
        let turned: Vec<Point> = (0..=even.len())
            .map(|step| even[(start + step) % even.len()])
            .collect();
        let mut ends: Vec<Corner> = corners
            .iter()
            .map(|corner| Corner {
                at: corner.at - start,
                ..*corner
            })
            .collect();
        ends.push(Corner {
            at: even.len(),
            ..*first
        });
        return Some(sides(&turned, ends, true, within));
    }
    Some(circle(&even).unwrap_or_else(|| fit::round(&even, within)))
}

/// The pieces along points that go from one place to another. The first and
/// the last can be pinned, and else may move a little to where a line goes.
pub(super) fn open(points: &[Point], pins: (bool, bool), within: f64) -> Outline {
    let even = evenly(points, false);
    let last = even.len() - 1;
    let mut ends = vec![Corner::end(0, even[0], pins.0)];
    ends.extend(corners(&even, false));
    ends.push(Corner::end(last, even[last], pins.1));
    sides(&even, ends, false, within)
}

/// Points on the same way with even gaps.
fn evenly(points: &[Point], is_closed: bool) -> Vec<Point> {
    let mut way: Vec<Point> = points.to_vec();
    if is_closed {
        way.extend(points.first().copied());
    }
    let length: f64 = way.windows(2).map(|pair| pair[0].away(pair[1])).sum();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a picture's edges are far shorter"
    )]
    let count = ((length / STEP).round() as usize).max(2);
    #[expect(clippy::cast_precision_loss, reason = "a small number")]
    let step = length / count as f64;
    let mut even = Vec::with_capacity(count + 1);
    even.extend(way.first().copied());
    let mut left = step;
    for pair in way.windows(2) {
        let long = pair[0].away(pair[1]);
        let mut done = 0.0;
        while long - done >= left && even.len() < count {
            done += left;
            even.push(pair[0].toward(pair[1], done / long));
            left = step;
        }
        left -= long - done;
    }
    if !is_closed {
        even.extend(way.last().copied());
    }
    even
}

/// A place where an outline turns at once.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Corner {
    /// Which of the points it is.
    at: usize,
    /// Where it really is.
    point: Point,
    turn: f64,
    /// Whether it is known where it is.
    is_pinned: bool,
}

impl Corner {
    fn end(at: usize, point: Point, is_pinned: bool) -> Self {
        Self {
            at,
            point,
            turn: 0.0,
            is_pinned,
        }
    }
}

/// Finds the corners.
///
/// The lines along both sides meet at a corner's very tip, close to the
/// points. On a curve they meet as far out as a curve's lines do.
fn corners(even: &[Point], is_closed: bool) -> Vec<Corner> {
    let count = even.len();
    if count < 2 * FAR + 2 {
        return Vec::new();
    }
    let range = if is_closed {
        0..count
    } else {
        FAR..count - FAR
    };
    let mut found: Vec<Corner> = range
        .filter_map(|at| corner(even, at, (FAR, FAR)))
        .collect();
    // Next to a corner the lines still meet close by. The sharpest is it.
    found.sort_by(|a, b| b.turn.total_cmp(&a.turn).then(a.at.cmp(&b.at)));
    let mut kept: Vec<Corner> = Vec::new();
    for new in found {
        // How many points there are to the corners before and after it.
        let room = |is_after: bool| {
            let ways = kept.iter().map(|other| {
                let (from, to) = if is_after {
                    (new.at, other.at)
                } else {
                    (other.at, new.at)
                };
                if is_closed {
                    (to + count - from) % count
                } else {
                    to.checked_sub(from).unwrap_or(count)
                }
            });
            ways.min().unwrap_or(count)
        };
        let (back, ahead) = (room(false), room(true));
        if back.min(ahead) > FAR {
            kept.push(new);
            continue;
        }
        // Two corners can be close, as at the end of a thin bar. Then this
        // one is sharp without the other's help.
        let reach = |room: usize| room.saturating_sub(NEAR).min(FAR);
        let reach = (reach(back), reach(ahead));
        if reach.0.min(reach.1) > NEAR
            && let Some(own) = corner(even, new.at, reach)
            && own.turn > 1.6 * TURN
            && kept.iter().all(|other| other.point.away(own.point) > 2.5)
        {
            kept.push(own);
        }
    }
    kept.sort_by_key(|corner| corner.at);
    kept
}

/// The corner at a point, looking so many points back and ahead.
fn corner(even: &[Point], at: usize, (back, ahead): (usize, usize)) -> Option<Corner> {
    let count = even.len();
    let part = |from: usize, to: usize| -> Vec<Point> {
        (from..=to).map(|place| even[place % count]).collect()
    };
    let here = at + count;
    let first = Line::along(&part(here - back, here - NEAR));
    let second = Line::along(&part(here + NEAR, here + ahead));
    let turn = first
        .way
        .cross(second.way)
        .atan2(first.way.dot(second.way))
        .abs();
    if turn < TURN {
        return None;
    }
    if turn > 2.6 {
        // It comes back nearly the way it went, so the lines meet far away.
        let out = first.way - second.way;
        let place = (here - back..=here + ahead)
            .max_by(|a, b| {
                let far = |place: &usize| even[place % count].dot(out);
                far(a).total_cmp(&far(b))
            })
            .unwrap_or(here);
        return Some(Corner {
            at: place % count,
            point: even[place % count],
            turn,
            is_pinned: false,
        });
    }
    let around = part(here - 2, here + 2);
    #[expect(clippy::cast_precision_loss, reason = "a few points")]
    let apart = (back + ahead + 2 * NEAR) as f64 / 2.0 * STEP;
    let point = tip(&first, &second, &around, (turn, apart))?;
    // From two points before it to two after, a corner looks the same.
    let near = |place: &usize| even[place % count].away(point);
    let closest = (here - NEAR..=here + NEAR).min_by(|a, b| near(a).total_cmp(&near(b)));
    Some(Corner {
        at: closest.unwrap_or(here) % count,
        point,
        turn,
        is_pinned: false,
    })
}

/// Where the lines along two sides meet, if that is a corner. They turn so
/// much, and their middles are so far apart along the way.
fn tip(first: &Line, second: &Line, around: &[Point], (turn, apart): (f64, f64)) -> Option<Point> {
    let here = around[around.len() / 2];
    let tip = first.meets(second)?;
    let off = around
        .windows(2)
        .map(|pair| to_side(tip, pair[0], pair[1]))
        .fold(f64::INFINITY, f64::min);
    let on_curve = apart / turn * (1.0 / (turn / 2.0).cos() - 1.0);
    let is_sharp = off < 0.45 * on_curve && on_curve - off > 0.22;
    is_sharp.then_some(if tip.away(here) < reach(turn) {
        tip
    } else {
        here
    })
}

/// How far the tip of a corner can be from where the pixels round it off: the
/// sharper it is, the farther.
fn reach(turn: f64) -> f64 {
    (1.1 + 0.6 * (turn / 2.0).tan()).min(4.0)
}

/// How far a point is from the line between two others.
fn to_side(point: Point, from: Point, to: Point) -> f64 {
    let way = to - from;
    let part = (point - from).dot(way) / way.dot(way).max(1e-12);
    point.away(from.toward(to, part.clamp(0.0, 1.0)))
}

/// What is between two corners.
struct Side {
    points: Vec<Point>,
    /// The line it is, if it is straight.
    line: Option<Line>,
    /// The straight parts of a curve.
    runs: Vec<Run>,
}

impl Side {
    fn of(first: &Corner, last: &Corner, inner: &[Point]) -> Self {
        let (from, to) = (first.point, last.point);
        let mut points = vec![from];
        points.extend(inner);
        points.push(to);
        // The points next to a corner can still be rounded off.
        let middle = || inner.get(2..inner.len().saturating_sub(2));
        let line = straight(from, to, inner).or_else(|| {
            let middle = middle().filter(|points| points.len() > 6)?;
            straight(from, to, middle)
        });
        // Where an end can't move, the line has to go there by itself.
        let line = line.filter(|line| {
            [first, last]
                .iter()
                .all(|end| !end.is_pinned || line.off(end.point).abs() < 0.6)
        });
        let runs = if line.is_none() {
            runs(&points)
        } else {
            Vec::new()
        };
        Self { points, line, runs }
    }

    /// The line it starts along, and the one it ends along.
    fn ends(&self) -> (Option<Line>, Option<Line>) {
        let last = self.points.len() - 1;
        let first = self.runs.first().filter(|run| run.from <= TOUCH);
        let end = self.runs.last().filter(|run| run.to + TOUCH >= last);
        (
            self.line.or(first.map(Run::line)),
            self.line.or(end.map(Run::line)),
        )
    }
}

/// The pieces between corners.
fn sides(even: &[Point], mut ends: Vec<Corner>, is_closed: bool, within: f64) -> Outline {
    let mut all: Vec<Side> = ends
        .windows(2)
        .map(|pair| {
            let (from, to) = (pair[0].at + NEAR, pair[1].at.saturating_sub(NEAR));
            let inner = if from <= to { &even[from..=to] } else { &[] };
            Side::of(&pair[0], &pair[1], inner)
        })
        .collect();
    // Corners are where the lines meet, now that these are known better.
    let last = ends.len() - 1;
    for (place, end) in ends.iter_mut().enumerate() {
        let before = match place {
            0 if is_closed => all[last - 1].ends().1,
            0 => None,
            _ => all[place - 1].ends().1,
        };
        let after = match place {
            _ if place < last => all[place].ends().0,
            _ if is_closed => all[0].ends().0,
            _ => None,
        };
        if end.is_pinned {
            continue;
        }
        let here = end.point;
        end.point = match (before, after) {
            (Some(before), Some(after)) => before
                .meets(&after)
                .filter(|point| {
                    let turn = before.way.cross(after.way).atan2(before.way.dot(after.way));
                    point.away(here) < reach(turn.abs())
                })
                .unwrap_or_else(|| before.closest(after.closest(here))),
            (Some(line), None) | (None, Some(line)) => line.closest(here),
            (None, None) => here,
        };
    }
    let mut pieces = Vec::new();
    for (pair, side) in ends.windows(2).zip(&mut all) {
        let (from, to) = (pair[0].point, pair[1].point);
        if side.line.is_some() {
            if from.away(to) > 1e-6 {
                pieces.push(Piece::Line(to));
            }
        } else {
            let last = side.points.len() - 1;
            side.points[0] = from;
            side.points[last] = to;
            for run in &mut side.runs {
                if run.from <= TOUCH {
                    (run.from, run.start) = (0, from);
                }
                if run.to + TOUCH >= last {
                    (run.to, run.end) = (last, to);
                }
            }
            pieces.extend(fit::between(&side.points, &side.runs, None, None, within));
        }
    }
    Outline {
        start: ends[0].point,
        pieces,
    }
}

/// The line between two corners, if it is one.
fn straight(from: Point, to: Point, inner: &[Point]) -> Option<Line> {
    let length = from.away(to);
    if inner.len() < 4 {
        let line = Line::along(&[from, to]);
        let is_near = inner.iter().all(|point| line.off(*point).abs() < 0.5);
        return is_near.then(|| line.squared(length));
    }
    let first = Line::along(inner);
    let far = |line: &Line, point: &Point| line.off(*point).abs();
    // A few points may be off a little, where something else touches it.
    let near: Vec<Point> = inner
        .iter()
        .copied()
        .filter(|point| far(&first, point) < 0.35)
        .collect();
    let line = Line::along(&near);
    let is_near = near.len() * 10 >= inner.len() * 9
        && near.iter().all(|point| far(&line, point) < 0.35)
        && inner.iter().all(|point| far(&line, point) < 0.9);
    // The part between two spokes of a small wheel is short, but not straight.
    let slack = (0.02 + 0.012 * length).min(0.14);
    (is_near && bend(&near, &line).abs() < slack).then(|| line.squared(length))
}

/// How far the middle of some points is off the line between their ends, as
/// a bow is off its string.
fn bend(points: &[Point], line: &Line) -> f64 {
    let half = points
        .iter()
        .map(|point| line.way.dot(*point - line.through).abs())
        .fold(1e-9, f64::max);
    // The part of a parabola there is in the points, whatever their line.
    let (mut square, mut both, mut mean, mut fourth) = (0.0, 0.0, 0.0, 0.0);
    for point in points {
        let along = line.way.dot(*point - line.through) / half;
        square += along * along;
        fourth += along.powi(4);
        both += along * along * line.off(*point);
        mean += line.off(*point);
    }
    #[expect(clippy::cast_precision_loss, reason = "a small number")]
    let count = points.len() as f64;
    let spread = fourth - square * square / count;
    if spread.abs() < 1e-9 {
        0.0
    } else {
        (both - mean * square / count) / spread
    }
}

/// The straight parts of a way that has no corners.
pub(super) fn runs(points: &[Point]) -> Vec<Run> {
    let mut found = Vec::new();
    let mut from = 0;
    while from + SHORT <= points.len() {
        if let Some(to) = straight_to(points, from) {
            found.extend(run(points, from, to));
            from = to;
        } else {
            from += 3;
        }
    }
    found
}

/// The last point to which a way is straight from another, if it is.
fn straight_to(points: &[Point], from: usize) -> Option<usize> {
    let is_straight = |count: usize| {
        points.get(from..from + count).is_some_and(|part| {
            let line = Line::along(part);
            part.iter().all(|point| line.off(*point).abs() < 0.3) && bend(part, &line).abs() < 0.06
        })
    };
    let mut count = SHORT;
    if !is_straight(count) {
        return None;
    }
    for step in [64, 16, 4, 1] {
        while is_straight(count + step) {
            count += step;
        }
    }
    Some(from + count - 1)
}

/// The straight part from one point to another, without what it has taken of
/// the curves before and after it.
fn run(points: &[Point], from: usize, to: usize) -> Option<Run> {
    const SLACK: f64 = 0.08;
    let (mut first, mut last) = (from, to);
    let mut line = Line::along(&points[from..=to]);
    for slack in [1.5 * SLACK, SLACK] {
        let is_on = |place: &usize| line.off(points[*place]).abs() < slack;
        let on = (first..=last).find(is_on).zip((first..=last).rfind(is_on));
        let (start, end) = on.filter(|(start, end)| end - start > SHORT / 2)?;
        (first, last) = (start, end);
        line = Line::along(&points[first..=last]);
    }
    // A curve is four times as far from its line twice as far along. So it
    // started as far back as it still takes to get there.
    let is_near = |point: &&Point| line.off(**point).abs() < 4.0 * SLACK;
    let after = points[last + 1..].iter().take_while(is_near).count();
    let before = points[..first].iter().rev().take_while(is_near).count();
    let spare = (last - first).saturating_sub(SHORT / 2) / 2;
    if last + after + 1 < points.len() {
        last -= after.min(spare);
    }
    if first > before {
        first += before.min(spare);
    }
    let line = Line::along(&points[first..=last]).squared(points[first].away(points[last]));
    // A short piece of a wide curve looks straight too. But it goes on as it
    // is, while a line between two round corners stops at once.
    let turns = |next: Option<&Point>, at: usize| {
        next.is_none_or(|next| line.way.cross((*next - points[at]).unit()).abs() > 0.1)
    };
    let is_line = to - from >= LONG
        || turns(from.checked_sub(9).map(|place| &points[place]), from)
            && turns(points.get(to + 9), to);
    is_line.then(|| Run {
        from: first,
        to: last,
        start: line.closest(points[first]),
        end: line.closest(points[last]),
        way: line.way,
    })
}

/// A straight part of a way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Run {
    pub(super) from: usize,
    pub(super) to: usize,
    pub(super) start: Point,
    pub(super) end: Point,
    pub(super) way: Point,
}

impl Run {
    fn line(&self) -> Line {
        Line {
            through: self.start,
            way: self.way,
        }
    }
}

/// The circle through points, if they are on one. It goes round as they do.
fn circle(points: &[Point]) -> Option<Outline> {
    #[expect(clippy::cast_precision_loss, reason = "a small number")]
    let share = 1.0 / points.len() as f64;
    let mean = points.iter().fold(Point::default(), |sum, p| sum + *p) * share;
    // The circle with the least squares, found with its middle near nought.
    let (mut xx, mut yy, mut xy, mut xz, mut yz) = (0.0, 0.0, 0.0, 0.0, 0.0);
    let mut square = 0.0;
    for point in points {
        let off = *point - mean;
        let z = off.dot(off);
        xx += off.x * off.x;
        yy += off.y * off.y;
        xy += off.x * off.y;
        xz += off.x * z;
        yz += off.y * z;
        square += z * share;
    }
    let turn = 2.0 * (xx * yy - xy * xy);
    if turn.abs() < 1e-9 {
        return None;
    }
    let off = Point::new((xz * yy - yz * xy) / turn, (yz * xx - xz * xy) / turn);
    let radius = (off.dot(off) + square).sqrt();
    let middle = mean + off;
    let slack = 0.3 + 0.004 * radius;
    let is_round = points
        .iter()
        .all(|point| (point.away(middle) - radius).abs() < slack);
    if !is_round || radius < 1.0 {
        return None;
    }
    let next = points.iter().cycle().skip(1);
    let area: f64 = points.iter().zip(next).map(|(a, b)| a.cross(*b)).sum();
    let arm = radius * 4.0 / 3.0 * (PI / 8.0).tan();
    let at = |x: f64, y: f64| middle + Point::new(x * area.signum(), y);
    Some(Outline {
        start: at(0.0, -radius),
        pieces: vec![
            Piece::Curve(at(arm, -radius), at(radius, -arm), at(radius, 0.0)),
            Piece::Curve(at(radius, arm), at(arm, radius), at(0.0, radius)),
            Piece::Curve(at(-arm, radius), at(-radius, arm), at(-radius, 0.0)),
            Piece::Curve(at(-radius, -arm), at(-arm, -radius), at(0.0, -radius)),
        ],
    })
}

#[cfg(test)]
#[path = "curves_tests.rs"]
mod tests;
