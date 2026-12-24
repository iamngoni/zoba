//
//  Zoba
//  line.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Outlines as SVG path data.

use skia_safe::{Path, PathVerb, Point};

/// How fine a path is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fine {
    /// Three digits after the point.
    Very,
    /// Two, which is enough for letters.
    Enough,
}

/// A path as path data, without more digits than anybody can see.
pub(crate) fn data(path: &Path, fine: Fine) -> String {
    let mut line = Line {
        out: String::new(),
        parts: match fine {
            Fine::Very => 1_000.0,
            Fine::Enough => 100.0,
        },
        now: Place::default(),
        start: None,
    };
    let mut points = path.points().iter().copied();
    let mut weights = path.conic_weights().iter().copied();
    let mut last = Point::default();
    let mut first = Point::default();
    for verb in path.verbs() {
        let mut next = || points.next().unwrap_or_default();
        match verb {
            PathVerb::Move => {
                last = next();
                first = last;
                line.start = Some(last);
            }
            PathVerb::Line => {
                last = next();
                line.straight(last);
            }
            PathVerb::Quad => {
                let bend = next();
                last = next();
                line.bent('Q', &[bend, last]);
            }
            PathVerb::Conic => {
                let bend = next();
                let to = next();
                // Goes through the same middle, the same way.
                let weight = weights.next().unwrap_or(1.0);
                let share = 4.0 * weight / (3.0 * (1.0 + weight));
                let between = |from: Point| from + (bend - from) * share;
                line.bent('C', &[between(last), between(to), to]);
                last = to;
            }
            PathVerb::Cubic => {
                let handles = [next(), next()];
                last = next();
                line.bent('C', &[handles[0], handles[1], last]);
            }
            PathVerb::Close => {
                line.close(first);
                last = first;
            }
        }
    }
    line.out
}

/// A place in as many parts of a unit as are written.
type Place = (i64, i64);

struct Line {
    out: String,
    /// How many parts of a unit are told apart.
    parts: f64,
    now: Place,
    /// Where the next line starts. It is only written when there is one.
    start: Option<Point>,
}

impl Line {
    fn place(&self, point: Point) -> Place {
        #[expect(clippy::cast_possible_truncation, reason = "far less than it holds")]
        let near = |at: f32| (f64::from(at) * self.parts).round() as i64;
        (near(point.x), near(point.y))
    }

    fn number(&self, value: i64) -> String {
        #[expect(clippy::cast_precision_loss, reason = "far less than it holds")]
        let value = value as f64;
        (value / self.parts).to_string()
    }

    fn begin(&mut self) {
        if let Some(start) = self.start.take() {
            self.now = self.place(start);
            let (x, y) = (self.number(self.now.0), self.number(self.now.1));
            self.out.extend(["M", &*x, " ", &*y]);
        }
    }

    fn straight(&mut self, to: Point) {
        self.begin();
        let to = self.place(to);
        let (x, y) = (self.number(to.0), self.number(to.1));
        if to.1 == self.now.1 {
            self.out.extend(["H", &*x]);
        } else if to.0 == self.now.0 {
            self.out.extend(["V", &*y]);
        } else {
            self.out.extend(["L", &*x, " ", &*y]);
        }
        self.now = to;
    }

    fn bent(&mut self, how: char, points: &[Point]) {
        self.begin();
        let places: Vec<Place> = points.iter().map(|point| self.place(*point)).collect();
        // A sharp corner of a box is a curve without a length.
        if places.iter().all(|place| *place == self.now) {
            return;
        }
        let words = places
            .iter()
            .map(|(x, y)| format!("{} {}", self.number(*x), self.number(*y)));
        let words: Vec<String> = words.collect();
        self.out.push(how);
        self.out.push_str(&words.join(" "));
        self.now = places.last().copied().unwrap_or(self.now);
    }

    fn close(&mut self, first: Point) {
        if self.start.is_none() && !self.out.is_empty() {
            self.out.push('Z');
        }
        // What follows without a start of its own goes on from there.
        self.now = self.place(first);
        self.start = Some(first);
    }
}

#[cfg(test)]
#[path = "line_tests.rs"]
mod tests;
