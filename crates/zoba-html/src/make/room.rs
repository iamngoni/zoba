//
//  Zoba
//  room.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The room that lines of words have: beside what floats, and in columns that
//! they run through.

use zoba_doc::Rect;

use super::Lens;
use crate::{
    piece::{Flow, Hint, Name, Piece, Side, Track, What},
    tree::Element,
};

/// How far apart two places may be and still be the same.
const NEAR: f64 = 1.0;

/// The columns that words run through, from one into the next: where each
/// starts and ends.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Columns {
    all: Vec<(f64, f64)>,
    gap: f64,
}

impl Columns {
    /// Those of an element, if it has any.
    pub fn of(own: &Element) -> Option<Self> {
        let style = &own.style;
        let count = style.get("column-count").parse::<usize>().ok();
        let least = Some(style.number("column-width")).filter(|own| *own > 0.0);
        if (count.is_none() && least.is_none()) || !style.is("display", "block") {
            return None;
        }
        let room = own.room();
        let gap = match style.get("column-gap") {
            "normal" | "" => style.number("font-size"),
            _ => style.number("column-gap"),
        };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a few columns"
        )]
        let fitting = least.map(|own| ((room.w + gap) / (own + gap)).floor().max(1.0) as usize);
        let count = match (count, fitting) {
            (Some(count), Some(fitting)) => count.min(fitting),
            (Some(own), None) | (None, Some(own)) => own,
            (None, None) => 1,
        };
        let count = count.clamp(1, 100);
        #[expect(clippy::cast_precision_loss, reason = "a few columns")]
        let width = (room.w + gap) / count as f64 - gap;
        #[expect(clippy::cast_precision_loss, reason = "a few columns")]
        let start = |at: usize| (width + gap).mul_add(at as f64, room.x);
        let all = (0..count).map(|at| (start(at), start(at) + width));
        Some(Self {
            all: all.collect(),
            gap,
        })
    }

    /// Which of them a place is in, or closest to.
    fn nth(&self, x: f64) -> usize {
        let away = |(start, end): (f64, f64)| (start - x).max(x - end).max(0.0);
        let all = self.all.iter().enumerate();
        let closest = all.min_by(|(_, a), (_, b)| away(**a).total_cmp(&away(**b)));
        closest.map_or(0, |(at, _)| at)
    }

    fn at(&self, x: f64) -> (f64, f64) {
        self.all[self.nth(x)]
    }

    /// The one that all of a box is in.
    fn holding(&self, own: &Rect) -> Option<usize> {
        let at = self.nth(own.x + own.w / 2.0);
        let (start, end) = self.all[at];
        (own.x >= start - NEAR && own.right() <= end + NEAR).then_some(at)
    }
}

/// What lines have to go around.
#[derive(Clone, Debug, Default)]
pub(super) struct Room {
    columns: Option<Columns>,
    /// What floats, with the space around it, and whether at the left.
    floats: Vec<(Rect, bool)>,
}

impl Room {
    /// What the lines in an element have to go around, if that is up to it
    /// alone.
    pub fn of(own: &Element, holder: Option<&Element>) -> Option<Self> {
        let columns = Columns::of(own);
        let style = &own.style;
        let is_spread = |own: &Element| {
            let display = own.style.get("display");
            display.contains("flex") || display.contains("grid")
        };
        let is_alone = columns.is_some()
            || style.clips()
            || style.is_free()
            || !style.is("float", "none")
            || style.is("column-span", "all")
            || !matches!(style.get("display"), "block" | "inline" | "list-item")
            || holder.is_none_or(is_spread);
        is_alone.then_some(Self {
            columns,
            floats: Vec::new(),
        })
    }

    /// Adds something that floats.
    pub fn float(&mut self, own: &Element) {
        let side = |name: &str| own.style.number(&format!("margin-{name}"));
        let rect = Rect::new(
            own.rect.x - side("left"),
            own.rect.y - side("top"),
            own.rect.w + side("left") + side("right"),
            own.rect.h + side("top") + side("bottom"),
        );
        let is_left = matches!(own.style.get("float"), "left" | "inline-start");
        self.floats.push((rect, is_left));
    }

    /// Where a line starts and ends at most, in something with this `room`.
    pub fn band(&self, room: &Rect, line: &Rect) -> (f64, f64) {
        let (mut left, mut right) = (room.x, room.right());
        if let Some(columns) = &self.columns {
            // What goes on in the next column is as far from its sides.
            let own = columns.at(line.x + line.w / 2.0);
            left = own.0 + (room.x - columns.at(room.x).0).max(0.0);
            right = own.1 - (columns.at(room.right()).1 - room.right()).max(0.0);
        }
        let usual = (left, right);
        for (own, is_left) in &self.floats {
            let is_beside = own.y < line.bottom() - NEAR && own.bottom() > line.y + NEAR;
            if !is_beside || own.right() < left || own.x > right {
                continue;
            }
            if *is_left {
                left = left.max(own.right());
            } else {
                right = right.min(own.x);
            }
        }
        // Words that are elsewhere have nothing to do with all this.
        let is_in = left <= line.x + NEAR && right >= line.right() - NEAR;
        let is_out = usual.0 > line.x + NEAR || usual.1 < line.right() - NEAR;
        if is_in || is_out {
            (left, right)
        } else {
            usual
        }
    }

    /// The parts of something that runs through columns, with those of each
    /// column together. As they are when there are none.
    pub fn columned(
        &self,
        pieces: Vec<Piece>,
        own: &Element,
        lens: Lens,
    ) -> (Vec<Piece>, Option<Flow>) {
        let Some(columns) = &self.columns else {
            return (pieces, None);
        };
        let room = lens.rect(&own.room());
        let seen = |own: f64| own.mul_add(lens.scale, lens.x);
        let all = columns.all.iter();
        let columns = Columns {
            all: all.map(|(start, end)| (seen(*start), seen(*end))).collect(),
            gap: columns.gap * lens.scale,
        };
        let mut all: Vec<Vec<Piece>> = vec![Vec::new(); columns.all.len()];
        let mut others = Vec::new();
        let mut rest = pieces;
        rest.reverse();
        while let Some(mut own) = rest.pop() {
            // A browser only tells where the first part of a box is.
            let reach = if own.is_bare() {
                around(own.kids())
            } else {
                None
            };
            match columns.holding(&reach.unwrap_or(own.rect)) {
                Some(at) if !own.is_free => all[at].push(own),
                None if own.is_bare() && !own.is_free && !own.kids().is_empty() => {
                    if let What::Holds(kids) = own.what {
                        rest.extend(kids.into_iter().rev());
                    }
                }
                _ => {
                    // Something across several of them.
                    own.is_free = true;
                    others.push(own);
                }
            }
        }
        while all.last().is_some_and(Vec::is_empty) {
            all.pop();
        }
        for (own, (start, end)) in all.into_iter().zip(&columns.all) {
            let bottom = own.iter().map(|own| own.rect.bottom());
            let bottom = bottom.fold(room.y, f64::max);
            others.push(Piece {
                rect: Rect::new(*start, room.y, end - start, bottom - room.y),
                paint: own.iter().map(|own| own.paint).min().unwrap_or(0),
                name: Name::new("Column", 1),
                hint: Hint {
                    w: Side::Fill,
                    ..Hint::default()
                },
                what: What::Holds(own),
                ..Piece::default()
            });
        }
        let tracks = columns.all.iter();
        let tracks = tracks.map(|(start, end)| (Track::Share(1.0), end - start));
        let flow = Flow::Grid {
            columns: tracks.collect(),
            gap: columns.gap,
        };
        (others, Some(flow))
    }
}

/// Where all that can be seen of some pieces is.
fn around(all: &[Piece]) -> Option<Rect> {
    let rects = all.iter().map(|own| match around(own.kids()) {
        Some(inner) if own.is_bare() => inner,
        _ => own.reach(),
    });
    rects.reduce(|all, own| all.union(&own))
}

#[cfg(test)]
#[path = "room_tests.rs"]
mod tests;
