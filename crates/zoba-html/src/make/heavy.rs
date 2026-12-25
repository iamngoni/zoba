//
//  Zoba
//  heavy.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! How heavy letters are in a font that takes the place of one Zoba hasn't, so
//! that words are as dark as on the page.
//!
//! What a font calls 300 says little: one is as thick there as another at 400.
//! So the lines of a few letters are measured in both.

use std::{collections::BTreeMap, ops::Range, time::Duration};

use serde_json::json;
use zoba_doc::{At, Document, Draft};
use zoba_draw::Look;
use zoba_file::Id;
use zoba_image::Pixels;
use zoba_view::{Behind, Studio, Subject, Views, Wish};

use super::Maker;
use crate::{read::Sample, style::Style, tree::Text};

/// Letters with lines in every direction.
const WORDS: &str = "Hamburgefonstiv 0123";

/// How high the letters are that are measured, in pixels. Thin ones take a few.
const HIGH: f64 = 120.0;

/// How much heavier the second sample of a font is.
const MORE: f64 = 100.0;

/// How much thicker or thinner lines may be before anybody sees it.
const SAME: f64 = 0.04;

/// The most fonts that are measured.
const MOST: usize = 12;

/// How long to wait for the fonts of a page.
const PATIENCE: Duration = Duration::from_secs(12);

/// A font as styles ask for it: its families, how heavy it is and whether it
/// slants.
pub(super) type Cut = [String; 3];

pub(super) fn cut_of(style: &Style) -> Cut {
    let set = zoba_doc::css::split(style.get("font-variation-settings"), ',');
    // This wins over the weight that styles ask for.
    let own = set.into_iter().find_map(|own| {
        let own = own.trim().trim_start_matches(['"', '\'']);
        own.strip_prefix("wght")
            .map(|own| own.trim_matches(['"', '\'', ' ']).to_owned())
    });
    [
        style.get("font-family").to_owned(),
        own.unwrap_or_else(|| style.get("font-weight").to_owned()),
        style.get("font-style").to_owned(),
    ]
}

/// How thick the lines of some letters are, in pixels: what is ink, by how
/// long its edges are. They are in some rows of a picture, and `ink` tells how
/// dark a pixel is.
fn thickness(width: usize, rows: Range<usize>, ink: impl Fn(usize, usize) -> f64) -> Option<f64> {
    let (mut all, mut edges) = (0.0, 0.0);
    for y in rows.skip(1) {
        for x in 1..width {
            let own = ink(x, y);
            all += own;
            edges += (own - ink(x - 1, y)).abs() + (own - ink(x, y - 1)).abs();
        }
    }
    (edges > 0.0).then(|| 2.0 * all / edges)
}

/// How thick the lines of a family's letters are at some weights, as Zoba
/// draws them.
fn drawn(studio: &Studio, family: &str, is_italic: bool, size: f64, weights: &[f64]) -> Vec<f64> {
    let page = Id::from_hash("page");
    let doc = Document::new("Page", Id::from_hash("design"), page);
    let mut draft = Draft::new(&doc);
    let mut tops = Vec::new();
    for weight in weights {
        let layer = json!({
            "type": "text", "text": WORDS, "font": family, "size": size, "weight": weight,
            "italic": is_italic, "fill": "#000000",
        });
        tops.extend(draft.insert_json(&page.into(), At::End, &layer));
    }
    let (doc, _) = draft.finish();
    let view = Views::new(studio).settled(&doc, &tops, PATIENCE);
    #[expect(clippy::cast_possible_truncation, reason = "a scale")]
    let wish = Wish {
        scale: Some((HIGH / size) as f32),
        most: 8_000,
        behind: Behind::Nothing,
        ..Wish::default()
    };
    let measured = tops.iter().filter_map(|top| {
        let taken = view.picture(
            &Subject::Alone(vec![(*top).into()]),
            &wish,
            &Look::default(),
        );
        let own = Pixels::of(&taken.ok()?.image).ok()?;
        thickness(own.width, 0..own.height, |x, y| {
            f64::from(own.at(x, y)[3]) / 255.0
        })
    });
    measured.collect()
}

/// How heavy a font has to be for lines as thick as `wanted`, when they are
/// `usual` at `weight`, and `more` when it is heavier.
fn weight(weight: f64, wanted: f64, usual: f64, more: f64) -> Option<f64> {
    let step = more - usual;
    // Many families don't have every weight.
    if (wanted / usual - 1.0).abs() < SAME || step < usual * 0.01 {
        return None;
    }
    let own = weight + (wanted - usual) / step * MORE;
    let own = own
        .clamp(weight - 200.0, weight + 300.0)
        .clamp(100.0, 900.0);
    Some((own / 10.0).round() * 10.0)
}

/// A better weight than `found`, from how thick lines really are there: they
/// don't grow evenly. Each is a weight and how thick lines are at it.
fn nearer(usual: (f64, f64), found: (f64, f64), wanted: f64) -> Option<f64> {
    let share = (wanted - usual.1) / (found.1 - usual.1);
    // Further away than twice as far it is a guess, and no better one.
    let is_known = share.is_finite() && (0.5..=2.0).contains(&share);
    let own = (found.0 - usual.0).mul_add(share, usual.0);
    is_known.then(|| (own.clamp(100.0, 900.0) / 10.0).round() * 10.0)
}

impl Maker<'_> {
    /// How thick the lines of the page's own fonts are.
    fn theirs(&self, cuts: &[(Cut, f64)], texts: &[&Text]) -> Vec<Option<f64>> {
        let samples: Vec<Sample> = cuts
            .iter()
            .map(|(cut, size)| {
                let own = texts.iter().find(|text| cut_of(&text.style) == *cut);
                let style = |name: &str| own.map_or("", |own| own.style.get(name)).to_owned();
                Sample {
                    family: style("font-family"),
                    weight: style("font-weight"),
                    slant: style("font-style"),
                    variation: style("font-variation-settings"),
                    size: *size,
                }
            })
            .collect();
        let none = || vec![None; cuts.len()];
        if samples.is_empty() {
            return none();
        }
        let file = self.reading.sample(&samples, WORDS, HIGH);
        let Some(own) = file.and_then(|file| Pixels::read(&file).ok()) else {
            return none();
        };
        let high = own.height / samples.len();
        (0..samples.len())
            .map(|at| {
                let rows = at * high..(at + 1) * high;
                thickness(own.width, rows, |x, y| {
                    1.0 - f64::from(own.at(x, y)[1]) / 255.0
                })
            })
            .collect()
    }

    /// Finds out how heavy the letters are that take the place of others.
    pub(super) fn weigh(&mut self, texts: &[&Text]) {
        // The size each font is mostly seen at, because many are thicker when
        // they are small.
        let mut sizes: BTreeMap<Cut, BTreeMap<i64, usize>> = BTreeMap::new();
        for text in texts {
            let (family, _) = self.family(&text.style);
            if family.missing.is_some() {
                #[expect(clippy::cast_possible_truncation, reason = "a size in pixels")]
                let size = text.style.number("font-size").round() as i64;
                let own = sizes.entry(cut_of(&text.style)).or_default();
                *own.entry(size).or_default() += text.shown.len();
            }
        }
        let mut cuts: Vec<(Cut, f64)> = Vec::new();
        for (cut, sizes) in sizes {
            let size = sizes.into_iter().max_by_key(|(_, count)| *count);
            #[expect(clippy::cast_precision_loss, reason = "a size in pixels")]
            cuts.extend(
                size.filter(|(own, _)| *own > 0)
                    .map(|(own, _)| (cut, own as f64)),
            );
        }
        cuts.truncate(MOST);
        let theirs = self.theirs(&cuts, texts);
        for ((cut, size), wanted) in cuts.into_iter().zip(theirs) {
            let Some(wanted) = wanted else { continue };
            let own = texts.iter().find(|text| cut_of(&text.style) == cut);
            let Some(own) = own else { continue };
            let (family, _) = self.family(&own.style);
            let usual: f64 = cut[1].parse().unwrap_or(400.0);
            let is_italic = !matches!(cut[2].as_str(), "normal" | "");
            let ours = drawn(
                self.studio,
                &family.name,
                is_italic,
                size,
                &[usual, usual + MORE],
            );
            if let [first, second] = ours[..]
                && let Some(heavy) = weight(usual, wanted, first, second)
            {
                let ours = drawn(self.studio, &family.name, is_italic, size, &[heavy]);
                let heavy = ours.first().map_or(heavy, |own| {
                    nearer((usual, first), (heavy, *own), wanted).unwrap_or(heavy)
                });
                self.heavy.insert(cut, heavy);
            }
        }
    }
}

#[cfg(test)]
#[path = "heavy_tests.rs"]
mod tests;
