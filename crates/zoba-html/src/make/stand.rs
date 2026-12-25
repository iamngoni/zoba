//
//  Zoba
//  stand.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! How letters stand in their lines: how high those are, and which letters
//! stand above or below the others.
//!
//! Browsers give letters a box as high as their styles say, and make a line as
//! high as all the boxes in it together. So does Zoba, and each letter keeps
//! the height that it has. But browsers also give each line the height of what
//! it stands in, even when no letter in it is as high, and that has to be given
//! to a letter here.

use std::collections::HashMap;

use zoba_doc::css;

use super::{
    Maker,
    lines::Letters,
    look_of,
    words::{Lines, written},
};
use crate::{read::Metrics, style::Style, tree::Element};

/// How much higher or lower than its share of a paragraph a line may be that is
/// in other letters, as a share of its height.
const ODD: f64 = 0.15;

/// The least height of letters that browsers give none.
const LEAST: f64 = 1.0;

/// A line of letters.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Row {
    /// Where it starts and ends, as far as its letters go.
    pub top: f64,
    pub bottom: f64,
    /// How high the letters are that carry it, without the room around them.
    ink: f64,
    /// How far each of its parts stands above it.
    pub raised: Vec<f64>,
}

/// How the letters of some lines stand in them.
#[derive(Debug, Default)]
pub(super) struct Standing {
    heights: HashMap<usize, f64>,
    /// None for lines without letters.
    pub rows: Vec<Option<Row>>,
}

/// What tells the letters of one text from those of others.
fn key(own: &Letters<'_>) -> usize {
    std::ptr::from_ref(own.text).addr()
}

/// The letters that a line is measured by: the highest that aren't raised.
fn lead<'t, 'a>(
    letters: &'t [Letters<'a>],
    heights: &HashMap<usize, f64>,
) -> Option<&'t Letters<'a>> {
    let rank = |own: &Letters<'_>| {
        let is_blank = written(own).trim().is_empty();
        let high = heights.get(&key(own)).copied().unwrap_or(0.0);
        (!is_blank, !own.is_raised, high, own.slice.rect.h)
    };
    letters.iter().rev().max_by(|a, b| {
        let (a, b) = (rank(a), rank(b));
        let first = (a.0, a.1).cmp(&(b.0, b.1));
        first.then(a.2.total_cmp(&b.2)).then(a.3.total_cmp(&b.3))
    })
}

impl Standing {
    /// How high lines are of some letters.
    pub fn height(&self, own: &Letters<'_>) -> f64 {
        let high = self.heights.get(&key(own)).copied();
        high.unwrap_or(own.slice.rect.h).max(LEAST)
    }

    /// How many of the lines from one on can be in a text with it, and where
    /// the last of those ends.
    pub fn together(&self, from: usize, is_same: impl Fn(usize) -> bool) -> usize {
        let Some(first) = self.rows.get(from).and_then(Option::as_ref) else {
            return 1;
        };
        let (mut count, mut next, mut high) = (1, first.bottom, first.bottom - first.top);
        for (at, row) in self.rows.iter().enumerate().skip(from + 1) {
            let Some(row) = row else {
                // An empty line is as high as the one before it.
                next += high;
                continue;
            };
            high = row.bottom - row.top;
            let is_alike = (row.ink - first.ink).abs() < 0.5;
            let near = if is_alike { 1.0 } else { (high * ODD).max(1.0) };
            if (row.top - next).abs() > near || !is_same(at) {
                break;
            }
            next += high;
            count = at + 1 - from;
        }
        count
    }

    /// Where the letters of some lines start and end.
    pub fn span(&self, from: usize, count: usize) -> Option<(f64, f64)> {
        let mut rows = self.rows.iter().skip(from).take(count).flatten();
        let first = rows.next()?;
        let last = rows.next_back().unwrap_or(first);
        Some((first.top, last.bottom))
    }
}

impl Maker<'_> {
    /// What the browser knows about the font of some letters.
    pub(super) fn metrics(&mut self, style: &Style) -> Metrics {
        let look = look_of(style);
        if let Some(own) = self.metrics.get(&look) {
            return *own;
        }
        let size = style.number("font-size");
        let own = self.reading.metrics(style).unwrap_or(Metrics {
            ascent: size * 0.9,
            line: size * 1.2,
        });
        self.metrics.insert(look, own);
        own
    }

    /// How high a line of letters in some style is.
    pub(super) fn height(&mut self, style: &Style) -> f64 {
        let own = css::length(style.get("line-height"), 16.0);
        own.unwrap_or_else(|| self.metrics(style).line)
    }

    /// Finds out how letters stand in the lines of an element.
    pub(super) fn stand(&mut self, holder: &Element, lines: &Lines<'_>) -> Standing {
        // What styles add has its words beside it, and not in a line of it.
        let usual = (!holder.tag.starts_with("::")).then(|| self.height(&holder.style));
        let mut heights = HashMap::new();
        for own in lines.iter().flat_map(|(letters, _)| letters) {
            if !heights.contains_key(&key(own)) {
                heights.insert(key(own), self.height(&own.text.style));
            }
        }
        let mut leads = Vec::new();
        for (letters, _) in lines {
            let Some(own) = lead(letters, &heights).map(key) else {
                continue;
            };
            leads.push(own);
            if let (Some(own), Some(usual)) = (heights.get_mut(&own), usual) {
                *own = own.max(usual);
            }
        }
        let mut own = Standing {
            heights,
            rows: Vec::new(),
        };
        own.rows = self.rows(lines, &own);
        // Where no style says how high lines are, letters from other fonts than
        // the one that is asked for make them higher.
        let says = css::length(holder.style.get("line-height"), 16.0).is_some();
        if let [Some(first), Some(second), ..] = &own.rows[..]
            && !says
        {
            let high = first.bottom - first.top;
            let more = second.top - first.top - high;
            if more.abs() > 0.5 && more.abs() <= high * 0.2 {
                for key in leads.iter().collect::<std::collections::HashSet<_>>() {
                    if let Some(own) = own.heights.get_mut(key) {
                        *own += more;
                    }
                }
                own.rows = self.rows(lines, &own);
            }
        }
        own
    }

    fn rows(&mut self, lines: &Lines<'_>, own: &Standing) -> Vec<Option<Row>> {
        let rows = lines.iter().map(|(letters, _)| {
            let lead = lead(letters, &own.heights)?;
            let (mut top, mut bottom) = (f64::INFINITY, f64::NEG_INFINITY);
            for part in letters {
                let rect = part.slice.rect;
                let high = own.height(part);
                // Browsers put the room that is left half above the letters,
                // and round it.
                let start = rect.y - ((high - rect.h) / 2.0).floor();
                top = top.min(start);
                bottom = bottom.max(start + high);
            }
            let raised = letters.iter().map(|part| self.raise(part, lead)).collect();
            Some(Row {
                top,
                bottom,
                ink: lead.slice.rect.h,
                raised,
            })
        });
        rows.collect()
    }

    /// How far letters stand above others in their line.
    fn raise(&mut self, own: &Letters<'_>, lead: &Letters<'_>) -> f64 {
        if !own.is_raised && !lead.is_raised {
            return 0.0;
        }
        let mut stands =
            |own: &Letters<'_>| own.slice.rect.y + self.metrics(&own.text.style).ascent.round();
        let raise = stands(lead) - stands(own);
        if raise.abs() < 0.1 { 0.0 } else { raise }
    }
}

#[cfg(test)]
#[path = "stand_tests.rs"]
mod tests;
