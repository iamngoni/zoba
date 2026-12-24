//
//  Zoba
//  rings.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Walks around regions.
//!
//! An edge runs between the middles of pixels of different regions. Where
//! exactly it crosses from one to the next is told by how much of each side
//! the two pixels have, so it is known far more finely than a pixel.

use super::{
    curves::Point,
    regions::{Joins, NONE, OUTSIDE, Regions},
};

/// A point on the edge of a region.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Mark {
    pub(super) at: Point,
    /// The region on the other side.
    pub(super) beyond: u32,
    /// Whether it is where the edge meets the side of the picture, or a
    /// corner of that.
    pub(super) is_pinned: bool,
}

/// One way around a region, with the region on the left hand.
#[derive(Clone, Debug)]
pub(super) struct Ring {
    pub(super) region: u32,
    pub(super) marks: Vec<Mark>,
    /// What it goes around. Around a hole it is less than nothing.
    pub(super) area: f64,
}

/// The sides of the square between the middles of four pixels, clockwise.
const TOP: usize = 0;
const RIGHT: usize = 1;
const BOTTOM: usize = 2;
const LEFT: usize = 3;

/// A step over an edge: the square one comes into, and from which side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Step {
    /// The pixel at the top left of the square.
    square: usize,
    from: usize,
}

/// All ways around all regions.
pub(super) fn rings(regions: &Regions) -> Vec<Ring> {
    let mut walk = Walk {
        regions,
        seen: vec![0; regions.of.len()],
    };
    let mut all = Vec::new();
    for y in 0..regions.high - 1 {
        for x in 0..regions.wide - 1 {
            let square = y * regions.wide + x;
            for from in [TOP, RIGHT, BOTTOM, LEFT] {
                let start = Step { square, from };
                if walk.is_new(start) {
                    all.push(walk.around(start));
                }
            }
        }
    }
    all
}

struct Walk<'a> {
    regions: &'a Regions,
    /// The sides from which each square was come into.
    seen: Vec<u8>,
}

impl Walk<'_> {
    /// The two pixels on both sides of a crossing: that on the left hand of
    /// who comes into the square there, and that on the right.
    fn hands(&self, step: Step) -> (usize, usize) {
        let (here, wide) = (step.square, self.regions.wide);
        match step.from {
            TOP => (here + 1, here),
            RIGHT => (here + wide + 1, here + 1),
            BOTTOM => (here + wide, here + wide + 1),
            _ => (here, here + wide),
        }
    }

    fn crosses(&self, square: usize, side: usize) -> bool {
        let (left, right) = self.hands(Step { square, from: side });
        self.regions.of[left] != self.regions.of[right]
    }

    fn is_new(&self, step: Step) -> bool {
        let (left, right) = self.hands(step);
        let region = self.regions.of[left];
        region != OUTSIDE
            && region != self.regions.of[right]
            && self.seen[step.square] & (1 << step.from) == 0
    }

    fn around(&mut self, start: Step) -> Ring {
        let region = self.regions.of[self.hands(start).0];
        let mut marks: Vec<Mark> = Vec::new();
        let mut step = start;
        loop {
            self.seen[step.square] |= 1 << step.from;
            marks.push(self.mark(step));
            let to = self.leave(step);
            let next = self.next(step.square, to);
            if let Some(at) = self.corner(step.square, step.from, to) {
                marks.push(Mark {
                    at,
                    beyond: OUTSIDE,
                    is_pinned: true,
                });
            }
            step = next;
            if step == start {
                break;
            }
        }
        let ends = marks.iter().zip(marks.iter().cycle().skip(1));
        // Down is positive, so going round with the region on the left hand
        // gives less than nothing.
        let area = ends.map(|(a, b)| a.at.cross(b.at)).sum::<f64>() / -2.0;
        Ring {
            region,
            marks,
            area,
        }
    }

    /// The side by which to leave a square, with the region still on the left.
    fn leave(&self, step: Step) -> usize {
        match self.regions.joins(step.square) {
            Joins::Down => [RIGHT, TOP, LEFT, BOTTOM][step.from],
            Joins::Up => [LEFT, BOTTOM, RIGHT, TOP][step.from],
            Joins::No => (1..4)
                .map(|turn| (step.from + turn) % 4)
                .find(|side| self.crosses(step.square, *side))
                .unwrap_or(step.from),
        }
    }

    /// The step over a side of a square, out of it.
    fn next(&self, square: usize, side: usize) -> Step {
        let wide = self.regions.wide;
        let (square, from) = match side {
            TOP => (square - wide, BOTTOM),
            RIGHT => (square + 1, LEFT),
            BOTTOM => (square + wide, TOP),
            _ => (square - 1, RIGHT),
        };
        Step { square, from }
    }

    /// Where the edge crosses the line between the middles of two pixels.
    fn mark(&self, step: Step) -> Mark {
        let (left, right) = self.hands(step);
        let part = self.crossing(left, right);
        let (a, b) = (self.middle(left), self.middle(right));
        Mark {
            at: a.toward(b, part),
            beyond: self.regions.of[right],
            is_pinned: false,
        }
    }

    /// The middle of a pixel, in the picture without its frame.
    #[expect(
        clippy::cast_precision_loss,
        reason = "the places of pixels are small numbers"
    )]
    fn middle(&self, pixel: usize) -> Point {
        let (x, y) = (pixel % self.regions.wide, pixel / self.regions.wide);
        Point::new(x as f64 - 0.5, y as f64 - 0.5)
    }

    /// How far on the way from one pixel to the next the edge is.
    fn crossing(&self, from: usize, to: usize) -> f64 {
        let regions = self.regions;
        let (a, b) = (regions.colors[from], regions.colors[to]);
        if a == NONE || b == NONE {
            return 0.5;
        }
        let of = |color: u16| regions.palette[usize::from(color)];
        let part = |pixel: usize| regions.tones[pixel].between(of(a), of(b));
        let (first, second) = (part(from), part(to));
        // What a row of pixels has of one colour is how far that reaches into
        // the row. It takes the pixels next to the two as well.
        let (before, after) = (from + from - to, to + to - from);
        if regions.colors[before] == a && regions.colors[after] == b {
            let has = first + second + part(before) + part(after);
            let at = 2.5 - has;
            if (0.0..=1.0).contains(&at) {
                return f64::from(at);
            }
        }
        if first <= 0.5 && second >= 0.5 && second - first > 0.05 {
            f64::from((0.5 - first) / (second - first)).clamp(0.02, 0.98)
        } else {
            0.5
        }
    }

    /// The corner of the picture that is in a square, or the point where an
    /// edge meets the side of the picture.
    fn corner(&self, square: usize, from: usize, to: usize) -> Option<Point> {
        let is_side = |side: usize| {
            let (left, right) = self.hands(Step { square, from: side });
            let of = &self.regions.of;
            (of[left] == OUTSIDE) != (of[right] == OUTSIDE)
        };
        let middle = self
            .middle(square)
            .toward(self.middle(square + self.regions.wide + 1), 0.5);
        let across = |side: usize| self.mark(Step { square, from: side }).at;
        match (is_side(from), is_side(to)) {
            (true, true) if (from + to) % 2 == 1 => Some(middle),
            (true, false) | (false, true) => {
                let inner = across(if is_side(from) { to } else { from });
                Some(if self.is_flat_side(square) {
                    Point::new(inner.x, middle.y)
                } else {
                    Point::new(middle.x, inner.y)
                })
            }
            _ => None,
        }
    }

    /// Whether the side of the picture runs from left to right in a square.
    fn is_flat_side(&self, square: usize) -> bool {
        let of = &self.regions.of;
        let wide = self.regions.wide;
        (of[square] == OUTSIDE) == (of[square + 1] == OUTSIDE)
            && (of[square + wide] == OUTSIDE) == (of[square + wide + 1] == OUTSIDE)
    }
}
