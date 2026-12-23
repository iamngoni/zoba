//
//  Zoba
//  affine.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The way from one space to another.
//!
//! Every layer has a space of its own, where `0, 0` is its top-left corner.
//! Turning and mirroring a layer turns and mirrors everything in it, so where
//! something is on the page depends on every layer around it.

use zoba_doc::{Node, Rect};
use zoba_file::Flip;

/// The way from one space to another. It turns, mirrors, scales and moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    /// Where one step to the right leads.
    across: (f64, f64),
    /// Where one step down leads.
    down: (f64, f64),
    /// Where `0, 0` is.
    start: (f64, f64),
}

impl Default for Affine {
    fn default() -> Self {
        Self::HERE
    }
}

impl Affine {
    /// The way to where one already is.
    pub const HERE: Self = Self {
        across: (1.0, 0.0),
        down: (0.0, 1.0),
        start: (0.0, 0.0),
    };

    /// Moves.
    #[must_use]
    pub const fn moved(x: f64, y: f64) -> Self {
        Self {
            start: (x, y),
            ..Self::HERE
        }
    }

    /// Makes everything this many times as big.
    #[must_use]
    pub const fn scaled(by: f64) -> Self {
        Self {
            across: (by, 0.0),
            down: (0.0, by),
            ..Self::HERE
        }
    }

    /// From a node's own space to its parent's.
    #[must_use]
    pub fn of(node: &Node) -> Self {
        let (sin, cos) = if node.rotate == 0.0 {
            (0.0, 1.0)
        } else {
            node.rotate.to_radians().sin_cos()
        };
        let (x, y) = match node.flip {
            Some(Flip::X) => (-1.0, 1.0),
            Some(Flip::Y) => (1.0, -1.0),
            Some(Flip::Both) => (-1.0, -1.0),
            Some(Flip::None) | None => (1.0, 1.0),
        };
        let turned = Self {
            across: (cos * x, sin * x),
            down: (-sin * y, cos * y),
            start: (0.0, 0.0),
        };
        // It turns about its middle.
        let (half_w, half_h) = (node.rect.w / 2.0, node.rect.h / 2.0);
        let middle = turned.apply(half_w, half_h);
        Self {
            start: (
                node.rect.x + half_w - middle.0,
                node.rect.y + half_h - middle.1,
            ),
            ..turned
        }
    }

    /// The way that starts further in: first `inner`, then this.
    #[must_use]
    pub fn after(&self, inner: &Self) -> Self {
        let turn = |(x, y): (f64, f64)| {
            (
                self.across.0 * x + self.down.0 * y,
                self.across.1 * x + self.down.1 * y,
            )
        };
        Self {
            across: turn(inner.across),
            down: turn(inner.down),
            start: self.apply(inner.start.0, inner.start.1),
        }
    }

    /// Where a point ends up.
    #[must_use]
    pub fn apply(&self, x: f64, y: f64) -> (f64, f64) {
        (
            self.across.0 * x + self.down.0 * y + self.start.0,
            self.across.1 * x + self.down.1 * y + self.start.1,
        )
    }

    /// The way back. `None` when everything ends up on one line.
    #[must_use]
    pub fn back(&self) -> Option<Self> {
        let area = self.across.0 * self.down.1 - self.across.1 * self.down.0;
        if area.abs() < f64::EPSILON {
            return None;
        }
        let across = (self.down.1 / area, -self.across.1 / area);
        let down = (-self.down.0 / area, self.across.0 / area);
        let (x, y) = self.start;
        Some(Self {
            across,
            down,
            start: (-(across.0 * x + down.0 * y), -(across.1 * x + down.1 * y)),
        })
    }

    /// Where the corners of a box end up, clockwise from its top left.
    #[must_use]
    pub fn corners(&self, rect: &Rect) -> [(f64, f64); 4] {
        [
            self.apply(rect.x, rect.y),
            self.apply(rect.right(), rect.y),
            self.apply(rect.right(), rect.bottom()),
            self.apply(rect.x, rect.bottom()),
        ]
    }

    /// The upright box around where a box ends up.
    #[must_use]
    pub fn around(&self, rect: &Rect) -> Rect {
        let corners = self.corners(rect);
        let least = |of: fn(&(f64, f64)) -> f64| corners.iter().map(of).fold(f64::MAX, f64::min);
        let most = |of: fn(&(f64, f64)) -> f64| corners.iter().map(of).fold(f64::MIN, f64::max);
        let (x, y) = (least(|at| at.0), least(|at| at.1));
        Rect::new(x, y, most(|at| at.0) - x, most(|at| at.1) - y)
    }

    /// How many times as big things get.
    #[must_use]
    pub fn scale(&self) -> f64 {
        self.across.0.hypot(self.across.1)
    }

    /// Whether boxes stay upright.
    #[must_use]
    pub fn is_upright(&self) -> bool {
        self.across.1 == 0.0 && self.down.0 == 0.0
    }
}

#[cfg(test)]
#[path = "affine_tests.rs"]
mod tests;
