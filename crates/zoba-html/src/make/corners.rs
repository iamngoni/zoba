//
//  Zoba
//  corners.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! How round the corners of a box are. In CSS each may be wider than it is
//! high, which no frame can be: then the ground of a box is an outline.

use std::fmt::Write as _;

use serde_json::{Value as Json, json};
use zoba_doc::{
    Rect,
    css::{self, Along},
};

use super::{Lens, look::layer};
use crate::{
    piece::{Piece, What, number},
    style::Style,
    tree::Element,
};

/// A radius that no box is large enough for, which makes its ends round
/// whatever becomes of it.
pub(super) const ROUND: f64 = 999.0;

/// How much wider than high a corner is when one can see it.
const OVAL: f64 = 1.0;

/// How far each corner of a box reaches across and down, from the top left one
/// on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Corners([(f64, f64); 4]);

/// A number as SVGs have them, without more places than anybody can see.
fn place(own: f64) -> f64 {
    (own * 1e3).round() / 1e3
}

impl Corners {
    /// Those of a box that is `rect` large.
    pub fn of(style: &Style, rect: &Rect) -> Self {
        let corner = |name: &str| {
            let own = style.get(&format!("border-{name}-radius"));
            let mut sides = css::split(own, ' ').into_iter();
            let across = sides.next().and_then(Along::read).unwrap_or_default();
            let down = sides.next().and_then(Along::read).unwrap_or(across);
            let own = (across.pixels(rect.w), down.pixels(rect.h));
            // One that is as good as gone along one side is gone.
            if own.0 < 0.05 || own.1 < 0.05 {
                (0.0, 0.0)
            } else {
                own
            }
        };
        let all = ["top-left", "top-right", "bottom-right", "bottom-left"].map(corner);
        Self(all).fitted(rect)
    }

    /// As browsers make them smaller, all by as much, when two have no room
    /// beside each other.
    fn fitted(self, rect: &Rect) -> Self {
        let [a, b, c, d] = self.0;
        let sides = [
            (a.0 + b.0, rect.w),
            (c.0 + d.0, rect.w),
            (a.1 + d.1, rect.h),
            (b.1 + c.1, rect.h),
        ];
        let by = sides
            .into_iter()
            .filter(|(both, room)| both > room)
            .map(|(both, room)| room.max(0.0) / both)
            .fold(1.0, f64::min);
        Self(self.0.map(|own| (own.0 * by, own.1 * by)))
    }

    pub fn is_sharp(&self) -> bool {
        self.0.iter().all(|own| own.0 < 0.05)
    }

    /// Whether any of them isn't round.
    pub fn is_oval(&self) -> bool {
        self.0.iter().any(|own| (own.0 - own.1).abs() > OVAL)
    }

    /// The smallest of them.
    pub fn least(&self) -> f64 {
        self.0
            .iter()
            .fold(f64::MAX, |least, own| least.min(own.0).min(own.1))
    }

    /// Those of a box that is larger on each side by `by`. Corners that aren't
    /// round stay so.
    pub fn grown(&self, by: f64) -> Self {
        Self(self.0.map(|own| {
            if own.0 < 0.05 {
                own
            } else {
                ((own.0 + by).max(0.0), (own.1 + by).max(0.0))
            }
        }))
    }

    /// Those of the room inside of a border, whose sides are as wide as this.
    pub fn inside(&self, sides: [f64; 4]) -> Self {
        let mut at = 0;
        Self(self.0.map(|own| {
            let across = if matches!(at, 0 | 3) {
                sides[3]
            } else {
                sides[1]
            };
            let down = if at < 2 { sides[0] } else { sides[2] };
            at += 1;
            let own = (own.0 - across, own.1 - down);
            if own.0 < 0.05 || own.1 < 0.05 {
                (0.0, 0.0)
            } else {
                own
            }
        }))
    }

    /// The same as frames have them, for a box that is `rect` large. None when
    /// there are none.
    pub fn json(&self, rect: &Rect, scale: f64) -> Option<Json> {
        if self.is_sharp() {
            return None;
        }
        let round = self.0.map(|own| own.0.min(own.1));
        let half = rect.w.min(rect.h) / 2.0;
        if round.iter().all(|own| *own >= half - 0.01) {
            return Some(number(ROUND));
        }
        let round = round.map(|own| own * scale);
        if round.iter().all(|own| (own - round[0]).abs() < 0.05) {
            return Some(number(round[0]));
        }
        Some(json!(round.map(number)))
    }

    /// Whether they make an ellipse of a box.
    pub fn is_ellipse(&self, rect: &Rect) -> bool {
        let near = |a: f64, b: f64| (a - b).abs() < 0.5;
        let is_half = |own: &(f64, f64)| near(own.0 * 2.0, rect.w) && near(own.1 * 2.0, rect.h);
        self.0.iter().all(is_half)
    }

    /// Where a corner's arc has its middle, in a box that is this large, and
    /// how far across and down it reaches from there.
    fn arc(&self, at: usize, (w, h): (f64, f64)) -> ((f64, f64), (f64, f64)) {
        let (rx, ry) = self.0[at];
        let x = if matches!(at, 0 | 3) { rx } else { w - rx };
        let y = if at < 2 { ry } else { h - ry };
        ((x, y), (rx, ry))
    }

    /// The outline of a box that is this large, as the data of an SVG's path.
    pub fn outline(&self, (w, h): (f64, f64)) -> String {
        let mut path = String::new();
        for at in 0..4 {
            let (start, end) = (
                self.point(at, 0.0, (w, h), 0.0),
                self.point(at, 90.0, (w, h), 0.0),
            );
            let _ = write!(
                path,
                "{}{} {}",
                if at == 0 { 'M' } else { 'L' },
                place(start.0),
                place(start.1)
            );
            self.turn(&mut path, at, end, 0.0);
        }
        path.push('Z');
        path
    }

    /// A point on a corner, so many degrees after its start, on a line that is
    /// `inside` of the edge.
    fn point(&self, at: usize, degrees: f64, room: (f64, f64), inside: f64) -> (f64, f64) {
        let ((x, y), (rx, ry)) = self.arc(at, room);
        #[expect(clippy::cast_precision_loss, reason = "one of four")]
        let angle = (180.0 + 90.0 * at as f64 + degrees).to_radians();
        (
            (rx - inside).max(0.0).mul_add(angle.cos(), x),
            (ry - inside).max(0.0).mul_add(angle.sin(), y),
        )
    }

    /// Goes on along a corner to a point on it.
    fn turn(&self, path: &mut String, at: usize, to: (f64, f64), inside: f64) {
        let (rx, ry) = self.0[at];
        if rx - inside > 0.0 && ry - inside > 0.0 {
            let _ = write!(
                path,
                "A{} {} 0 0 1 {} {}",
                place(rx - inside),
                place(ry - inside),
                place(to.0),
                place(to.1)
            );
        }
    }

    /// The line in the middle of a border `width` wide, along `count` sides
    /// from one on: the first is the top. It starts and ends halfway around
    /// the corners.
    pub fn along(&self, room: (f64, f64), width: f64, first: usize, count: usize) -> String {
        let inside = width / 2.0;
        let start = self.point(first, 45.0, room, inside);
        let mut path = format!("M{} {}", place(start.0), place(start.1));
        self.turn(
            &mut path,
            first,
            self.point(first, 90.0, room, inside),
            inside,
        );
        for nth in 1..=count {
            let at = (first + nth) % 4;
            let to = self.point(at, 0.0, room, inside);
            let _ = write!(path, "L{} {}", place(to.0), place(to.1));
            let end = if nth == count { 45.0 } else { 90.0 };
            self.turn(&mut path, at, self.point(at, end, room, inside), inside);
        }
        path
    }
}

/// Gives the ground of an element corners that aren't round. What it holds is
/// cut off there, if the element does that.
pub(super) fn ovaled(own: &Element, corners: &Corners, lens: Lens, piece: &mut Piece) {
    let shaped = |part: &mut Piece, corners: &Corners, rect: &Rect| {
        if corners.is_ellipse(rect) {
            part.set("type", "ellipse");
        } else {
            part.set("type", "path");
            part.set("d", corners.outline((rect.w, rect.h)));
        }
    };
    let shape = |part: &mut Piece| shaped(part, corners, &own.rect);
    let rect = lens.rect(&own.rect);
    match &mut piece.what {
        What::Text(_) => {}
        What::Layer => {
            if piece.keys.get("type").is_some_and(|own| own == "rect") {
                shape(piece);
            }
        }
        What::Box => {
            piece.what = What::Layer;
            piece.clips = false;
            shape(piece);
        }
        What::Holds(kids) => {
            let looks = ["fill", "stroke", "effects"];
            let looks = looks.map(|key| (key.to_owned(), piece.keys.shift_remove(key)));
            let mut ground = layer(own, "path", "Background", rect);
            let keys = looks
                .into_iter()
                .filter_map(|(key, own)| Some((key, own?)))
                .collect::<Vec<_>>();
            let has_look = !keys.is_empty();
            shape(&mut ground);
            ground.keys.extend(keys);
            if std::mem::take(&mut piece.clips) {
                // What a box holds ends where its border begins.
                let sides = own.style.borders();
                let room = Rect::new(
                    own.rect.x + sides[3],
                    own.rect.y + sides[0],
                    own.rect.w - sides[1] - sides[3],
                    own.rect.h - sides[0] - sides[2],
                );
                let mut mask = layer(own, "path", "Mask", lens.rect(&room));
                shaped(&mut mask, &corners.inside(sides), &room);
                mask.set("fill", "#000000");
                mask.set("mask", true);
                mask.paint += 1;
                kids.insert(0, mask);
            }
            if has_look {
                kids.insert(0, ground);
            }
        }
    }
}

#[cfg(test)]
#[path = "corners_tests.rs"]
mod tests;
