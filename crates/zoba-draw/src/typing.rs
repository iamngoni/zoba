//
//  Zoba
//  typing.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Where somebody who types is in text that has been set.
//!
//! A place in a text is the byte it is before. It is always between two
//! characters as people see them, however many letters of a font or bytes of
//! the text those take.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;
use zoba_doc::{Rect, Words};

use crate::text::{SetText, TextBox};

/// How wide a line without letters looks when it is selected, for its height.
const SLIVER: f32 = 0.25;

/// Where the caret stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caret {
    /// The line it is in.
    pub line: usize,
    /// How far across.
    pub x: f64,
    /// How far down it starts.
    pub top: f64,
    /// How tall it is.
    pub height: f64,
}

/// Some letters that belong together, and where they are.
struct Cluster {
    bytes: Range<usize>,
    left: f32,
    right: f32,
    /// Whether it is read from right to left.
    is_back: bool,
}

impl Cluster {
    /// Where one is after this share of it, the way it is read.
    fn spot(&self, share: f32) -> f32 {
        let share = if self.is_back { 1.0 - share } else { share };
        self.left + (self.right - self.left) * share
    }
}

/// The bytes of a line, without the break that ends it.
fn inside(set: &SetText, line: usize, text: &str) -> Range<usize> {
    let bytes = set.lines.get(line).map_or(0..0, |line| line.bytes.clone());
    let words = text.get(bytes.clone()).unwrap_or_default();
    let words = words.strip_suffix('\n').unwrap_or(words);
    let words = words.strip_suffix('\r').unwrap_or(words);
    bytes.start..bytes.start + words.len()
}

fn is_back_letter(letter: char) -> bool {
    matches!(letter, '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}')
}

impl SetText {
    /// The letters of a line in the order they are read in.
    fn clusters(&self, line: usize, text: &str) -> Vec<Cluster> {
        let own = inside(self, line, text);
        let mut all: Vec<Cluster> = Vec::new();
        for glyphs in self.glyphs.iter().filter(|glyphs| glyphs.line == line) {
            let starts = &glyphs.starts;
            let is_back = match (starts.first(), starts.last()) {
                (Some(first), Some(last)) if first != last => first > last,
                (Some(first), _) => {
                    let letter = text.get(*first..).and_then(|rest| rest.chars().next());
                    letter.is_some_and(is_back_letter)
                }
                _ => false,
            };
            let mut at = 0;
            while at < starts.len() {
                let start = starts[at];
                let next = starts[at..].iter().position(|own| *own != start);
                let next = next.map_or(starts.len(), |count| at + count);
                let left = glyphs.at[at].x;
                let right = glyphs.at.get(next).map_or(glyphs.end, |at| at.x);
                if own.contains(&start) {
                    all.push(Cluster {
                        bytes: start..start,
                        left,
                        right: right.max(left),
                        is_back,
                    });
                }
                at = next;
            }
        }
        all.sort_by_key(|cluster| cluster.bytes.start);
        all.dedup_by(|next, first| {
            let is_same = next.bytes.start == first.bytes.start;
            if is_same {
                first.left = first.left.min(next.left);
                first.right = first.right.max(next.right);
            }
            is_same
        });
        let ends: Vec<usize> = all.iter().skip(1).map(|own| own.bytes.start).collect();
        for (cluster, end) in all.iter_mut().zip(ends.into_iter().chain([own.end])) {
            cluster.bytes.end = end;
        }
        all
    }

    /// Every place in a line, and how far across it is before alignment.
    fn stops(&self, line: usize, text: &str) -> Vec<(usize, f32)> {
        let own = inside(self, line, text);
        let clusters = self.clusters(line, text);
        let words = text.get(own.clone()).unwrap_or_default();
        let places: Vec<usize> = words
            .grapheme_indices(true)
            .map(|(at, _)| own.start + at)
            .collect();
        let mut stops = Vec::with_capacity(places.len() + 1);
        for place in &places {
            let holder = clusters.partition_point(|own| own.bytes.start <= *place);
            let x = holder.checked_sub(1).map_or(0.0, |at| {
                let cluster = &clusters[at];
                // Letters that are drawn as one, such as fi, share its width.
                let from = places.partition_point(|own| *own < cluster.bytes.start);
                let to = places.partition_point(|own| *own < cluster.bytes.end);
                let before = places.partition_point(|own| own < place) - from.min(to);
                cluster.spot(share(before, to - from))
            });
            stops.push((*place, x));
        }
        let end = clusters.last().map_or(0.0, |last| last.spot(1.0));
        stops.push((own.end, end));
        stops
    }

    /// The line a place is in. Where a line breaks by itself, the same place
    /// is the end of one and the start of the next: `leans` means the end.
    #[must_use]
    pub fn line_of(&self, place: usize, leans: bool) -> usize {
        let after = self
            .lines
            .partition_point(|line| line.bytes.start <= place)
            .saturating_sub(1);
        let is_start = self
            .lines
            .get(after)
            .is_some_and(|line| line.bytes.start == place);
        if leans && is_start && after > 0 {
            after - 1
        } else {
            after
        }
    }

    /// The places a line starts and ends at.
    #[must_use]
    pub fn ends(&self, words: &Words, line: usize) -> Range<usize> {
        inside(self, line, &words.text())
    }

    /// Where the caret is, in a box of this size.
    #[must_use]
    pub fn caret(&self, words: &Words, (w, h): (f64, f64), place: usize, leans: bool) -> Caret {
        let text = words.text();
        let line = self.line_of(place, leans);
        let shift = self.shift(line, TextBox::new(words, w, h));
        let stops = self.stops(line, &text);
        let x = stops
            .iter()
            .rev()
            .find(|(own, _)| *own <= place)
            .map_or(0.0, |(_, x)| *x);
        let (top, height) = self
            .lines
            .get(line)
            .map_or((0.0, 0.0), |line| (line.top, line.height));
        Caret {
            line,
            x: f64::from(x + shift.x),
            top: f64::from(top + shift.y),
            height: f64::from(height),
        }
    }

    /// The place closest to a point, and whether it is at the end of a line
    /// rather than the start of the next.
    #[must_use]
    pub fn place_at(&self, words: &Words, (w, h): (f64, f64), (x, y): (f64, f64)) -> (usize, bool) {
        let text = words.text();
        let frame = TextBox::new(words, w, h);
        let line = self
            .lines
            .iter()
            .enumerate()
            .position(|(at, line)| y < f64::from(line.top + line.height + self.shift(at, frame).y))
            .unwrap_or(self.lines.len().saturating_sub(1));
        self.place_in(&text, frame, line, x)
    }

    /// The place in a line that is closest to being this far across.
    #[must_use]
    pub fn place_in_line(
        &self,
        words: &Words,
        (w, h): (f64, f64),
        line: usize,
        x: f64,
    ) -> (usize, bool) {
        self.place_in(&words.text(), TextBox::new(words, w, h), line, x)
    }

    fn place_in(&self, text: &str, frame: TextBox, line: usize, x: f64) -> (usize, bool) {
        let shift = f64::from(self.shift(line, frame).x);
        let far = |stop: f32| (f64::from(stop) + shift - x).abs();
        let stops = self.stops(line, text);
        let best = stops
            .iter()
            .min_by(|(_, one), (_, other)| far(*one).total_cmp(&far(*other)));
        let place = best.map_or(0, |(place, _)| *place);
        let next = self.lines.get(line + 1);
        (place, next.is_some_and(|next| next.bytes.start == place))
    }

    /// The boxes behind the letters between two places.
    #[must_use]
    pub fn marked(&self, words: &Words, (w, h): (f64, f64), range: Range<usize>) -> Vec<Rect> {
        let text = words.text();
        let frame = TextBox::new(words, w, h);
        let mut boxes: Vec<Rect> = Vec::new();
        for (at, line) in self.lines.iter().enumerate() {
            if range.start >= line.bytes.end.max(line.bytes.start + 1)
                || range.end <= line.bytes.start
            {
                continue;
            }
            let shift = self.shift(at, frame);
            let (top, height) = (f64::from(line.top + shift.y), f64::from(line.height));
            let mut add = |left: f32, right: f32| {
                let left = f64::from(left + shift.x);
                let right = left.max(f64::from(right + shift.x));
                join(&mut boxes, Rect::new(left, top, right - left, height));
            };
            let clusters = self.clusters(at, &text);
            for cluster in &clusters {
                let own = &cluster.bytes;
                let from = range.start.max(own.start);
                let to = range.end.min(own.end);
                if from >= to {
                    continue;
                }
                let part = |place: usize| {
                    let inner = text.get(own.start..place).unwrap_or_default();
                    let all = text.get(own.clone()).unwrap_or_default();
                    share(inner.graphemes(true).count(), all.graphemes(true).count())
                };
                let (one, other) = (cluster.spot(part(from)), cluster.spot(part(to)));
                add(one.min(other), one.max(other));
            }
            // A break that is selected can be seen, too.
            let end = inside(self, at, &text).end;
            if range.end > end && range.start <= end && line.bytes.end > end {
                let from = clusters.last().map_or(0.0, |last| last.right);
                let sliver = line.height * SLIVER;
                add(from, from + sliver);
            }
        }
        boxes
    }
}

/// Adds a box. One that touches the last on its line, or lies over it, becomes
/// one with it: some emoji are made of parts that stand close to each other.
fn join(boxes: &mut Vec<Rect>, own: Rect) {
    let last = boxes.last_mut().filter(|last| {
        let is_level = (last.y - own.y).abs() < 0.01;
        is_level && own.x < last.right() + 0.01 && own.right() > last.x - 0.01
    });
    match last {
        Some(last) => {
            let right = own.right().max(last.right());
            last.x = last.x.min(own.x);
            last.w = right - last.x;
        }
        None => boxes.push(own),
    }
}

/// A part of a whole, both counted.
fn share(part: usize, whole: usize) -> f32 {
    let count = |own: usize| u16::try_from(own).map_or(f32::from(u16::MAX), f32::from);
    if whole == 0 {
        0.0
    } else {
        count(part) / count(whole)
    }
}

#[cfg(test)]
#[path = "typing_tests.rs"]
mod tests;
