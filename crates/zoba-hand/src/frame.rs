//
//  Zoba
//  frame.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The box around what is selected, and the handles on it.

use zoba_doc::Rect;
use zoba_file::Path;
use zoba_view::{Affine, Camera, View};

/// How far from a corner it can still be taken hold of, in points.
const CORNER: f64 = 7.0;
/// The same for a side.
const SIDE: f64 = 5.0;
/// How far outside a corner the box can be turned.
const TURN: f64 = 22.0;
/// How far inside a corner the handle that rounds it is, at least.
pub(crate) const INSET: f64 = 14.0;
/// How large a box has to be on the canvas to have handles inside it.
const ROOMY: f64 = 72.0;

/// The box around what is selected. Around one layer it is turned the way the
/// layer is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// From its own space to the page's.
    pub way: Affine,
    /// Its width.
    pub w: f64,
    /// Its height.
    pub h: f64,
}

/// A side or a corner of a box: which way it is from the middle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Grip {
    /// To the left is -1, and to the right 1.
    pub across: i8,
    /// Up is -1, and down 1.
    pub down: i8,
}

/// What of a box somebody has hold of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// A side or corner, to change its size.
    Size(Grip),
    /// The outside of a corner, to turn it.
    Turn(Grip),
    /// The inside of a corner, to round it.
    Round(Grip),
}

/// Which handles a box has.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Handles {
    pub size: bool,
    pub turn: bool,
    /// How round its corners are, clockwise from the top left, when that can
    /// be changed.
    pub round: Option<[f64; 4]>,
}

impl Grip {
    /// The corners, clockwise from the top left.
    pub const CORNERS: [Self; 4] = [
        Self::new(-1, -1),
        Self::new(1, -1),
        Self::new(1, 1),
        Self::new(-1, 1),
    ];
    /// The sides, clockwise from the top.
    pub const SIDES: [Self; 4] = [
        Self::new(0, -1),
        Self::new(1, 0),
        Self::new(0, 1),
        Self::new(-1, 0),
    ];

    /// The one this way from the middle.
    #[must_use]
    pub const fn new(across: i8, down: i8) -> Self {
        Self { across, down }
    }

    /// Where it is in a box of this size.
    #[must_use]
    pub fn of(self, w: f64, h: f64) -> (f64, f64) {
        (
            w * f64::midpoint(f64::from(self.across), 1.0),
            h * f64::midpoint(f64::from(self.down), 1.0),
        )
    }

    /// The one on the other side.
    #[must_use]
    pub const fn opposite(self) -> Self {
        Self::new(-self.across, -self.down)
    }

    /// Which way it points, in degrees clockwise from the right.
    #[must_use]
    pub fn angle(self) -> f64 {
        f64::from(self.down)
            .atan2(f64::from(self.across))
            .to_degrees()
    }
}

impl Frame {
    /// The box around some layers, without those that aren't shown.
    #[must_use]
    pub fn around(view: &View, picked: &[Path]) -> Option<Self> {
        if let [only] = picked {
            let laid = view.holder(only)?;
            let placed = laid.find(only)?;
            return Some(Self {
                way: placed.way,
                w: placed.node.rect.w,
                h: placed.node.rect.h,
            });
        }
        let boxes = picked.iter().filter_map(|path| {
            let laid = view.holder(path)?;
            Some(laid.find(path)?.bounds())
        });
        boxes.reduce(|all, one| all.union(&one)).map(Self::from)
    }

    /// The upright box around it on the page.
    #[must_use]
    pub fn bounds(&self) -> Rect {
        self.way.around(&self.own())
    }

    /// Its corners on the page, clockwise from its own top left.
    #[must_use]
    pub fn corners(&self) -> [(f64, f64); 4] {
        self.way.corners(&self.own())
    }

    /// Its middle on the page.
    #[must_use]
    pub fn center(&self) -> (f64, f64) {
        self.way.apply(self.w / 2.0, self.h / 2.0)
    }

    /// Where a side or corner is on the page.
    #[must_use]
    pub fn at(&self, grip: Grip) -> (f64, f64) {
        let (x, y) = grip.of(self.w, self.h);
        self.way.apply(x, y)
    }

    /// How far it is turned, in degrees clockwise.
    #[must_use]
    pub fn angle(&self) -> f64 {
        self.way.angle()
    }

    /// Whether a point of the page is in it.
    #[must_use]
    pub fn holds(&self, (x, y): (f64, f64)) -> bool {
        self.way.back().is_some_and(|back| {
            let (x, y) = back.apply(x, y);
            self.own().holds(x, y)
        })
    }

    const fn own(&self) -> Rect {
        Rect::new(0.0, 0.0, self.w, self.h)
    }

    /// Where the handle that rounds a corner is, in the box's own space.
    pub(crate) fn round_handle(&self, camera: &Camera, grip: Grip, radius: f64) -> (f64, f64) {
        let least = INSET / camera.zoom;
        let inset = radius.max(least).min(self.w.min(self.h) / 2.0);
        let (x, y) = grip.of(self.w, self.h);
        (
            x - f64::from(grip.across) * inset,
            y - f64::from(grip.down) * inset,
        )
    }

    /// Whether it is large enough on the canvas to have handles inside it.
    pub(crate) fn is_roomy(&self, camera: &Camera) -> bool {
        self.w.min(self.h) * camera.zoom >= ROOMY
    }

    /// What of it is at a point of the canvas.
    pub(crate) fn hold(&self, camera: &Camera, at: (f64, f64), handles: &Handles) -> Option<Hold> {
        let page = camera.page(at);
        let (x, y) = self.way.back()?.apply(page.0, page.1);
        // In points, from its own top left.
        let (x, y) = (x * camera.zoom, y * camera.zoom);
        let (w, h) = (self.w * camera.zoom, self.h * camera.zoom);
        // Handles of a small box lie more outside it, so that it can still be
        // moved.
        let (slack_x, slack_y) = ((w / 4.0).min(CORNER), (h / 4.0).min(CORNER));
        let is_near = |spot: f64, side: f64, slack: f64, reach: f64, way: i8| {
            // Out of the box is the way the grip points.
            let out = (spot - side) * f64::from(way);
            out >= -slack.min(reach) && out <= reach
        };
        if handles.size {
            for grip in Grip::CORNERS {
                let (left, top) = grip.of(w, h);
                if is_near(x, left, slack_x, CORNER, grip.across)
                    && is_near(y, top, slack_y, CORNER, grip.down)
                {
                    return Some(Hold::Size(grip));
                }
            }
            for grip in Grip::SIDES {
                let (left, top) = grip.of(w, h);
                let is_there = if grip.across == 0 {
                    x >= 0.0 && x <= w && is_near(y, top, slack_y, SIDE, grip.down)
                } else {
                    y >= 0.0 && y <= h && is_near(x, left, slack_x, SIDE, grip.across)
                };
                if is_there {
                    return Some(Hold::Size(grip));
                }
            }
        }
        if let Some(radii) = handles.round.filter(|_| self.is_roomy(camera)) {
            for (grip, radius) in Grip::CORNERS.into_iter().zip(radii) {
                let (left, top) = self.round_handle(camera, grip, radius);
                let off = (left * camera.zoom - x).hypot(top * camera.zoom - y);
                if off <= CORNER {
                    return Some(Hold::Round(grip));
                }
            }
        }
        if handles.turn && !(x >= 0.0 && x <= w && y >= 0.0 && y <= h) {
            let corner = Grip::CORNERS.into_iter().find(|grip| {
                let (left, top) = grip.of(w, h);
                (left - x).hypot(top - y) <= TURN
            });
            return corner.map(Hold::Turn);
        }
        None
    }
}

/// Which way a side or corner is from the middle of something, in degrees
/// clockwise from the right. Corners count as those of a square.
pub(crate) fn way_of(way: &Affine, grip: Grip) -> f64 {
    let (from, to) = (
        way.apply(0.0, 0.0),
        way.apply(f64::from(grip.across), f64::from(grip.down)),
    );
    let angle = (to.1 - from.1).atan2(to.0 - from.0).to_degrees();
    // Without the noise of sines, a flat line is flat.
    (angle * 1e6).round() / 1e6
}

impl From<Rect> for Frame {
    fn from(rect: Rect) -> Self {
        Self {
            way: Affine::moved(rect.x, rect.y),
            w: rect.w,
            h: rect.h,
        }
    }
}

#[cfg(test)]
#[path = "frame_tests.rs"]
mod tests;
