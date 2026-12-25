//
//  Zoba
//  painter.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Draws the canvas: the page, and over it what the hand shows.

use std::{
    f64::consts::{FRAC_PI_2, FRAC_PI_4},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use skia_safe::{
    Canvas, Color4f, ImageInfo, Paint, PaintCap, PaintJoin, PaintStyle, PathBuilder, Picture, Rect,
    gpu::DirectContext, surfaces,
};
use zoba_draw::Stock;
use zoba_view::{Moment, Next, Scene, Stage};

use crate::canvas::surface::{Painter, Viewport};

/// How many frames a still picture may take to become sharp.
const MOST: usize = 400;

/// What is on the canvas now. The window changes it, and the drawing thread
/// looks at it.
#[derive(Clone, Debug, Default)]
pub struct Shown {
    /// The page.
    pub scene: Option<Scene>,
    /// What is shown over it, measured in points.
    pub marks: Option<Picture>,
    /// Where the pointer is, in points.
    pub pointer: Option<(f64, f64)>,
    /// Which way the pointer for turning points, in degrees. The Mac has no
    /// such pointer.
    pub turn: Option<f64>,
}

/// What is on the canvas, for both threads.
#[derive(Clone, Debug, Default)]
pub struct Sheet(Arc<Mutex<Shown>>);

impl Sheet {
    /// What is on the canvas now.
    pub fn lock(&self) -> MutexGuard<'_, Shown> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Draws what is on a sheet.
pub struct Brush {
    sheet: Sheet,
    stage: Stage,
    started: Instant,
}

impl Brush {
    /// Something to draw a sheet with. It has to be made on the thread that
    /// draws.
    #[must_use]
    pub fn new(stock: &Stock, sheet: Sheet) -> Self {
        Self {
            sheet,
            stage: Stage::new(stock),
            started: Instant::now(),
        }
    }

    /// Draws the sheet over a whole canvas that has `scale` pixels in a point.
    pub fn draw(&mut self, canvas: &Canvas, scale: f64) -> Next {
        // Drawing takes a while, and the window doesn't wait for it.
        let shown = self.sheet.lock().clone();
        let Some(scene) = &shown.scene else {
            canvas.clear(skia_safe::Color::TRANSPARENT);
            return Next::Rest;
        };
        let moment = Moment {
            scale,
            time: self.started.elapsed(),
            pointer: shown.pointer,
        };
        let next = self.stage.paint(canvas, scene, &moment);
        canvas.save();
        #[expect(clippy::cast_possible_truncation, reason = "it is 1, 2 or 3")]
        canvas.scale((scale as f32, scale as f32));
        if let Some(marks) = &shown.marks {
            canvas.draw_picture(marks, None, None);
        }
        if let (Some(at), Some(degrees)) = (shown.pointer, shown.turn) {
            draw_turn(canvas, at, degrees);
        }
        canvas.restore();
        next
    }

    /// A picture of the sheet once everything on it is sharp: its pixels, with
    /// blue first.
    #[must_use]
    pub fn still(&mut self, viewport: Viewport) -> Option<Vec<u8>> {
        let size = (viewport.width.cast_signed(), viewport.height.cast_signed());
        let info = ImageInfo::new(
            size,
            skia_safe::ColorType::BGRA8888,
            skia_safe::AlphaType::Premul,
            None,
        );
        let mut surface = surfaces::raster(&info, None, None)?;
        for _ in 0..MOST {
            match self.draw(surface.canvas(), f64::from(viewport.scale)) {
                Next::Rest => break,
                Next::Again => {}
                // Something that moves never comes to rest.
                Next::In(_) if self.sheet.lock().scene.as_ref()?.plays => break,
                Next::In(wait) => std::thread::sleep(wait.min(Duration::from_millis(20))),
            }
        }
        let row = info.min_row_bytes();
        let mut pixels = vec![0; info.compute_byte_size(row)];
        surface
            .read_pixels(&info, &mut pixels, row, (0, 0))
            .then_some(pixels)
    }
}

impl Painter for Brush {
    fn paint(
        &mut self,
        canvas: &Canvas,
        _: Option<&mut DirectContext>,
        viewport: Viewport,
    ) -> Next {
        self.draw(canvas, f64::from(viewport.scale))
    }

    fn forget(&mut self) {
        self.stage.forget();
    }
}

/// A quarter of a circle with an arrow at both ends, bent around what is
/// turned: `degrees` is the way from there to the pointer.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a screen has fewer points than an f32 can count"
)]
fn draw_turn(canvas: &Canvas, at: (f64, f64), degrees: f64) {
    const RADIUS: f64 = 11.0;
    const HEAD: f64 = 3.6;
    let mut path = PathBuilder::new();
    let around = Rect::from_xywh(
        (-RADIUS * 1.6) as f32,
        -RADIUS as f32,
        (RADIUS * 2.0) as f32,
        (RADIUS * 2.0) as f32,
    );
    path.arc_to(around, -45.0, 90.0, true);
    for end in [-1.0, 1.0] {
        let (sin, cos) = (end * FRAC_PI_4).sin_cos();
        let tip = (RADIUS.mul_add(cos, -RADIUS * 0.6), RADIUS * sin);
        // Both sides of the head lie half a right angle from where the arc
        // comes from.
        let back = end.mul_add(-FRAC_PI_2, end * FRAC_PI_4);
        for side in [-FRAC_PI_4, FRAC_PI_4] {
            let (sin, cos) = (back + side).sin_cos();
            path.move_to((tip.0 as f32, tip.1 as f32));
            path.line_to((
                HEAD.mul_add(cos, tip.0) as f32,
                HEAD.mul_add(sin, tip.1) as f32,
            ));
        }
    }
    let path = path.detach();
    canvas.save();
    canvas.translate((at.0 as f32, at.1 as f32));
    canvas.rotate(degrees as f32, None);
    let mut paint = Paint::new(Color4f::new(1.0, 1.0, 1.0, 1.0), None);
    paint
        .set_anti_alias(true)
        .set_style(PaintStyle::Stroke)
        .set_stroke_cap(PaintCap::Round)
        .set_stroke_join(PaintJoin::Round)
        .set_stroke_width(4.0);
    canvas.draw_path(&path, &paint);
    paint
        .set_color4f(Color4f::new(0.0, 0.0, 0.0, 1.0), None)
        .set_stroke_width(1.6);
    canvas.draw_path(&path, &paint);
    canvas.restore();
}

#[cfg(test)]
#[path = "painter_tests.rs"]
mod tests;
