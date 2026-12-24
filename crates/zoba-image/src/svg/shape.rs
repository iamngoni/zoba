//
//  Zoba
//  shape.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Finds out which shape an outline is.

use std::fmt::Write as _;

use resvg::{
    tiny_skia::{Path, PathSegment, Point, Rect, Transform},
    usvg::{Fill, FillRule, Group, Node},
};
use serde_json::{Value as Json, json};

use super::{number, small, tidy};

/// How far an outline may be off a shape that has a name, in parts of its
/// shorter side, and at least and at most in units.
const OFF: (f32, f32, f32) = (0.001, 0.01, 0.1);

/// Into how many parts a side is cut to look at it.
const PARTS: u8 = 8;

/// With so many dashes around a shape, nobody sees where the first one is.
pub(super) const MANY: f32 = 10.0;

/// An outline as a layer that has no paint yet.
pub(super) struct Shape {
    pub(super) layer: Json,
    /// How the outline gets into the layer, before the layer is turned.
    pub(super) to: Transform,
    /// The layer's box, before it is turned.
    pub(super) bounds: Rect,
}

/// An outline that is simpler than a path.
#[derive(Clone, Copy)]
enum Named {
    /// A rectangle whose corners may be round.
    Rect(f32),
    Ellipse,
}

impl Shape {
    /// None when there is nothing to see. The dashes of a border show where
    /// an outline starts.
    pub(super) fn of(outline: &Path, to: Transform, dashes: Option<&[f32]>) -> Option<Self> {
        let moved = outline.clone().transform(to)?;
        let bounds = moved.compute_tight_bounds()?;
        let own = |layer| Self { layer, to, bounds };
        let any = || own(drawn(&moved, bounds));
        let way = Way::of(to, outline.compute_tight_bounds()?);
        let turned = |way: &Way| Self::turned(outline, way);
        let has_few = |dashes: &[f32]| {
            // Zoba places many dashes so that they meet at every corner.
            let whole: f32 = dashes.iter().sum();
            length(outline) < MANY * whole
        };
        if dashes.is_some_and(has_few) {
            let way = way.filter(|way| way.flips.is_none() && is_ring(outline));
            return Some(way.as_ref().and_then(turned).unwrap_or_else(any));
        }
        let level = named(&moved, bounds).map(|named| own(layer(named, bounds)));
        let any_way = || way.as_ref().and_then(turned);
        Some(level.or_else(any_way).unwrap_or_else(any))
    }

    /// A rectangle or an ellipse that isn't level.
    fn turned(outline: &Path, way: &Way) -> Option<Self> {
        let level = outline.clone().transform(way.level)?;
        let bounds = level.compute_tight_bounds()?;
        // It looks the same from both sides.
        let mut layer = layer(named(&level, bounds)?, bounds);
        if way.turn != 0.0 {
            layer["rotate"] = number(way.turn);
        }
        let (x, y) = (
            2.0 * bounds.left() + bounds.width(),
            2.0 * bounds.top() + bounds.height(),
        );
        let flip = match way.flips {
            Some("x") => Transform::from_row(-1.0, 0.0, 0.0, 1.0, x, 0.0),
            Some(_) => Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, y),
            None => Transform::identity(),
        };
        Some(Self {
            layer,
            to: way.level.post_concat(flip),
            bounds,
        })
    }

    /// Where the outline goes round twice there is a hole.
    pub(super) fn even_odd(&mut self) {
        if self.layer["type"] == "path" {
            self.layer["rule"] = json!("evenodd");
        }
    }
}

/// All shapes in a group that has nothing else in it.
pub(super) fn all(group: &Group, to: Transform, found: &mut Vec<Json>) -> Option<()> {
    let is_plain = group.clip_path().is_none()
        && group.mask().is_none()
        && group.filters().is_empty()
        && group.opacity().get() >= 1.0;
    if !is_plain {
        return None;
    }
    for node in group.children() {
        match node {
            Node::Group(group) => all(group, to.pre_concat(group.transform()), found)?,
            Node::Path(path) if path.is_visible() => {
                let Some(mut shape) = Shape::of(path.data(), to, None) else {
                    continue;
                };
                if path.fill().map(Fill::rule) == Some(FillRule::EvenOdd) {
                    shape.even_odd();
                }
                found.push(shape.layer);
            }
            Node::Path(_) => {}
            Node::Image(_) | Node::Text(_) => return None,
        }
    }
    Some(())
}

/// The box of a layer that is solid all the way into its corners.
pub(super) fn plain_box(layer: &Json) -> Option<Rect> {
    let is_solid = layer["fill"]
        .as_str()
        .map_or(layer["fill"].is_null(), |fill| fill.len() == 7);
    let has_more = ["radius", "rotate", "stroke", "opacity", "blend", "effects"]
        .iter()
        .any(|key| !layer[key].is_null());
    if layer["type"] != "rect" || !is_solid || has_more {
        return None;
    }
    let side = |key: &str| layer[key].as_f64().map(small);
    Rect::from_xywh(side("x")?, side("y")?, side("w")?, side("h")?)
}

/// How a box is moved, as layers have it: moved and scaled, then flipped and
/// turned about its middle.
pub(super) struct Way {
    pub(super) level: Transform,
    /// In degrees, the way a clock goes.
    pub(super) turn: f32,
    /// The side it is flipped to.
    pub(super) flips: Option<&'static str>,
}

impl Way {
    /// None when the box is a box no more.
    pub(super) fn of(to: Transform, place: Rect) -> Option<Self> {
        let (wide, high) = scales(to);
        let is_square = (to.sx * to.kx + to.ky * to.sy).abs() < 0.001 * wide * high;
        if !is_square {
            return None;
        }
        let mut flips = (to.sx * to.sy < to.kx * to.ky).then_some("x");
        let side = if flips.is_some() { -1.0 } else { 1.0 };
        let mut turn = (side * to.ky).atan2(side * to.sx).to_degrees();
        // From left to right and half a turn is upside down.
        if flips.is_some() && turn.abs() > 90.0 {
            turn -= 180.0_f32.copysign(turn);
            flips = Some("y");
        }
        let x = place.left() + place.width() / 2.0;
        let y = place.top() + place.height() / 2.0;
        let mut middle = Point::from_xy(x, y);
        to.map_point(&mut middle);
        let (left, top) = (middle.x - wide * x, middle.y - high * y);
        Some(Self {
            level: Transform::from_row(wide, 0.0, 0.0, high, left, top),
            turn: if turn.abs() < 0.001 { 0.0 } else { turn },
            flips,
        })
    }
}

/// How much larger things get across and down.
pub(super) fn scales(to: Transform) -> (f32, f32) {
    (to.sx.hypot(to.ky), to.kx.hypot(to.sy))
}

/// How much larger everything gets. None when it isn't the same all ways.
pub(super) fn even(to: Transform) -> Option<f32> {
    let (wide, high) = scales(to);
    let is_even = (wide - high).abs() < 0.001 * wide
        && (to.sx * to.kx + to.ky * to.sy).abs() < 0.001 * wide * high;
    is_even.then_some(wide)
}

fn layer(named: Named, bounds: Rect) -> Json {
    let mut layer = json!({
        "type": "ellipse",
        "x": number(bounds.x()),
        "y": number(bounds.y()),
        "w": number(bounds.width()),
        "h": number(bounds.height()),
    });
    if let Named::Rect(radius) = named {
        layer["type"] = json!("rect");
        if radius > 0.0 {
            layer["radius"] = number(radius);
        }
    }
    layer
}

/// An outline that is a rectangle or an ellipse.
fn named(outline: &Path, bounds: Rect) -> Option<Named> {
    let (width, height) = (bounds.width(), bounds.height());
    let points = once_around(outline)?;
    // One that goes there and back isn't one.
    if width <= 0.0 || height <= 0.0 || !(0.98..1.02).contains(&turns(&points, bounds)) {
        return None;
    }
    let off = (OFF.0 * width.min(height)).clamp(OFF.1, OFF.2);
    // Where the top side starts, its corner ends.
    let top = points
        .iter()
        .filter(|point| point.y - bounds.top() < off / 10.0);
    let start = top.map(|point| point.x).fold(f32::INFINITY, f32::min);
    let radius = (start - bounds.left()).min(width.min(height) / 2.0);
    let radius = if radius < off { 0.0 } else { radius };
    [Named::Rect(0.0), Named::Ellipse, Named::Rect(radius)]
        .into_iter()
        .find(|named| {
            points
                .iter()
                .all(|point| far(*named, bounds, *point) <= off)
        })
}

/// Points along an outline that is closed and in one piece.
fn once_around(outline: &Path) -> Option<Vec<Point>> {
    let mut points = Vec::new();
    let mut is_closed = false;
    for segment in outline.segments() {
        match segment {
            PathSegment::MoveTo(to) if points.is_empty() => points.push(to),
            PathSegment::MoveTo(_) => return None,
            PathSegment::Close => is_closed = true,
            _ => points.extend(along(*points.last()?, segment)),
        }
    }
    is_closed.then_some(points)
}

/// Whether an outline goes round as an ellipse does: from its right side down.
fn is_ring(outline: &Path) -> bool {
    let (Some(points), Some(bounds)) = (once_around(outline), outline.compute_tight_bounds())
    else {
        return false;
    };
    let starts = points
        .first_chunk::<2>()
        .is_some_and(|[first, next]| first.x > bounds.right() - OFF.1 && next.y > first.y);
    starts && matches!(named(outline, bounds), Some(Named::Ellipse))
}

pub(super) fn is_closed(outline: &Path) -> bool {
    // Zoba also takes a line for closed when it ends where it started.
    if let [first, _, .., last] = outline.points()
        && first.distance(*last) < 0.001
    {
        return true;
    }
    outline
        .segments()
        .any(|segment| segment == PathSegment::Close)
}

/// How long all lines of an outline are together.
pub(super) fn length(outline: &Path) -> f32 {
    let (mut start, mut from) = (Point::zero(), Point::zero());
    let mut all = 0.0;
    for segment in outline.segments() {
        match segment {
            PathSegment::MoveTo(to) => (start, from) = (to, to),
            PathSegment::Close => {
                all += from.distance(start);
                from = start;
            }
            _ => {
                for point in along(from, segment) {
                    all += from.distance(point);
                    from = point;
                }
            }
        }
    }
    all
}

/// Points along a line or a curve that starts somewhere.
fn along(from: Point, segment: PathSegment) -> Vec<Point> {
    let at = |part: f32| match segment {
        PathSegment::MoveTo(to) | PathSegment::LineTo(to) => toward(from, to, part),
        PathSegment::QuadTo(a, to) => {
            let first = toward(from, a, part);
            toward(first, toward(a, to, part), part)
        }
        PathSegment::CubicTo(a, b, to) => {
            let middle = toward(a, b, part);
            let first = toward(toward(from, a, part), middle, part);
            toward(first, toward(middle, toward(b, to, part), part), part)
        }
        PathSegment::Close => from,
    };
    let parts = 1..=PARTS;
    parts
        .map(|part| at(f32::from(part) / f32::from(PARTS)))
        .collect()
}

/// How far a point is from the edge of a shape with a name.
fn far(named: Named, bounds: Rect, point: Point) -> f32 {
    let (wide, high) = (bounds.width() / 2.0, bounds.height() / 2.0);
    let x = (point.x - bounds.left() - wide).abs();
    let y = (point.y - bounds.top() - high).abs();
    match named {
        Named::Rect(radius) => {
            let (x, y) = (x - wide + radius, y - high + radius);
            let outside = x.max(0.0).hypot(y.max(0.0));
            (outside + x.max(y).min(0.0) - radius).abs()
        }
        Named::Ellipse => ((x / wide).hypot(y / high) - 1.0).abs() * wide.min(high),
    }
}

/// How often points go around the middle of a box, either way.
fn turns(points: &[Point], bounds: Rect) -> f32 {
    let middle = Point::from_xy(
        bounds.left() + bounds.width() / 2.0,
        bounds.top() + bounds.height() / 2.0,
    );
    let next = points.iter().cycle().skip(1);
    let angles = points.iter().zip(next).map(|(a, b)| {
        let (a, b) = (*a - middle, *b - middle);
        (a.x * b.y - a.y * b.x).atan2(a.x * b.x + a.y * b.y)
    });
    (angles.sum::<f32>() / std::f32::consts::TAU).abs()
}

fn toward(from: Point, to: Point, part: f32) -> Point {
    Point::from_xy(
        from.x + (to.x - from.x) * part,
        from.y + (to.y - from.y) * part,
    )
}

/// Any outline as a layer. Layers say where an outline starts.
pub(super) fn drawn(outline: &Path, bounds: Rect) -> Json {
    json!({
        "type": "path",
        "x": number(bounds.x()),
        "y": number(bounds.y()),
        "d": data(outline),
    })
}

/// An outline as SVG writes it.
fn data(outline: &Path) -> String {
    let mut data = String::new();
    let mut put = |word: char, points: &[Point]| {
        data.push(word);
        let values = points.iter().flat_map(|point| [point.x, point.y]);
        for (place, value) in values.enumerate() {
            let value = tidy(f64::from(value));
            if place > 0 && value >= 0.0 {
                data.push(' ');
            }
            let _ = write!(data, "{value}");
        }
    };
    for segment in outline.segments() {
        match segment {
            PathSegment::MoveTo(to) => put('M', &[to]),
            PathSegment::LineTo(to) => put('L', &[to]),
            PathSegment::QuadTo(a, to) => put('Q', &[a, to]),
            PathSegment::CubicTo(a, b, to) => put('C', &[a, b, to]),
            PathSegment::Close => put('Z', &[]),
        }
    }
    data
}
