//
//  Zoba
//  words.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Whether words can be read: whole, on top, and not over each other.

use super::{
    Finding, Problem,
    sight::{Sight, Text, Walk, shared},
};

/// Letters smaller than this are hard to read.
const LEAST: f32 = 9.0;

/// How far letters may stick out of their layer before anybody sees it.
const SLACK: f64 = 1.0;

/// Words fainter than this are there for how they look.
const DIM: f32 = 0.4;

/// What people leave behind until the real words come.
const LATIN: &str = "Lorem ipsum";

/// What scripts write when something was missing.
const LEFT_OVER: &[&str] = &["[object Object]", "undefined", "NaN"];

/// A longer text may well be about one of those.
const SHORT: usize = 4;

pub(super) fn look(walk: &Walk<'_>, found: &mut Vec<Finding>) {
    for text in &walk.texts {
        let own: Vec<&Sight<'_>> = walk
            .sights
            .iter()
            .filter(|sight| std::ptr::eq(sight.node, text.node))
            .collect();
        for problem in [too_tall(text, &own), broken(text), out(&own), covered(&own)] {
            found.extend(problem.map(|problem| Finding::new(text.owner, problem)));
        }
        let is_seen = own.iter().any(|sight| sight.covered_by.is_none());
        if is_seen {
            let is_tiny = |sight: &&Sight<'_>| size_of(sight) < LEAST && has_letters(sight);
            if own.iter().any(is_tiny) {
                found.push(Finding::new(text.owner, Problem::Tiny));
            }
            let left = left_over(&text.words.text());
            found.extend(left.map(|left| Finding::new(text.owner, Problem::LeftOver(left))));
        }
    }
    over_each_other(&walk.sights, found);
}

/// How big letters are on the page.
fn size_of(sight: &Sight<'_>) -> f32 {
    let size = sight.words.runs.get(sight.run);
    let size = size.map_or(0.0, |run| run.style.size);
    #[expect(clippy::cast_possible_truncation, reason = "scales are small numbers")]
    let scale = sight.way.scale() as f32;
    size * scale
}

fn has_letters(sight: &Sight<'_>) -> bool {
    let run = sight.words.runs.get(sight.run);
    run.is_some_and(|run| run.text.chars().any(char::is_alphanumeric))
}

fn left_over(text: &str) -> Option<&'static str> {
    if text.contains(LATIN) {
        return Some(LATIN);
    }
    let is_short = text.split_whitespace().count() <= SHORT;
    let mut left = LEFT_OVER.iter().copied();
    left.find(|left| is_short && says(text, left))
}

/// Whether a text says something as words of its own.
fn says(text: &str, what: &str) -> bool {
    let Some(at) = text.find(what) else {
        return false;
    };
    let before = text[..at].chars().next_back();
    let after = text[at + what.len()..].chars().next();
    let is_letter = |letter: Option<char>| letter.is_some_and(char::is_alphanumeric);
    !is_letter(before) && !is_letter(after)
}

/// Lines leave some space above and below their letters, which nobody misses.
/// So it is the letters that have to fit.
fn too_tall(text: &Text<'_>, own: &[&Sight<'_>]) -> Option<Problem> {
    let has = text.node.rect.h;
    if text.setting.size.h <= has + SLACK {
        return None;
    }
    let top = own.iter().map(|sight| sight.letters.y).reduce(f64::min)?;
    let bottom = own
        .iter()
        .map(|sight| sight.letters.bottom())
        .reduce(f64::max)?;
    let fits = top >= -SLACK && bottom <= has + SLACK;
    (!fits && has > 0.0).then(|| Problem::TextTooTall {
        needs: text.setting.size.h,
        has,
        lines: text.setting.lines.len(),
    })
}

/// The first word that is on two lines, though it is only one word.
fn broken(text: &Text<'_>) -> Option<Problem> {
    let words = text.words.text();
    // Chinese, Japanese and Korean break anywhere.
    let is_letter = |letter: char| letter.is_alphanumeric() && letter < '\u{2E80}';
    let breaks = text.setting.lines.windows(2);
    let at = breaks
        .filter(|lines| lines[0].end == lines[1].start)
        .map(|lines| lines[0].end)
        .find(|at| {
            let (before, after) = (words.get(..*at), words.get(*at..));
            let before = before.and_then(|before| before.chars().next_back());
            let after = after.and_then(|after| after.chars().next());
            before.is_some_and(is_letter) && after.is_some_and(is_letter)
        })?;
    let start = words[..at].rfind(char::is_whitespace);
    let start = start.map_or(0, |space| {
        space + words[space..].chars().next().map_or(0, char::len_utf8)
    });
    let end = words[at..].find(char::is_whitespace);
    let word: String = words[start..end.map_or(words.len(), |end| at + end)]
        .chars()
        .take(40)
        .collect();
    Some(Problem::BrokenWord {
        word,
        w: text.node.rect.w,
    })
}

/// Where its words go furthest past the edge of a frame.
fn out(own: &[&Sight<'_>]) -> Option<Problem> {
    let seen = own.iter().filter(|sight| sight.covered_by.is_none());
    let out = seen
        .filter_map(|sight| sight.out)
        .reduce(|most, out| if out.by > most.by { out } else { most })?;
    Some(Problem::TextOut {
        of: out.of.into(),
        side: out.edge,
        by: out.by,
        is_cut: out.is_cut,
    })
}

/// A plain shape over all of its words. Whatever has layers of its own, such
/// as a dialog, is there to cover things.
fn covered(own: &[&Sight<'_>]) -> Option<Problem> {
    let by = own.first()?.covered_by?;
    let is_all = own.iter().all(|sight| sight.covered_by.is_some());
    (is_all && by.is_plain && by.is_beside).then(|| Problem::Covered(by.node.into()))
}

/// Finds words that are drawn over other words.
fn over_each_other(sights: &[Sight<'_>], found: &mut Vec<Finding>) {
    let mut order: Vec<&Sight<'_>> = sights
        .iter()
        .filter(|sight| {
            sight.seen.w > SLACK
                && sight.seen.h > SLACK
                && !sight.is_changed
                && sight.way.is_upright()
                && sight.opacity * ink(sight) > DIM
        })
        .collect();
    order.sort_by(|a, b| a.seen.y.total_cmp(&b.seen.y));
    let mut told: Vec<(*const _, *const _)> = Vec::new();
    for (at, upper) in order.iter().enumerate() {
        for lower in &order[at + 1..] {
            if lower.seen.y >= upper.seen.bottom() {
                break;
            }
            let both = shared(&upper.seen, &lower.seen);
            let is_same = std::ptr::eq(upper.node, lower.node) || {
                // The same words twice make a shadow, or stress some of them.
                let (upper, lower) = (upper.words.text(), lower.words.text());
                upper.contains(lower.trim()) || lower.contains(upper.trim())
            };
            // One of them may be under a dialog there.
            let is_hidden = |sight: &Sight<'_>| {
                let mut over = sight.over.iter().filter(|(_, hides)| *hides);
                over.any(|(over, _)| shared(over, &both) == both)
            };
            let is_small = both.w <= 2.0 || both.h <= 2.0;
            if is_same || is_small || is_hidden(upper) || is_hidden(lower) {
                continue;
            }
            let pair = [upper.owner, lower.owner].map(std::ptr::from_ref);
            let pair = (pair[0].min(pair[1]), pair[0].max(pair[1]));
            if pair.0 == pair.1 || told.contains(&pair) {
                continue;
            }
            told.push(pair);
            found.push(Finding::new(
                lower.owner,
                Problem::TextOnText(upper.owner.into()),
            ));
        }
    }
}

/// How solid the paint of some words is.
fn ink(sight: &Sight<'_>) -> f32 {
    let run = sight.words.runs.get(sight.run);
    let fills = run.map_or(&[][..], |run| &run.style.fills);
    fills
        .iter()
        .map(|fill| match &fill.kind {
            zoba_doc::FillKind::Solid(color) => color.alpha() * fill.opacity,
            _ => fill.opacity,
        })
        .fold(0.0, f32::max)
}

#[cfg(test)]
#[path = "words_tests.rs"]
mod tests;
