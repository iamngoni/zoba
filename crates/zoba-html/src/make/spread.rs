//
//  Zoba
//  spread.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! How far apart letters stand, so that words are as wide as on the page.
//!
//! Most of all, that is for a font that takes the place of one Zoba hasn't:
//! its letters are wider or narrower, and headings would break elsewhere. All
//! letters that look the same get the same, so that a design stays even.

use std::{collections::BTreeMap, time::Duration};

use serde_json::json;
use zoba_doc::Shape;
use zoba_file::JsonMap;
use zoba_view::{Studio, Views};

use super::{
    Lens, Maker,
    lettering::{Capitals, capitals},
};
use crate::{settle::laid, style::Style, tree::Text};

/// How much further apart or closer letters stand at most, as a share of their
/// size.
const MOST: f64 = 0.08;

/// What nobody sees.
const LEAST: f64 = 0.002;

/// How much wider or narrower words may be in the font of the page itself.
/// Browsers and Zoba don't round alike.
const SAME: f64 = 0.012;

/// How many letters of a look are enough to tell.
const ENOUGH: usize = 4_000;

/// How long to wait for the fonts of a page.
const PATIENCE: Duration = Duration::from_secs(12);

/// Words on one line, and how wide they are on the page.
type Sample = (String, f64);

/// Everything that makes letters as wide as they are.
pub(super) fn voice(style: &Style) -> String {
    const NAMES: [&str; 10] = [
        "font-family",
        "font-weight",
        "font-style",
        "font-size",
        "letter-spacing",
        "text-transform",
        "font-variation-settings",
        "font-feature-settings",
        "font-variant-numeric",
        "font-variant-caps",
    ];
    NAMES.map(|name| style.get(name)).join("\n")
}

/// Whether a letter is in the font it should be in. Signs and other scripts
/// often come from another one.
const fn is_usual(own: char) -> bool {
    matches!(own, ' '..='\u{24F}' | '\u{2010}'..='\u{2027}' | '\u{20AC}' | '\u{2122}')
}

/// How many letters of a text are in the font it should be in.
pub(super) fn usual(text: &Text) -> usize {
    let own = char::decode_utf16(text.shown.iter().copied()).flatten();
    own.filter(|own| is_usual(*own) && !own.is_whitespace())
        .count()
}

/// Words in the same look.
#[derive(Debug, Default)]
struct Look {
    keys: JsonMap,
    size: f64,
    /// Whether Zoba has the font.
    is_there: bool,
    letters: usize,
    samples: Vec<Sample>,
}

impl Look {
    fn take(&mut self, text: &Text) {
        // Small capitals may be made of others, and lines that reach both sides
        // have wider spaces. Neither says how far apart letters stand.
        let is_odd = capitals(&text.style) != Capitals::None;
        if is_odd || text.style.is("text-align", "justify") {
            return;
        }
        let more = text.style.number("word-spacing");
        for slice in &text.slices {
            if self.letters >= ENOUGH {
                return;
            }
            let Some(units) = text.shown.get(slice.start..slice.end) else {
                continue;
            };
            let words = String::from_utf16_lossy(units);
            // Signs alone are often drawn, and not letters at all.
            let has_letters = words.chars().any(char::is_alphanumeric);
            if !has_letters || !words.chars().all(is_usual) {
                continue;
            }
            self.letters += words.chars().count();
            let gaps = words.chars().filter(|own| *own == ' ').count();
            #[expect(clippy::cast_precision_loss, reason = "a few spaces")]
            let width = slice.rect.w - more * gaps as f64;
            self.samples.push((words, width));
        }
    }

    /// How much further apart letters have to stand, given how wide Zoba sets
    /// all of the samples.
    fn spread(&self, width: f64) -> Option<f64> {
        let wanted: f64 = self.samples.iter().map(|(_, own)| own).sum();
        #[expect(clippy::cast_precision_loss, reason = "a few thousand letters")]
        let room = self.letters as f64 * self.size;
        if room <= 0.0 || wanted <= 0.0 || width <= 0.0 {
            return None;
        }
        let is_near = self.is_there && (width / wanted - 1.0).abs() < SAME;
        let share = ((wanted - width) / room).clamp(-MOST, MOST);
        (share.abs() >= LEAST && !is_near).then_some(share * self.size)
    }
}

/// How wide Zoba sets the samples of each look, one below the other.
fn widths(looks: &[&Look], studio: &Studio) -> Option<Vec<f64>> {
    let texts = looks.iter().map(|look| {
        let words: Vec<&str> = look.samples.iter().map(|(own, _)| own.as_str()).collect();
        (look.keys.clone(), words.join("\n"))
    });
    let texts: Vec<_> = texts.collect();
    let texts: Vec<_> = texts
        .iter()
        .map(|(keys, words)| (keys.clone(), words.as_str()))
        .collect();
    sizes(&texts, studio)
}

/// How wide some words are in Zoba, all of their lines together. None when
/// their fonts don't come.
pub(super) fn sizes(texts: &[(JsonMap, &str)], studio: &Studio) -> Option<Vec<f64>> {
    let texts = texts.iter().map(|(keys, words)| {
        let mut keys = keys.clone();
        keys.insert("type".to_owned(), json!("text"));
        keys.insert("text".to_owned(), json!(words));
        keys
    });
    let all = json!({"type": "frame", "layout": "column", "children": texts.collect::<Vec<_>>()});
    let laid = laid(&all, &Views::new(studio), PATIENCE)?;
    let texts: Vec<_> = laid.node.children.iter().collect();
    Some(studio.each(&texts, |artist, node| {
        let Shape::Text(words) = &node.shape else {
            return 0.0;
        };
        let set = artist.set(words, None);
        let width = |own: &zoba_draw::Line| f64::from(own.width) + f64::from(own.trail);
        set.lines.iter().map(width).sum()
    }))
}

impl Maker<'_> {
    /// Finds out how far apart the letters of each look stand.
    pub(super) fn measure(&mut self, texts: &[&Text]) {
        let mut looks: BTreeMap<String, Look> = BTreeMap::new();
        for text in texts {
            let look = looks.entry(voice(&text.style)).or_insert_with(|| {
                let size = text.style.number("font-size");
                let (keys, is_there) = self.lettering(&text.style, size, Lens::PLAIN);
                Look {
                    keys,
                    size,
                    is_there,
                    ..Look::default()
                }
            });
            look.take(text);
        }
        looks.retain(|_, look| !look.samples.is_empty());
        let all: Vec<&Look> = looks.values().collect();
        let Some(widths) = widths(&all, self.studio) else {
            return;
        };
        let own = looks.iter().zip(widths);
        let own =
            own.filter_map(|((voice, look), width)| Some((voice.clone(), look.spread(width)?)));
        self.spread = own.collect();
    }
}

#[cfg(test)]
#[path = "spread_tests.rs"]
mod tests;
