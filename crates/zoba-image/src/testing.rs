//
//  Zoba
//  testing.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Draws the pictures tests work with.

use skia_safe::{Canvas, Color, Paint, Path, surfaces, utils::parse_path};

pub(crate) use crate::shelf::Shelf;
use crate::{pixels::Pixels, trace::Traced};

/// A picture of some size on a ground of some colour.
pub(crate) fn drawn(
    (width, height): (usize, usize),
    ground: Color,
    draw: impl FnOnce(&Canvas),
) -> Pixels {
    let side = |length: usize| i32::try_from(length).unwrap();
    let mut surface = surfaces::raster_n32_premul((side(width), side(height))).unwrap();
    surface.canvas().clear(ground);
    draw(surface.canvas());
    Pixels::of(&surface.image_snapshot()).unwrap()
}

/// A picture of one thing, exact to the last pixel along its edge. Says how
/// far a place is outside of it.
pub(crate) fn exact(
    (width, height): (usize, usize),
    [ground, ink]: [Color; 2],
    outside: impl Fn(f32, f32) -> f32,
) -> Pixels {
    #[expect(clippy::cast_precision_loss, reason = "a small picture")]
    let at = |x: usize, y: usize| (x as f32, y as f32);
    let mut picture = Pixels::clear(width, height);
    for (place, pixel) in picture.data.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = at(place % width, place / width);
        let far = outside(x + 0.5, y + 0.5);
        let part = if far.abs() > 1.0 {
            f32::from(u8::from(far < 0.0))
        } else {
            let steps = (0..256u16).map(|step| (f32::from(step % 16), f32::from(step / 16)));
            let inside = steps.filter(|(across, down)| {
                outside(x + (across + 0.5) / 16.0, y + (down + 0.5) / 16.0) < 0.0
            });
            f32::from(u16::try_from(inside.count()).unwrap()) / 256.0
        };
        let blend = |from: u8, to: u8| {
            let (from, to) = (f32::from(from), f32::from(to));
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "between two bytes"
            )]
            let byte = (from + (to - from) * part).round() as u8;
            byte
        };
        *pixel = [
            blend(ground.r(), ink.r()),
            blend(ground.g(), ink.g()),
            blend(ground.b(), ink.b()),
            255,
        ];
    }
    picture
}

/// A smooth paint.
pub(crate) fn paint(color: Color) -> Paint {
    let mut paint = Paint::default();
    paint.set_anti_alias(true).set_color(color);
    paint
}

/// The outlines of a shape as Skia has them.
pub(crate) fn path(data: &str) -> Path {
    parse_path::from_svg(data).unwrap()
}

/// A picture of what came out of a trace.
pub(crate) fn redrawn(traced: &Traced, ground: Color) -> Pixels {
    drawn((traced.width, traced.height), ground, |canvas| {
        for shape in &traced.shapes {
            let [r, g, b, a] = shape.color;
            let color = Color::from_argb(a, r, g, b);
            canvas.draw_path(&path(&shape.path(1.0, (0.0, 0.0))), &paint(color));
        }
    })
}

/// How different two colours are at most, in red, green, blue or solidity.
pub(crate) fn apart(a: [u8; 4], b: [u8; 4]) -> u8 {
    let parts = a.iter().zip(b);
    parts.map(|(a, b)| a.abs_diff(b)).max().unwrap()
}
