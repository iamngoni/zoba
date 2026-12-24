//
//  Zoba
//  fit.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Finds the few curves that run along points.

use super::curves::{Outline, Piece, Point, Run, runs};

/// How far a way has to come back for a point to be its outermost.
const BACK: f64 = 0.8;

/// The curves around points without any corner. They go from the last point
/// to the first as smoothly as everywhere else.
pub(super) fn round(points: &[Point], within: f64) -> Outline {
    let count = points.len();
    let twice: Vec<Point> = points.iter().chain(points).copied().collect();
    // Starts where a straight part does, or else at the top.
    let straight = runs(&twice);
    let whole = |run: &&Run| (1..count).contains(&run.from);
    let first = straight.iter().find(whole).or(straight.first());
    let (start, way) = first.map_or_else(
        || {
            let top = (0..count)
                .min_by(|a, b| points[*a].y.total_cmp(&points[*b].y))
                .unwrap_or(0);
            let next = twice[top + 1] - twice[top + count - 1];
            (top, Point::new(next.x.signum(), 0.0))
        },
        |run| (run.from, run.way),
    );
    let turned: Vec<Point> = (0..=count)
        .map(|step| twice[(start + step) % count])
        .collect();
    let pieces = between(&turned, &runs(&turned), Some(way), Some(way), within);
    Outline {
        // A straight part puts its ends on its own line.
        start: pieces.last().map_or(turned[0], Piece::end),
        pieces,
    }
}

/// The lines and curves along points without a corner between them, of which
/// some parts are straight. The ways in and out are those of the points, if
/// nobody says otherwise.
pub(super) fn between(
    points: &[Point],
    straight: &[Run],
    way_in: Option<Point>,
    way_out: Option<Point>,
    within: f64,
) -> Vec<Piece> {
    let last = points.len() - 1;
    let mut pieces = Vec::new();
    let mut from = (0, points[0], way_in);
    let is_loop = points[0].away(points[last]) < 1e-9;
    let home = straight
        .first()
        .filter(|run| is_loop && run.from == 0)
        .map(|run| run.start);
    for run in straight {
        if run.from > from.0 {
            let mut way = points[from.0..=run.from].to_vec();
            way[0] = from.1;
            way[run.from - from.0] = run.start;
            curves(&way, from.2, Some(run.way), within, &mut pieces);
        }
        pieces.push(Piece::Line(run.end));
        from = (run.to, run.end, Some(run.way));
    }
    if from.0 < last {
        let mut way = points[from.0..].to_vec();
        way[0] = from.1;
        if let (Some(home), Some(end)) = (home, way.last_mut()) {
            *end = home;
        }
        curves(&way, from.2, way_out, within, &mut pieces);
    }
    pieces
}

/// A curve, the points it goes along and its ways in and out.
#[derive(Clone, Copy)]
struct Part {
    from: usize,
    to: usize,
    way_in: Point,
    way_out: Point,
    curve: [Point; 4],
}

/// The curves along points, with one wherever the way turns back.
fn curves(
    points: &[Point],
    way_in: Option<Point>,
    way_out: Option<Point>,
    within: f64,
    pieces: &mut Vec<Piece>,
) {
    let last = points.len() - 1;
    let way_in = way_in.unwrap_or_else(|| way_at(points, 0));
    let way_out = way_out.unwrap_or_else(|| way_at(points, last));
    let mut stops = vec![(0, way_in)];
    stops.extend(outermost(points));
    stops.push((last, way_out));
    let mut parts = Vec::new();
    for pair in stops.windows(2) {
        let ((from, way_in), (to, way_out)) = (pair[0], pair[1]);
        split(points, (from, way_in), (to, way_out), within, &mut parts);
    }
    join(points, &mut parts, within);
    for part in parts {
        let [from, a, b, to] = part.curve;
        let string = to - from;
        let is_flat = [a, b].iter().all(|arm| {
            string.cross(*arm - from).abs() < 0.08 * string.length()
                && (0.0..=string.dot(string)).contains(&string.dot(*arm - from))
        });
        pieces.push(if is_flat {
            Piece::Line(to)
        } else {
            Piece::Curve(a, b, to)
        });
    }
}

/// Where a way turns back to the left, right, top or bottom, and how it goes
/// there: level or upright.
fn outermost(points: &[Point]) -> Vec<(usize, Point)> {
    let mut stops: Vec<(usize, Point)> = Vec::new();
    for is_across in [true, false] {
        let value = |place: usize| {
            if is_across {
                points[place].x
            } else {
                points[place].y
            }
        };
        let (mut least, mut most) = (0, 0);
        // Whether it was going up before: not known at first.
        let mut is_rising = None;
        for place in 1..points.len() {
            if value(place) > value(most) {
                most = place;
            }
            if value(place) < value(least) {
                least = place;
            }
            let turned = if is_rising != Some(false) && value(most) - value(place) > BACK {
                Some((most, false))
            } else if is_rising != Some(true) && value(place) - value(least) > BACK {
                Some((least, true))
            } else {
                None
            };
            if let Some((at, rising)) = turned {
                if is_rising.is_some() {
                    let next = points[(at + 1).min(points.len() - 1)] - points[at.max(1) - 1];
                    let way = if is_across {
                        Point::new(0.0, next.y.signum())
                    } else {
                        Point::new(next.x.signum(), 0.0)
                    };
                    stops.push((at, way));
                }
                is_rising = Some(rising);
                (least, most) = (place, place);
            }
        }
    }
    stops.sort_by_key(|(at, _)| *at);
    // Two that are next to each other would leave no room for a curve.
    let last = points.len() - 1;
    let mut kept: Vec<(usize, Point)> = Vec::new();
    for stop in stops {
        let is_free = kept.last().map_or(stop.0, |(at, _)| stop.0 - at) >= 4;
        if is_free && last - stop.0 >= 4 {
            kept.push(stop);
        }
    }
    kept
}

/// Which way a line of points goes at one of them.
fn way_at(points: &[Point], at: usize) -> Point {
    let last = points.len() - 1;
    let here = points[at];
    let (from, to) = (at.saturating_sub(5), (at + 5).min(last));
    if at > 0 && at < last {
        // A parabola through here, whose slope is that of the line of points.
        let reach = (at - from).min(to - at);
        return (points[at + reach] - points[at - reach]).unit();
    }
    // At an end, the bend of the points shows how it goes on.
    let (far, sign) = if at == 0 {
        (points[to], 1.0)
    } else {
        (points[from], -1.0)
    };
    let along = (far - here).unit();
    let (mut a, mut b, mut c, mut d, mut e) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for point in &points[from..=to] {
        let off = *point - here;
        let (x, y) = (along.dot(off), along.cross(off));
        a += x * x;
        b += x * x * x;
        c += x.powi(4);
        d += x * y;
        e += x * x * y;
    }
    let whole = a * c - b * b;
    let slope = if to - from < 4 || whole.abs() < 1e-9 {
        0.0
    } else {
        ((d * c - e * b) / whole).clamp(-1.0, 1.0)
    };
    let across = Point::new(-along.y, along.x);
    ((along + across * slope) * sign).unit()
}

/// Fits one curve, or two where one isn't close enough.
fn split(
    points: &[Point],
    (from, way_in): (usize, Point),
    (to, way_out): (usize, Point),
    within: f64,
    parts: &mut Vec<Part>,
) {
    let part = &points[from..=to];
    let (curve, off, worst) = one(part, way_in, way_out, within);
    if off <= within || part.len() < 6 {
        parts.push(Part {
            from,
            to,
            way_in,
            way_out,
            curve,
        });
        return;
    }
    let at = from + worst.clamp(2, part.len() - 3);
    let way = way_at(points, at);
    split(points, (from, way_in), (at, way), within, parts);
    split(points, (at, way), (to, way_out), within, parts);
}

/// Makes one curve of two neighbours wherever that is close enough.
fn join(points: &[Point], parts: &mut Vec<Part>, within: f64) {
    let mut place = 0;
    while place + 1 < parts.len() {
        let (first, second) = (parts[place], parts[place + 1]);
        let (from, to) = (first.from, second.to);
        let part = &points[from..=to];
        let (curve, off, _) = one(part, first.way_in, second.way_out, within);
        // More than a quarter of a circle is too much for one curve.
        let long: f64 = part.windows(2).map(|pair| pair[0].away(pair[1])).sum();
        let is_open = points[from].away(points[to]) > 0.87 * long;
        if off <= within && is_open {
            parts[place] = Part {
                from,
                to,
                way_in: first.way_in,
                way_out: second.way_out,
                curve,
            };
            parts.remove(place + 1);
            place = place.saturating_sub(1);
        } else {
            place += 1;
        }
    }
}

/// The curve along points that is closest to them, how far it is off at
/// worst, and where.
fn one(points: &[Point], way_in: Point, way_out: Point, within: f64) -> ([Point; 4], f64, usize) {
    let mut times = Vec::with_capacity(points.len());
    let mut length = 0.0;
    times.push(0.0);
    for pair in points.windows(2) {
        length += pair[0].away(pair[1]);
        times.push(length);
    }
    for time in &mut times {
        *time /= length.max(1e-9);
    }
    let mut curve = close(points, &times, length, way_in, way_out);
    let (mut off, mut worst) = farthest(points, &times, &curve);
    for _ in 0..6 {
        if off <= within * 0.7 || off > within * 6.0 {
            break;
        }
        for (time, point) in times.iter_mut().zip(points) {
            *time = nearer(&curve, *point, *time);
        }
        let next = close(points, &times, length, way_in, way_out);
        let (next_off, next_worst) = farthest(points, &times, &next);
        if next_off >= off * 0.98 {
            break;
        }
        (curve, off, worst) = (next, next_off, next_worst);
    }
    (curve, off, worst)
}

/// The curve with the least squares, for points at some times on a way of
/// some length.
fn close(
    points: &[Point],
    times: &[f64],
    length: f64,
    way_in: Point,
    way_out: Point,
) -> [Point; 4] {
    let (from, to) = (points[0], points[points.len() - 1]);
    let back = way_out * -1.0;
    let (mut aa, mut ab, mut bb, mut ax, mut bx) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (point, time) in points.iter().zip(times) {
        let [b0, b1, b2, b3] = weights(*time);
        let (a, b) = (way_in * b1, back * b2);
        let rest = *point - (from * (b0 + b1) + to * (b2 + b3));
        aa += a.dot(a);
        ab += a.dot(b);
        bb += b.dot(b);
        ax += a.dot(rest);
        bx += b.dot(rest);
    }
    let whole = aa * bb - ab * ab;
    let string = from.away(to);
    let (mut first, mut second) = if whole.abs() < 1e-12 {
        (0.0, 0.0)
    } else {
        ((ax * bb - bx * ab) / whole, (aa * bx - ab * ax) / whole)
    };
    // An arm that points back, or is longer than the way, makes a loop.
    let arms = 0.02 * string..=length;
    if !arms.contains(&first) || !arms.contains(&second) {
        (first, second) = (string / 3.0, string / 3.0);
    }
    [from, from + way_in * first, to + back * second, to]
}

fn weights(time: f64) -> [f64; 4] {
    let rest = 1.0 - time;
    [
        rest * rest * rest,
        3.0 * time * rest * rest,
        3.0 * time * time * rest,
        time * time * time,
    ]
}

/// Where a curve is at a time.
pub(super) fn on(curve: &[Point; 4], time: f64) -> Point {
    let [b0, b1, b2, b3] = weights(time);
    curve[0] * b0 + curve[1] * b1 + curve[2] * b2 + curve[3] * b3
}

fn farthest(points: &[Point], times: &[f64], curve: &[Point; 4]) -> (f64, usize) {
    let mut most = (0.0, points.len() / 2);
    for (place, (point, time)) in points.iter().zip(times).enumerate() {
        let off = point.away(on(curve, *time));
        if off > most.0 {
            most = (off, place);
        }
    }
    most
}

/// A time at which a curve is closer to a point.
fn nearer(curve: &[Point; 4], point: Point, time: f64) -> f64 {
    let rest = 1.0 - time;
    let [a, b, c] = [
        (curve[1] - curve[0]) * 3.0,
        (curve[2] - curve[1]) * 3.0,
        (curve[3] - curve[2]) * 3.0,
    ];
    let speed = a * (rest * rest) + b * (2.0 * rest * time) + c * (time * time);
    let change = (b - a) * (2.0 * rest) + (c - b) * (2.0 * time);
    let off = on(curve, time) - point;
    let slope = speed.dot(speed) + off.dot(change);
    if slope.abs() < 1e-9 {
        time
    } else {
        (time - off.dot(speed) / slope).clamp(0.0, 1.0)
    }
}
