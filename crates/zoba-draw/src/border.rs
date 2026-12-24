//
//  Zoba
//  border.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Draws borders.

use std::borrow::Cow;

use skia_safe::{
    Canvas, ClipOp, Contains, ContourMeasureIter, Paint, PaintCap, PaintJoin, PaintStyle, Path,
    PathBuilder, PathDirection, PathEffect, PathFillType, PathOp, RRect, Rect as SkRect,
};
use zoba_doc::{Border, Sides};
use zoba_file::{Cap, Join, StrokeAlign};

use crate::{
    num::px,
    shape::{Outline, Pixels, grown, stroked},
};

/// A line with more dashes than this is drawn as a solid one.
const MOST_DASHES: f32 = 20_000.0;

/// Draws a border along an outline, once for each of its paints.
pub(crate) fn draw(
    canvas: &Canvas,
    outline: &Outline,
    border: &Border,
    paints: &[Paint],
    pixels: Option<Pixels>,
) {
    if border.width.most() <= 0.0 {
        return;
    }
    let flat = flat(outline, border);
    match flat.as_ref().unwrap_or(outline) {
        Outline::Box(shape) if border.dash.is_empty() => {
            let (outer, inner) = band(shape, border, pixels);
            for paint in paints {
                if inner.is_empty() {
                    canvas.draw_rrect(outer, paint);
                } else {
                    canvas.draw_drrect(outer, inner, paint);
                }
            }
        }
        Outline::Box(shape) if border.width.is_even() && !shape.is_rect() => {
            let line = middle(shape, border);
            stroke(canvas, &line, border, px(border.width.top), paints, true);
        }
        Outline::Box(shape) => {
            let (outer, inner) = band(shape, border, pixels);
            let dashes = straight(outer.rect(), inner.rect(), border);
            canvas.save();
            if !outer.is_rect() {
                canvas.clip_rrect(outer, ClipOp::Intersect, true);
            }
            for paint in paints {
                canvas.draw_path(&dashes, paint);
            }
            canvas.restore();
        }
        Outline::Path { path, open } => {
            let width = px(border.width.most());
            let side = match border.align {
                StrokeAlign::Inside => Some(ClipOp::Intersect),
                StrokeAlign::Outside => Some(ClipOp::Difference),
                StrokeAlign::Center => None,
            };
            let Some(side) = side.filter(|_| !open) else {
                stroke(canvas, path, border, width, paints, !open);
                return;
            };
            // Half of a line twice as wide is on the side that is wanted.
            canvas.save();
            canvas.clip_path(path, side, true);
            stroke(canvas, path, border, width * 2.0, paints, true);
            canvas.restore();
        }
    }
}

/// A border as a shape of its own.
pub(crate) fn shape(outline: &Outline, border: &Border, pixels: Option<Pixels>) -> Option<Path> {
    if border.width.most() <= 0.0 {
        return None;
    }
    let line = |path: &Path, width: f32, fit: bool| {
        stroked(path, &pen(&Paint::default(), path, border, width, fit))
    };
    let flat = flat(outline, border);
    Some(match flat.as_ref().unwrap_or(outline) {
        Outline::Box(shape) if border.dash.is_empty() => {
            let (outer, inner) = band(shape, border, pixels);
            let mut path = PathBuilder::new();
            path.add_rrect(outer, None, None);
            if !inner.is_empty() {
                path.add_rrect(inner, None, None);
            }
            path.set_fill_type(PathFillType::EvenOdd);
            path.detach()
        }
        Outline::Box(shape) if border.width.is_even() && !shape.is_rect() => {
            line(&middle(shape, border), px(border.width.top), true)
        }
        Outline::Box(shape) => {
            let (outer, inner) = band(shape, border, pixels);
            let dashes = straight(outer.rect(), inner.rect(), border);
            let edge = Path::rrect(outer, None);
            let is_round = !outer.is_rect();
            let cut = is_round.then(|| dashes.op(&edge, PathOp::Intersect));
            cut.flatten().unwrap_or(dashes)
        }
        Outline::Path { path, open } => {
            let width = px(border.width.most());
            let side = match border.align {
                StrokeAlign::Inside => PathOp::Intersect,
                StrokeAlign::Outside => PathOp::Difference,
                StrokeAlign::Center => return Some(line(path, width, !open)),
            };
            if *open {
                return Some(line(path, width, false));
            }
            let wide = line(path, width * 2.0, true);
            wide.op(path, side).unwrap_or(wide)
        }
    })
}

/// The outline around a shape and all of its borders.
pub(crate) fn around(outline: &Outline, borders: &[Border]) -> Outline {
    let mut outline = Cow::Borrowed(outline);
    let first = outline.clone();
    for border in borders.iter().filter(|border| !border.fills.is_empty()) {
        let out = match border.align {
            StrokeAlign::Inside => continue,
            StrokeAlign::Center => 1.0,
            StrokeAlign::Outside => 2.0,
        };
        let more: Outline = match &*first {
            Outline::Box(shape) => Outline::Box(band(shape, border, None).0),
            Outline::Path { open: true, .. } => continue,
            Outline::Path { path, .. } => {
                let width = px(border.width.most()) * out;
                let whole = Border {
                    dash: Vec::new(),
                    ..border.clone()
                };
                let edge = stroked(path, &pen(&Paint::default(), path, &whole, width, true));
                let Some(path) = path.op(&edge, PathOp::Union) else {
                    continue;
                };
                path.into()
            }
        };
        if outline.bounds().contains(more.bounds()) {
            continue;
        }
        outline = Cow::Owned(more);
    }
    outline.into_owned()
}

/// The outer and inner edge of a border around a box.
pub(crate) fn band(shape: &RRect, border: &Border, pixels: Option<Pixels>) -> (RRect, RRect) {
    let out = match border.align {
        StrokeAlign::Inside => 0.0,
        StrokeAlign::Center => 0.5,
        StrokeAlign::Outside => 1.0,
    };
    let times = |by: f64| Sides {
        top: border.width.top * by,
        right: border.width.right * by,
        bottom: border.width.bottom * by,
        left: border.width.left * by,
    };
    let mut outer = grown(shape, times(out));
    if let Some(pixels) = pixels {
        // The inner edge follows from the outer one, so every side stays as
        // thick as it was asked to be.
        outer = pixels.snap(&outer);
    }
    let inner = grown(&outer, times(-1.0));
    (outer, inner)
}

/// An ellipse that isn't a circle, as a path. A border between two ellipses
/// would be thinner in places.
fn flat(outline: &Outline, border: &Border) -> Option<Outline> {
    let Outline::Box(shape) = outline else {
        return None;
    };
    let is_flat = shape.is_oval() && !is_circle(shape) && border.width.is_even();
    is_flat.then(|| Outline::from(oval(*shape.rect())))
}

pub(crate) fn is_circle(shape: &RRect) -> bool {
    shape.is_oval() && (shape.width() - shape.height()).abs() < 0.001
}

/// An ellipse that starts on its right, as in an SVG.
pub(crate) fn oval(place: SkRect) -> Path {
    let mut line = PathBuilder::new();
    line.add_oval(place, PathDirection::CW, 1);
    line.detach()
}

/// The line through the middle of a border that is as thick all the way round.
fn middle(shape: &RRect, border: &Border) -> Path {
    let out = match border.align {
        StrokeAlign::Inside => -0.5,
        StrokeAlign::Center => 0.0,
        StrokeAlign::Outside => 0.5,
    };
    let middle = grown(shape, Sides::all(border.width.top * out));
    if middle.is_oval() {
        return oval(*middle.rect());
    }
    Path::rrect(middle, None)
}

/// The dashes of a box with sharp corners, as one shape. Each side has dashes
/// of its own, so all four corners look the same.
fn straight(outer: &SkRect, inner: &SkRect, border: &Border) -> Path {
    let mut path = PathBuilder::new();
    let line = SkRect::new(
        f32::midpoint(outer.left, inner.left),
        f32::midpoint(outer.top, inner.top),
        f32::midpoint(outer.right, inner.right),
        f32::midpoint(outer.bottom, inner.bottom),
    );
    let mut side = |length: f32, thick: f32, place: &dyn Fn(f32, f32) -> SkRect| {
        if thick <= 0.0 {
            return;
        }
        let half = thick / 2.0;
        let more = if border.cap == Cap::Butt { 0.0 } else { half };
        for (from, to) in cuts(&border.dash, length) {
            let dash = place(from - more, to + more);
            if border.cap == Cap::Round {
                path.add_rrect(RRect::new_rect_xy(dash, half, half), None, None);
            } else {
                path.add_rect(dash, None, None);
            }
        }
    };
    let flat = |top: f32, bottom: f32| {
        move |from: f32, to: f32| SkRect::new(line.left + from, top, line.left + to, bottom)
    };
    let tall = |left: f32, right: f32| {
        move |from: f32, to: f32| SkRect::new(left, line.top + from, right, line.top + to)
    };
    let (w, h) = (line.width(), line.height());
    side(w, inner.top - outer.top, &flat(outer.top, inner.top));
    side(
        w,
        outer.bottom - inner.bottom,
        &flat(inner.bottom, outer.bottom),
    );
    side(h, inner.left - outer.left, &tall(outer.left, inner.left));
    side(
        h,
        outer.right - inner.right,
        &tall(inner.right, outer.right),
    );
    if border.dash.first().is_some_and(|dash| *dash > 0.0) {
        // Two sides' dashes meet at a corner as one bent dash would.
        for (across, down) in [
            ((outer.left, inner.left), (outer.top, inner.top)),
            ((inner.right, outer.right), (outer.top, inner.top)),
            ((inner.right, outer.right), (inner.bottom, outer.bottom)),
            ((outer.left, inner.left), (inner.bottom, outer.bottom)),
        ] {
            let corner = SkRect::new(across.0, down.0, across.1, down.1);
            if border.join == Join::Miter {
                path.add_rect(corner, None, None);
            } else {
                path.add_oval(corner, None, None);
            }
        }
    }
    path.detach()
}

/// Where each dash of a line starts and ends.
fn cuts(asked: &[f32], length: f32) -> Vec<(f32, f32)> {
    let Some((dashes, phase)) = dashes(asked, length, true) else {
        return vec![(0.0, length)];
    };
    let mut cuts = Vec::new();
    let mut from = -phase;
    for (at, dash) in dashes.iter().cycle().enumerate() {
        // The last one may be a hair past the end.
        if from > length + 0.01 {
            break;
        }
        let to = from + dash;
        if at % 2 == 0 {
            cuts.push((from.clamp(0.0, length), to.clamp(0.0, length)));
        }
        from = to;
    }
    cuts
}

fn stroke(canvas: &Canvas, line: &Path, border: &Border, width: f32, paints: &[Paint], fit: bool) {
    for paint in paints {
        canvas.draw_path(line, &pen(paint, line, border, width, fit));
    }
}

/// A paint that draws a line instead of filling a shape. Dashes that `fit` are
/// stretched a little, so they meet where the line comes back round.
pub(crate) fn pen(paint: &Paint, line: &Path, border: &Border, width: f32, fit: bool) -> Paint {
    let mut pen = paint.clone();
    pen.set_style(PaintStyle::Stroke)
        .set_stroke_width(width)
        .set_stroke_cap(match border.cap {
            Cap::Butt => PaintCap::Butt,
            Cap::Round => PaintCap::Round,
            Cap::Square => PaintCap::Square,
        })
        .set_stroke_join(match border.join {
            Join::Miter => PaintJoin::Miter,
            Join::Round => PaintJoin::Round,
            Join::Bevel => PaintJoin::Bevel,
        });
    if let Some((dashes, phase)) = dashes_along(line, border, fit) {
        pen.set_path_effect(PathEffect::dash(&dashes, phase));
    }
    pen
}

/// The dashes and gaps of a border along a line, and how far into them it
/// starts, unless it is solid.
pub(crate) fn dashes_along(line: &Path, border: &Border, fit: bool) -> Option<(Vec<f32>, f32)> {
    if border.dash.is_empty() {
        return None;
    }
    let parts = ContourMeasureIter::new(line, false, None);
    let length = parts.map(|part| part.length()).sum();
    // Dashes that only go round once are as long as they say, as in a ring
    // that shows how much is done.
    let whole = border.dash.iter().sum::<f32>();
    let times = if border.dash.len() % 2 == 1 { 0.5 } else { 1.0 };
    dashes(&border.dash, length, fit && length * times > 1.5 * whole)
}

/// The dashes and gaps for a line, and how far into them it starts. There are
/// none when they would be too small to see.
fn dashes(asked: &[f32], length: f32, fit: bool) -> Option<(Vec<f32>, f32)> {
    let mut dashes: Vec<_> = asked.iter().map(|length| length.max(0.0)).collect();
    if dashes.len() % 2 == 1 {
        // As in CSS and SVG: three lengths mean dash, gap, dash, then gap,
        // dash, gap.
        dashes.extend_from_within(..);
    }
    let whole: f32 = dashes.iter().sum();
    if whole <= 0.0 || length / whole > MOST_DASHES {
        return None;
    }
    if !fit {
        return Some((dashes, 0.0));
    }
    let times = (length / whole).round().max(1.0);
    let scale = if length > 0.0 {
        length / (times * whole)
    } else {
        1.0
    };
    for dash in &mut dashes {
        *dash *= scale;
    }
    // Half a dash at each end makes a whole one at every corner.
    let phase = dashes[0] / 2.0;
    Some((dashes, phase))
}

#[cfg(test)]
#[path = "border_tests.rs"]
mod tests;
