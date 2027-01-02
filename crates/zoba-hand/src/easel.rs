//
//  Zoba
//  easel.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Draws lines, boxes and labels over a design, in points of the canvas.

use std::sync::Arc;

use skia_safe::{
    Canvas, Color4f, Paint, PaintCap, PaintJoin, PaintStyle, Path as Outline, PathBuilder,
    PathEffect, Point, RRect, Rect as Box,
};
use zoba_doc::{Rect, TextStyle, Words};
use zoba_draw::{Artist, SetText};
use zoba_file::Color;
use zoba_view::Affine;

/// The size of the letters of labels.
pub(crate) const LETTERS: f32 = 11.0;

/// Where a label is about its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hang {
    /// Below it, with its middle there.
    Below,
    /// With its middle there.
    Middle,
    /// Above it, starting there.
    Above,
}

/// Something to draw on.
pub(crate) struct Easel<'a> {
    pub canvas: &'a Canvas,
    /// How many pixels a point has.
    pub scale: f64,
}

/// How a line is drawn.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pen {
    pub color: Color,
    pub width: f64,
    pub is_dashed: bool,
}

impl Pen {
    pub const fn new(color: Color, width: f64) -> Self {
        Self {
            color,
            width,
            is_dashed: false,
        }
    }

    pub const fn dashed(self) -> Self {
        Self {
            is_dashed: true,
            ..self
        }
    }
}

#[expect(clippy::cast_possible_truncation, reason = "Skia draws in f32")]
pub(crate) const fn px(value: f64) -> f32 {
    value as f32
}

pub(crate) fn point((x, y): (f64, f64)) -> Point {
    Point::new(px(x), px(y))
}

pub(crate) fn boxed(rect: &Rect) -> Box {
    Box::from_xywh(px(rect.x), px(rect.y), px(rect.w), px(rect.h))
}

/// A paint that fills with a colour.
pub(crate) fn fill(color: Color) -> Paint {
    let share = |value: u8| f32::from(value) / 255.0;
    let color = Color4f::new(
        share(color.r),
        share(color.g),
        share(color.b),
        share(color.a),
    );
    let mut paint = Paint::new(color, None);
    paint.set_anti_alias(true);
    paint
}

fn stroke(pen: Pen) -> Paint {
    let mut paint = fill(pen.color);
    paint
        .set_style(PaintStyle::Stroke)
        .set_stroke_width(px(pen.width));
    if pen.is_dashed {
        paint.set_path_effect(PathEffect::dash(&[3.0, 3.0], 0.0));
    }
    paint
}

/// The words of a label.
pub(crate) fn label(
    artist: &mut Artist,
    text: &str,
    weight: f32,
    most: Option<f64>,
) -> Arc<SetText> {
    let style = TextStyle {
        size: LETTERS,
        weight,
        ..TextStyle::default()
    };
    let mut words = Words::plain(text.into(), style);
    words.lines = Some(1);
    artist.set(&words, most)
}

/// A number the way people read it.
pub(crate) fn number(value: f64) -> String {
    format!("{}", (value * 100.0).round() / 100.0 + 0.0)
}

impl Easel<'_> {
    /// The closest place where a line this wide covers whole pixels.
    fn crisp(&self, at: f64, width: f64) -> f64 {
        let is_odd = (width * self.scale).round() % 2.0 >= 1.0;
        let half = if is_odd { 0.5 } else { 0.0 };
        ((at * self.scale - half).round() + half) / self.scale
    }

    pub fn line(&self, from: (f64, f64), to: (f64, f64), pen: Pen) {
        let (mut from, mut to) = (from, to);
        if (from.0 - to.0).abs() < 0.01 {
            from.0 = self.crisp(from.0, pen.width);
            to.0 = from.0;
        }
        if (from.1 - to.1).abs() < 0.01 {
            from.1 = self.crisp(from.1, pen.width);
            to.1 = from.1;
        }
        self.canvas.draw_line(point(from), point(to), &stroke(pen));
    }

    /// The same with round ends.
    pub fn stick(&self, from: (f64, f64), to: (f64, f64), pen: Pen) {
        let mut paint = stroke(pen);
        paint.set_stroke_cap(PaintCap::Round);
        self.canvas.draw_line(point(from), point(to), &paint);
    }

    /// A line past several places, with round ends and corners.
    pub fn trace(&self, places: &[(f64, f64)], pen: Pen) {
        let mut paint = stroke(pen);
        paint
            .set_stroke_cap(PaintCap::Round)
            .set_stroke_join(PaintJoin::Round);
        let mut path = PathBuilder::new();
        for (at, place) in places.iter().enumerate() {
            if at == 0 {
                path.move_to(point(*place));
            } else {
                path.line_to(point(*place));
            }
        }
        self.canvas.draw_path(&path.detach(), &paint);
    }

    /// A box with corners anywhere.
    pub fn quad(&self, corners: &[(f64, f64); 4], pen: Pen, inside: Option<Color>) {
        let [a, b, c, d] = *corners;
        let is_upright = (a.1 - b.1).abs() < 0.01 && (a.0 - d.0).abs() < 0.01;
        if is_upright {
            let place = |at: (f64, f64)| (self.crisp(at.0, pen.width), self.crisp(at.1, pen.width));
            let (from, to) = (place(a), place(c));
            let own = Box::new(
                px(from.0.min(to.0)),
                px(from.1.min(to.1)),
                px(from.0.max(to.0)),
                px(from.1.max(to.1)),
            );
            if let Some(inside) = inside {
                self.canvas.draw_rect(own, &fill(inside));
            }
            self.canvas.draw_rect(own, &stroke(pen));
            return;
        }
        let mut path = PathBuilder::new();
        path.move_to(point(a)).line_to(point(b));
        path.line_to(point(c)).line_to(point(d)).close();
        self.shape(&path.detach(), pen, inside);
    }

    /// A line some way outside a box with round corners. `way` says where the
    /// box is on the canvas.
    pub fn ring(&self, way: &Affine, own: &Rect, radii: [f64; 4], far: f64, pen: Pen) {
        // Sharp corners stay sharp.
        let round = |radius: f64| if radius > 0.0 { radius + far } else { 0.0 };
        let [a, b, c, _] = way.corners(own);
        let is_upright = (a.1 - b.1).abs() < 0.01 && a.0 <= c.0 && a.1 <= c.1;
        let zoom = way.scale();
        if is_upright {
            let place = |at: f64| self.crisp(at, pen.width);
            let own = Box::new(
                px(place(a.0 - far)),
                px(place(a.1 - far)),
                px(place(c.0 + far)),
                px(place(c.1 + far)),
            );
            let radii = radii.map(|radius| {
                let radius = px(round(radius * zoom));
                Point::new(radius, radius)
            });
            self.canvas
                .draw_rrect(RRect::new_rect_radii(own, &radii), &stroke(pen));
            return;
        }
        let far = far / zoom.max(1e-6);
        let round = |radius: f64| if radius > 0.0 { radius + far } else { 0.0 };
        let radii = radii.map(|radius| {
            let radius = px(round(radius));
            Point::new(radius, radius)
        });
        let own = RRect::new_rect_radii(boxed(&own.grown(far)), &radii);
        let path = Outline::rrect(own, None);
        self.shape(&path.with_transform(&way.matrix()), pen, None);
    }

    pub fn area(&self, area: &Rect, pen: Pen, inside: Option<Color>) {
        let corners = [
            (area.x, area.y),
            (area.right(), area.y),
            (area.right(), area.bottom()),
            (area.x, area.bottom()),
        ];
        self.quad(&corners, pen, inside);
    }

    pub fn shape(&self, path: &Outline, pen: Pen, inside: Option<Color>) {
        if let Some(inside) = inside {
            self.canvas.draw_path(path, &fill(inside));
        }
        self.canvas.draw_path(path, &stroke(pen));
    }

    /// A small square, turned the way what it is on is.
    pub fn knob(&self, at: (f64, f64), angle: f64, size: f64, pen: Pen, inside: Color) {
        self.canvas.save();
        let at = if angle == 0.0 {
            (self.crisp(at.0, pen.width), self.crisp(at.1, pen.width))
        } else {
            at
        };
        self.canvas.translate(point(at));
        self.canvas.rotate(px(angle), None);
        let half = px(size / 2.0);
        let own = Box::new(-half, -half, half, half);
        let own = RRect::new_rect_xy(own, 1.0, 1.0);
        self.canvas.draw_rrect(own, &fill(inside));
        self.canvas.draw_rrect(own, &stroke(pen));
        self.canvas.restore();
    }

    pub fn dot(&self, at: (f64, f64), radius: f64, pen: Pen, inside: Color) {
        self.canvas
            .draw_circle(point(at), px(radius), &fill(inside));
        self.canvas.draw_circle(point(at), px(radius), &stroke(pen));
    }

    /// Words by themselves, with their top left at a point.
    pub fn words(&self, set: &SetText, at: (f64, f64), color: Color) {
        // Letters are sharpest when they stand on a pixel.
        let snap = |at: f64| px((at * self.scale).round() / self.scale);
        set.draw_plain(self.canvas, (snap(at.0), snap(at.1)), &fill(color));
    }

    /// Words on a coloured ground. Says where that is.
    pub fn tag(&self, set: &SetText, at: (f64, f64), hang: Hang, paper: Color, ink: Color) -> Rect {
        let (w, h) = (set.size.w + 10.0, set.size.h.max(14.0) + 4.0);
        let (x, y) = match hang {
            Hang::Below => (at.0 - w / 2.0, at.1),
            Hang::Middle => (at.0 - w / 2.0, at.1 - h / 2.0),
            Hang::Above => (at.0, at.1 - h),
        };
        let snap = |at: f64| (at * self.scale).round() / self.scale;
        let own = Rect::new(snap(x), snap(y), w, h);
        let shape = RRect::new_rect_xy(boxed(&own), 4.0, 4.0);
        self.canvas.draw_rrect(shape, &fill(paper));
        self.words(set, (own.x + 5.0, own.y + (h - set.size.h) / 2.0), ink);
        own
    }
}
