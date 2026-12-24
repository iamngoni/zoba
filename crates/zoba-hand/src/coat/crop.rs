//
//  Zoba
//  crop.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Which part of a picture shows.
//!
//! The picture lies under a frame, which is the box of the layer. Both can be
//! moved and resized, as long as the picture reaches every side of the frame.

use zoba_doc::Rect;
use zoba_file::{Fit, Real};

use super::ramp::real;
use crate::frame::Grip;

/// The least a frame can be, in units.
const LEAST: f64 = 1.0;

/// How far a picture may be out of proportion and still count as being in
/// it, as a share.
const SKEW: f64 = 0.01;

/// A picture and the frame it is seen through, in the space of the layer as
/// it was at the start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cut {
    /// The box of the layer.
    pub frame: Rect,
    /// Where all of the picture is.
    pub whole: Rect,
}

fn stretched(rect: &Rect, about: (f64, f64), by: f64) -> Rect {
    Rect::new(
        about.0 + (rect.x - about.0) * by,
        about.1 + (rect.y - about.1) * by,
        rect.w * by,
        rect.h * by,
    )
}

impl Cut {
    /// How a picture lies in a layer now. One that doesn't reach every side
    /// is made larger until it does.
    pub fn new(fit: Fit, crop: [f64; 4], picture: (f64, f64), (w, h): (f64, f64)) -> Option<Self> {
        let [left, top, right, bottom] = crop;
        let part = ((right - left) * picture.0, (bottom - top) * picture.1);
        if part.0 <= 0.0 || part.1 <= 0.0 || w <= 0.0 || h <= 0.0 {
            return None;
        }
        let (across, down) = (w / part.0, h / part.1);
        let cover = across.max(down);
        let (x, y) = match fit {
            Fit::Stretch => (across, down),
            Fit::Contain => (across.min(down), across.min(down)),
            // As large as it is, unless that isn't enough for even one.
            Fit::Tile if cover <= 1.0 => (1.0, 1.0),
            Fit::Tile | Fit::Cover => (cover, cover),
        };
        let start = if fit == Fit::Tile && cover <= 1.0 {
            (0.0, 0.0)
        } else {
            ((w - part.0 * x) / 2.0, (h - part.1 * y) / 2.0)
        };
        let whole = Rect::new(
            start.0 - left * picture.0 * x,
            start.1 - top * picture.1 * y,
            picture.0 * x,
            picture.1 * y,
        );
        let own = Self {
            frame: Rect::new(0.0, 0.0, w, h),
            whole,
        };
        Some(own.covering())
    }

    /// The same with a picture that reaches every side of the frame.
    fn covering(self) -> Self {
        let by = (self.frame.w / self.whole.w).max(self.frame.h / self.whole.h);
        let whole = if by > 1.0 {
            stretched(&self.whole, self.frame.center(), by)
        } else {
            self.whole
        };
        Self { whole, ..self }.moved((0.0, 0.0))
    }

    /// Moves the picture under the frame, as far as it goes.
    pub fn moved(self, by: (f64, f64)) -> Self {
        let within = |at: f64, side: f64, length: f64, whole: f64| {
            at.clamp((side + length - whole).min(side), side)
        };
        let (frame, whole) = (&self.frame, &self.whole);
        let whole = Rect::new(
            within(whole.x + by.0, frame.x, frame.w, whole.w),
            within(whole.y + by.1, frame.y, frame.h, whole.h),
            whole.w,
            whole.h,
        );
        Self { whole, ..self }
    }

    /// Moves a side or corner of the frame, as far as the picture reaches.
    /// `is_even` keeps the shape of the frame, and `from_middle` moves the
    /// other side the same way out.
    pub fn framed(self, grip: Grip, to: (f64, f64), is_even: bool, from_middle: bool) -> Self {
        let (frame, whole) = (&self.frame, &self.whole);
        let (middle_x, middle_y) = frame.center();
        // How far each way there is room, from what stays where it is.
        let reach = |way: i8, start: f64, length: f64, middle: f64, low: f64, high: f64| {
            let end = start + length;
            if from_middle || way == 0 {
                (middle, (middle - low).min(high - middle) * 2.0)
            } else if way < 0 {
                (end, end - low)
            } else {
                (start, high - start)
            }
        };
        let (from_x, most_w) = reach(
            grip.across,
            frame.x,
            frame.w,
            middle_x,
            whole.x,
            whole.right(),
        );
        let (from_y, most_h) = reach(
            grip.down,
            frame.y,
            frame.h,
            middle_y,
            whole.y,
            whole.bottom(),
        );
        let times = if from_middle { 2.0 } else { 1.0 };
        let wished = |way: i8, to: f64, from: f64, now: f64| {
            if way == 0 {
                now
            } else {
                (to - from) * f64::from(way) * times
            }
        };
        let mut w = wished(grip.across, to.0, from_x, frame.w).max(LEAST);
        let mut h = wished(grip.down, to.1, from_y, frame.h).max(LEAST);
        if is_even {
            let by = match (grip.across, grip.down) {
                (0, _) => h / frame.h,
                (_, 0) => w / frame.w,
                _ => (w / frame.w).max(h / frame.h),
            };
            let by = by.min(most_w / frame.w).min(most_h / frame.h);
            (w, h) = (frame.w * by, frame.h * by);
        }
        let (w, h) = (w.min(most_w), h.min(most_h));
        let start = |way: i8, from: f64, length: f64| {
            if from_middle || way == 0 {
                from - length / 2.0
            } else if way < 0 {
                from - length
            } else {
                from
            }
        };
        let frame = Rect::new(
            start(grip.across, from_x, w),
            start(grip.down, from_y, h),
            w,
            h,
        );
        Self { frame, ..self }
    }

    /// Makes the picture larger or smaller by one of its corners. The corner
    /// across from it stays where it is.
    pub fn sized(self, grip: Grip, to: (f64, f64)) -> Self {
        let (frame, whole) = (&self.frame, &self.whole);
        let (x, y) = grip.opposite().of(whole.w, whole.h);
        let about = (whole.x + x, whole.y + y);
        let far = |at: f64, from: f64, way: i8| (at - from) * f64::from(way);
        let by = (far(to.0, about.0, grip.across) / whole.w)
            .max(far(to.1, about.1, grip.down) / whole.h);
        // The far sides of the frame are what it has to reach.
        let (x, y) = grip.of(frame.w, frame.h);
        let least = (far(frame.x + x, about.0, grip.across) / whole.w)
            .max(far(frame.y + y, about.1, grip.down) / whole.h);
        let whole = stretched(whole, about, by.max(least));
        Self { whole, ..self }
    }

    /// The part of the picture that shows: left, top, right and bottom, from
    /// 0 to 1.
    pub fn crop(&self) -> [Real; 4] {
        let (frame, whole) = (&self.frame, &self.whole);
        [
            (frame.x - whole.x) / whole.w,
            (frame.y - whole.y) / whole.h,
            (frame.right() - whole.x) / whole.w,
            (frame.bottom() - whole.y) / whole.h,
        ]
        .map(|share| real(share.clamp(0.0, 1.0)))
    }

    /// How it has to fit for that part to fill the frame.
    pub fn fit(&self, picture: (f64, f64)) -> Fit {
        let own = self.whole.w / self.whole.h;
        let natural = picture.0 / picture.1;
        if (own / natural - 1.0).abs() < SKEW {
            Fit::Cover
        } else {
            Fit::Stretch
        }
    }
}

#[cfg(test)]
#[path = "crop_tests.rs"]
mod tests;
