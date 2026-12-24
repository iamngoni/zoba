//
//  Zoba
//  camera.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! From where a page is looked at.

use zoba_doc::Rect;

use crate::Affine;

/// From where a page is looked at, and how close.
///
/// The canvas is measured in points here, from its top left. On most Macs a
/// point is two pixels wide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// The point of the page at the left of the canvas.
    pub x: f64,
    /// The point of the page at the top of the canvas.
    pub y: f64,
    /// How many points a unit takes.
    pub zoom: f64,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            zoom: 1.0,
        }
    }
}

impl Camera {
    /// The farthest away one can be.
    pub const LEAST: f64 = 0.01;
    /// The closest one can be.
    pub const MOST: f64 = 256.0;

    /// Where a point of the canvas is on the page.
    #[must_use]
    pub fn page(&self, (x, y): (f64, f64)) -> (f64, f64) {
        (self.x + x / self.zoom, self.y + y / self.zoom)
    }

    /// Where a point of the page is on the canvas.
    #[must_use]
    pub fn canvas(&self, (x, y): (f64, f64)) -> (f64, f64) {
        ((x - self.x) * self.zoom, (y - self.y) * self.zoom)
    }

    /// The way from the page to the canvas.
    #[must_use]
    pub fn way(&self) -> Affine {
        let (x, y) = self.canvas((0.0, 0.0));
        Affine::moved(x, y).after(&Affine::scaled(self.zoom))
    }

    /// Where a box on the page is on the canvas.
    #[must_use]
    pub fn on_canvas(&self, area: &Rect) -> Rect {
        let (x, y) = self.canvas((area.x, area.y));
        Rect::new(x, y, area.w * self.zoom, area.h * self.zoom)
    }

    /// The part of the page a canvas of this size shows.
    #[must_use]
    pub fn seen(&self, (w, h): (f64, f64)) -> Rect {
        Rect::new(self.x, self.y, w / self.zoom, h / self.zoom)
    }

    /// Moved over the canvas. What was at the left is further left by `x`.
    #[must_use]
    pub fn panned(self, (x, y): (f64, f64)) -> Self {
        Self {
            x: self.x + x / self.zoom,
            y: self.y + y / self.zoom,
            ..self
        }
    }

    /// Closer or farther. Whatever is at `about` on the canvas stays there.
    #[must_use]
    pub fn zoomed(self, zoom: f64, about: (f64, f64)) -> Self {
        let zoom = if zoom.is_finite() {
            zoom.clamp(Self::LEAST, Self::MOST)
        } else {
            self.zoom
        };
        let (x, y) = self.page(about);
        Self {
            x: x - about.0 / zoom,
            y: y - about.1 / zoom,
            zoom,
        }
    }

    /// The camera that has a part of the page in the middle of a canvas, as
    /// close as it fits with `margin` around it, but not closer than `most`.
    #[must_use]
    pub fn on(area: &Rect, (w, h): (f64, f64), margin: f64, most: f64) -> Self {
        let room = |side: f64| (side - margin * 2.0).max(side * 0.5).max(1.0);
        let fits = |side: f64, room: f64| {
            if side > 0.0 {
                room / side
            } else {
                f64::INFINITY
            }
        };
        let zoom = fits(area.w, room(w)).min(fits(area.h, room(h)));
        let zoom = zoom.min(most).clamp(Self::LEAST, Self::MOST);
        let (x, y) = area.center();
        Self {
            x: x - w / 2.0 / zoom,
            y: y - h / 2.0 / zoom,
            zoom,
        }
    }

    /// Moved just enough for a part of the page to be seen. What doesn't fit
    /// is shown from its top left.
    #[must_use]
    pub fn showing(self, area: &Rect, size: (f64, f64), margin: f64) -> Self {
        let seen = self.seen(size);
        let margin = margin / self.zoom;
        let along = |start: f64, length: f64, from: f64, room: f64| {
            let (first, last) = (from - margin, from + length + margin - room);
            // Where both ends can't be seen, the start wins.
            if first <= last {
                first
            } else {
                start.clamp(last, first)
            }
        };
        Self {
            x: along(self.x, area.w, area.x, seen.w),
            y: along(self.y, area.h, area.y, seen.h),
            ..self
        }
    }

    /// The nearest camera from which whole pixels of the page fall on whole
    /// pixels of a screen that has `scale` of them in a point.
    #[must_use]
    pub fn steady(self, scale: f64) -> Self {
        let pixels = self.zoom * scale;
        Self {
            x: (self.x * pixels).round() / pixels,
            y: (self.y * pixels).round() / pixels,
            ..self
        }
    }
}

#[cfg(test)]
#[path = "camera_tests.rs"]
mod tests;
