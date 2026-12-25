//
//  Zoba
//  cuts.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What hides parts of an element: clips, which have an edge, and masks, which
//! can let some of it through.

use serde_json::json;
use zoba_doc::{
    Rect,
    css::{self, Along},
};

use super::{
    Lens, Maker,
    corners::ROUND,
    paint::{self, Ground, wide},
};
use crate::{
    piece::{Flow, Hint, NEAR, Name, Piece, Side, What, number, paints},
    tree::Element,
};

/// What a clip leaves of a box.
#[derive(Clone, Debug, PartialEq)]
enum Cut {
    /// All of it.
    Nothing,
    /// Nothing of it.
    All,
    /// What is in this box, whose corners may be round.
    Box(Rect, [f64; 4]),
    /// What is in this outline. The points count from the box's own corner.
    Outline { path: String, is_even: bool },
    /// Something that isn't known.
    Odd,
}

/// Four values from as many as CSS leaves of them.
pub(super) fn four<T: Copy>(own: &[T]) -> Option<[T; 4]> {
    Some(match *own {
        [all] => [all; 4],
        [down, across] => [down, across, down, across],
        [top, across, bottom] => [top, across, bottom, across],
        [top, right, bottom, left] => [top, right, bottom, left],
        _ => return None,
    })
}

fn all_along(text: &str) -> Option<Vec<Along>> {
    css::split(text, ' ').into_iter().map(Along::read).collect()
}

/// The point after `at`, or the middle of the box.
fn middle(text: Option<&str>, own: &Rect) -> Option<(f64, f64)> {
    let Some(text) = text else {
        return Some((own.w / 2.0, own.h / 2.0));
    };
    match all_along(text)?.as_slice() {
        [x, y] => Some((x.pixels(own.w), y.pixels(own.h))),
        _ => None,
    }
}

/// What `clip-path: inset(…)` leaves.
fn inset(inside: &str, own: &Rect) -> Option<Cut> {
    let (sides, corners) = inside
        .split_once("round")
        .map_or((inside, None), |(sides, corners)| (sides, Some(corners)));
    let [top, right, bottom, left] = four(&all_along(sides)?)?;
    let rect = Rect::new(
        own.x + left.pixels(own.w),
        own.y + top.pixels(own.h),
        own.w - left.pixels(own.w) - right.pixels(own.w),
        own.h - top.pixels(own.h) - bottom.pixels(own.h),
    );
    let mut radius = [0.0; 4];
    if let Some(corners) = corners {
        let across = corners.split('/').next().unwrap_or_default();
        radius = four(&all_along(across)?)?.map(|own| own.pixels(rect.w));
    }
    Some(left_of(rect, radius, own))
}

/// What a box that hides everything outside of it leaves of another.
fn left_of(rect: Rect, radius: [f64; 4], own: &Rect) -> Cut {
    let both = |from: f64, to: f64| to - from;
    let seen_w = both(rect.x.max(own.x), rect.right().min(own.right()));
    let seen_h = both(rect.y.max(own.y), rect.bottom().min(own.bottom()));
    if rect.w < 0.5 || rect.h < 0.5 || seen_w < 0.5 || seen_h < 0.5 {
        return Cut::All;
    }
    Cut::Box(rect, radius)
}

/// What `clip-path: circle(…)` leaves.
fn circle(inside: &str, own: &Rect) -> Option<Cut> {
    let (size, at) = match inside.split_once("at ") {
        Some((size, at)) => (size.trim(), Some(at)),
        None => (inside.trim(), None),
    };
    let (x, y) = middle(at, own)?;
    let sides = [x, own.w - x, y, own.h - y].map(f64::abs);
    let radius = match size {
        "" | "closest-side" => sides.into_iter().fold(f64::MAX, f64::min),
        "farthest-side" => sides.into_iter().fold(0.0, f64::max),
        size => Along::read(size)?.pixels(own.w.hypot(own.h) / std::f64::consts::SQRT_2),
    };
    // One that holds all four corners hides nothing.
    let farthest = x.max(own.w - x).hypot(y.max(own.h - y));
    if farthest <= radius + NEAR {
        return Some(Cut::Nothing);
    }
    let rect = Rect::new(
        own.x + x - radius,
        own.y + y - radius,
        radius * 2.0,
        radius * 2.0,
    );
    Some(left_of(rect, [ROUND; 4], own))
}

/// What `clip-path: ellipse(…)` leaves.
fn ellipse(inside: &str, own: &Rect) -> Option<Cut> {
    let (size, at) = match inside.split_once("at ") {
        Some((size, at)) => (size.trim(), Some(at)),
        None => (inside.trim(), None),
    };
    let (x, y) = middle(at, own)?;
    let sides = css::split(size, ' ');
    let side = |at: usize, place: f64, whole: f64| match sides.get(at).copied() {
        None | Some("closest-side") => Some(place.min(whole - place).abs()),
        Some("farthest-side") => Some(place.max(whole - place)),
        Some(own) => Along::read(own).map(|own| own.pixels(whole)),
    };
    let (rx, ry) = (side(0, x, own.w)?, side(1, y, own.h)?);
    if rx < 0.25 || ry < 0.25 {
        return Some(Cut::All);
    }
    let (far_x, far_y) = (x.max(own.w - x) / rx, y.max(own.h - y) / ry);
    if far_x.hypot(far_y) <= 1.0 {
        return Some(Cut::Nothing);
    }
    let path = format!(
        "M{} {y}A{rx} {ry} 0 1 1 {} {y}A{rx} {ry} 0 1 1 {} {y}Z",
        x - rx,
        x + rx,
        x - rx
    );
    Some(Cut::Outline {
        path,
        is_even: false,
    })
}

/// What `clip-path: polygon(…)` leaves.
fn polygon(inside: &str, own: &Rect) -> Option<Cut> {
    let mut parts = css::split(inside, ',');
    let rule = parts
        .first()
        .copied()
        .filter(|own| matches!(*own, "evenodd" | "nonzero"));
    if rule.is_some() {
        parts.remove(0);
    }
    let point = |text: &&str| match all_along(text)?.as_slice() {
        [x, y] => Some((x.pixels(own.w), y.pixels(own.h))),
        _ => None,
    };
    let points: Vec<(f64, f64)> = parts.iter().map(point).collect::<Option<_>>()?;
    let bounds = |pick: fn(&(f64, f64)) -> f64| {
        let all = points.iter().map(pick);
        all.fold((f64::MAX, f64::MIN), |(least, most), own| {
            (least.min(own), most.max(own))
        })
    };
    let ((left, right), (top, bottom)) = (bounds(|own| own.0), bounds(|own| own.1));
    if points.len() < 3 || right - left < 0.5 || bottom - top < 0.5 {
        return Some(Cut::All);
    }
    // Most of them are boxes, on their way to being something else.
    let near = |a: f64, b: f64| (a - b).abs() <= 0.25;
    let is_corner = |(x, y): &(f64, f64)| {
        (near(*x, left) || near(*x, right)) && (near(*y, top) || near(*y, bottom))
    };
    let area = |own: &[(f64, f64)]| {
        let next = own.iter().skip(1).chain(own.first());
        let all: f64 = own
            .iter()
            .zip(next)
            .map(|(a, b)| a.0 * b.1 - b.0 * a.1)
            .sum();
        (all / 2.0).abs()
    };
    let whole = (right - left) * (bottom - top);
    if points.iter().all(is_corner) && (area(&points) - whole).abs() < whole * 0.01 {
        let rect = Rect::new(own.x + left, own.y + top, right - left, bottom - top);
        return Some(left_of(rect, [0.0; 4], own));
    }
    let mut path = String::new();
    for (at, (x, y)) in points.iter().enumerate() {
        use std::fmt::Write as _;
        let _ = write!(path, "{}{x} {y}", if at == 0 { 'M' } else { 'L' });
    }
    path.push('Z');
    Some(Cut::Outline {
        path,
        is_even: rule == Some("evenodd"),
    })
}

/// What a clip leaves of a box.
fn cut(text: &str, own: &Rect) -> Cut {
    let text = text.trim();
    if matches!(text, "" | "none") {
        return Cut::Nothing;
    }
    let Some((name, rest)) = text.split_once('(') else {
        return Cut::Nothing;
    };
    let Some(end) = rest.rfind(')') else {
        return Cut::Odd;
    };
    let inside = rest[..end].trim();
    let found = match name {
        "inset" => inset(inside, own),
        "circle" => circle(inside, own),
        "ellipse" => ellipse(inside, own),
        "polygon" => polygon(inside, own),
        "path" => {
            let is_even = inside.starts_with("evenodd");
            let path = inside.split(['"', '\'']).nth(1);
            path.map(|path| Cut::Outline {
                path: path.to_owned(),
                is_even,
            })
        }
        _ => None,
    };
    found.unwrap_or(Cut::Odd)
}

/// A piece in a box as large as it is, which stands where it stood.
fn wrapped(mut own: Piece) -> Piece {
    let hint = Hint {
        flow: Flow::Block,
        padding: [0.0; 4],
        ..own.hint.clone()
    };
    let mut outer = Piece {
        rect: own.rect,
        name: own.name.clone(),
        paint: own.paint,
        is_free: std::mem::take(&mut own.is_free),
        hint,
        ..Piece::default()
    };
    // How it blends with what is behind it has to be said on the outside.
    if let Some(blend) = own.keys.shift_remove("blend") {
        outer.set("blend", blend);
    }
    own.hint = Hint {
        w: Side::Fill,
        h: Side::Fill,
        ends: (false, false),
        grows: 0.0,
        span: (0, 0),
        ..own.hint
    };
    outer.what = What::Holds(vec![own]);
    outer
}

/// How wide the edge of an element is, when its masks leave nothing else of
/// it: one shows all of it, and another takes away what is inside its padding.
/// That is how borders get colours that change.
fn edge(own: &Element) -> Option<[f64; 4]> {
    let style = &own.style;
    let is_left = |own: &str| own.starts_with("exclude") || own.starts_with("subtract");
    if !is_left(style.get("mask-composite")) {
        return None;
    }
    let images = css::split(style.get("mask-image"), ',');
    let clips = css::split(style.get("mask-clip"), ',');
    let [first, second] = images.as_slice() else {
        return None;
    };
    if !is_solid(first) || !is_solid(second) {
        return None;
    }
    let (border, padding) = (style.borders(), style.padding());
    let inside = |at: usize| match clips.get(at % clips.len().max(1)).copied() {
        Some("content-box") => std::array::from_fn(|side| border[side] + padding[side]),
        Some("padding-box") => border,
        _ => [0.0; 4],
    };
    let (one, other) = (inside(0), inside(1));
    let is_whole = |own: &[f64; 4]| own.iter().all(|own| *own == 0.0);
    let widths = if is_whole(&one) { other } else { one };
    let is_edge = is_whole(&one) != is_whole(&other);
    is_edge.then_some(widths)
}

/// Whether a mask hides nothing where it is.
fn is_solid(image: &str) -> bool {
    let is_full = |stop: &serde_json::Value| {
        let color = stop[0]
            .as_str()
            .and_then(|own| own.parse::<zoba_file::Color>().ok());
        color.is_some_and(|own| own.a == 255)
    };
    let gradient = css::gradient(image, (100.0, 100.0));
    let stops = gradient.as_ref().and_then(|own| own["stops"].as_array());
    stops.is_some_and(|own| own.iter().all(is_full))
}

/// A piece of which only the edge is seen: what it was filled with is its
/// border.
fn ringed(mut own: Piece, widths: [f64; 4]) -> Piece {
    let Some(fill) = own.keys.shift_remove("fill") else {
        return own;
    };
    own.set("stroke", json!({"paint": fill, "width": wide(widths)}));
    own.what = What::Box;
    own
}

/// Whether a piece can hide what sticks out of it by itself, and look the same:
/// with round corners, or with another box when that `is_other`.
fn is_plain(own: &Piece, is_other: bool) -> bool {
    let is_color = |own: &serde_json::Value| own.is_string();
    let is_kind = match own.what {
        What::Box | What::Holds(_) => true,
        What::Layer => !is_other && own.keys.get("type").is_some_and(|own| own == "rect"),
        What::Text(_) => false,
    };
    let is_fill = !is_other || own.keys.get("fill").is_none_or(is_color);
    is_kind && is_fill && !own.keys.contains_key("stroke")
}

impl Maker<'_> {
    /// A piece without what the clip and the masks of its element hide. None
    /// when that is all of it. One that `is_turned` keeps its box, because it
    /// turns about the middle of that.
    pub(super) fn cut(
        &mut self,
        own: &Element,
        lens: Lens,
        mut piece: Piece,
        is_turned: bool,
    ) -> Option<Piece> {
        if let Some(widths) = edge(own) {
            piece = ringed(piece, widths.map(|own| own * lens.scale));
        }
        let mut masks = Vec::new();
        match cut(own.style.get("clip-path"), &own.rect) {
            Cut::Nothing => {}
            Cut::All => return None,
            Cut::Box(rect, radius) => {
                piece = held(
                    piece,
                    lens.rect(&rect),
                    radius.map(|own| own * lens.scale),
                    is_turned,
                );
            }
            Cut::Outline { path, is_even } => {
                let bounds = self.studio.outline(&path);
                let bounds = bounds.filter(|own| own.w >= 0.5 && own.h >= 0.5)?;
                let mut mask = Piece {
                    rect: lens.rect(&bounds.moved(own.rect.x, own.rect.y)),
                    ..Piece::default()
                };
                mask.set("type", "path");
                mask.set("d", path);
                if is_even {
                    mask.set("rule", "evenodd");
                }
                mask.set("fill", "#000000");
                masks.push(mask);
            }
            Cut::Odd => self.note("a clip that no layer has"),
        }
        masks.extend(self.masks(own, lens)?);
        if masks.is_empty() {
            return Some(piece);
        }
        if !(piece.is_bare() && matches!(piece.what, What::Holds(_))) {
            piece = wrapped(piece);
        }
        if let What::Holds(kids) = &mut piece.what {
            for (at, mut mask) in masks.into_iter().enumerate() {
                mask.what = What::Layer;
                mask.name = Name::new("Mask", 90);
                mask.is_free = true;
                // Before everything that it hides something of.
                mask.paint = i64::MIN / 2;
                mask.hint.w = Side::Is;
                mask.hint.h = Side::Is;
                mask.set("mask", true);
                kids.insert(at, mask);
            }
        }
        Some(piece)
    }

    /// The masks of an element. Only what all of them show is left. None when
    /// that is nothing.
    fn masks(&mut self, own: &Element, lens: Lens) -> Option<Vec<Piece>> {
        let mut style = |name: &str| own.style.get(name).to_owned();
        if matches!(own.style.get("mask-image"), "" | "none") || edge(own).is_some() {
            return Some(Vec::new());
        }
        let sheets = [
            "mask-image",
            "mask-size",
            "mask-position",
            "mask-repeat",
            "mask-origin",
        ];
        let sheets = sheets.map(&mut style);
        let is_all = own.style.get("mask-composite").starts_with("intersect");
        let images = css::split(&sheets[0], ',');
        let count = images.len();
        // Those that add up are one, and of the others each hides for itself.
        let groups: Vec<Vec<usize>> = if is_all {
            (0..count).map(|at| vec![at]).collect()
        } else {
            vec![(0..count).rev().collect()]
        };
        let mut masks = Vec::new();
        // A picture that didn't come counts for nothing beside other masks, and
        // hides everything where it is the only one.
        let mut is_hidden = false;
        let mut is_unknown = false;
        for group in groups {
            let mut ground = Ground::default();
            for at in &group {
                self.layer_of(own, &sheets, *at, lens, &mut ground);
            }
            let mut mask = Piece {
                rect: lens.rect(&own.rect),
                ..Piece::default()
            };
            match (ground.fills.len(), ground.parts.len()) {
                (0, 0) => {
                    let mut images = group.iter().map(|at| images[*at]);
                    // This is there, but nothing of it lets one look through.
                    if images.clone().any(|own| own.contains("gradient(")) {
                        return None;
                    }
                    is_hidden |= images.clone().any(|own| paint::address(own).is_some());
                    is_unknown |= images.any(|own| own != "none" && paint::address(own).is_none());
                    continue;
                }
                (0, 1) => mask = ground.parts.remove(0),
                (_, 0) => mask.set("fill", paints(ground.fills)),
                _ => {
                    self.note("a mask of several parts");
                    continue;
                }
            }
            mask.set("type", "rect");
            masks.push(mask);
        }
        let is_all_gone = masks.is_empty() && is_hidden && !is_unknown;
        (!is_all_gone).then_some(masks)
    }
}

/// A piece of which only what is in a box is seen.
fn held(mut own: Piece, rect: Rect, radius: [f64; 4], is_turned: bool) -> Piece {
    let half = rect.w.min(rect.h) / 2.0;
    let corners = radius.map(|own| {
        if own >= half - 0.01 && own > 0.0 {
            ROUND
        } else {
            own
        }
    });
    let is_one = corners.iter().all(|own| (own - corners[0]).abs() < 0.05);
    let radius = if corners.iter().all(|own| *own < 0.05) {
        None
    } else if is_one {
        Some(number(corners[0]))
    } else {
        Some(json!(corners.map(|own| number(own.min(half)))))
    };
    let is_same = crate::piece::same(&rect, &own.rect);
    // Shadows would be outside.
    own.keys.shift_remove("effects");
    if is_plain(&own, !is_same) && (is_same || (own.is_free && !is_turned)) {
        own.rect = rect;
        own.clips = !matches!(own.what, What::Layer);
        match radius {
            Some(radius) => own.set("radius", radius),
            None if !is_same => drop(own.keys.shift_remove("radius")),
            None => {}
        }
        if matches!(own.what, What::Holds(_)) {
            own.hint.padding = [0.0; 4];
        }
        return own;
    }
    let mut outer = wrapped(own);
    if is_same {
        outer.clips = true;
        outer
            .keys
            .extend(radius.map(|own| ("radius".to_owned(), own)));
        return outer;
    }
    let What::Holds(mut kids) = std::mem::take(&mut outer.what) else {
        return outer;
    };
    for kid in &mut kids {
        kid.is_free = true;
        (kid.hint.w, kid.hint.h) = (Side::Is, Side::Is);
    }
    let mut inner = Piece {
        rect,
        name: Name::new("Clip", 1),
        paint: outer.paint,
        is_free: true,
        clips: true,
        hint: Hint {
            w: Side::Is,
            h: Side::Is,
            ..Hint::default()
        },
        what: What::Holds(kids),
        ..Piece::default()
    };
    inner
        .keys
        .extend(radius.map(|own| ("radius".to_owned(), own)));
    if outer.is_free && !is_turned {
        // One that stands anywhere can stand where it is seen.
        inner.name = outer.name;
        inner.keys.extend(outer.keys);
        return inner;
    }
    outer.what = What::Holds(vec![inner]);
    outer
}

#[cfg(test)]
#[path = "cuts_tests.rs"]
mod tests;
