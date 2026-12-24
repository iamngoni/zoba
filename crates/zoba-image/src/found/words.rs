//
//  Zoba
//  words.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What somebody looks for, in the words that say it.

use std::fs;

/// Words that say nothing about a picture.
const EMPTY: [&str; 34] = [
    "a",
    "an",
    "the",
    "some",
    "this",
    "that",
    "these",
    "those",
    "photo",
    "photos",
    "photograph",
    "photography",
    "picture",
    "pictures",
    "image",
    "images",
    "stock",
    "style",
    "quality",
    "high",
    "is",
    "are",
    "very",
    "its",
    "their",
    "his",
    "her",
    "there",
    "one",
    "shot",
    "close-up",
    "closeup",
    "background",
    "view",
];

/// Words between what it is and what is said about that.
const BETWEEN: [&str; 40] = [
    "of", "on", "in", "at", "with", "and", "or", "for", "to", "by", "from", "near", "under",
    "over", "behind", "against", "during", "through", "beside", "next", "while", "inside", "into",
    "as", "above", "below", "between", "around", "across", "along", "without", "before", "after",
    "outside", "among", "onto", "beneath", "where", "who", "which",
];

/// How much of what is looked for a picture has to be about, when that is only
/// a few words.
const FITS: f64 = 0.55;

/// The same for a whole sentence, which no picture says all of.
const FITS_LONG: f64 = 0.4;

/// What is looked for.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Words<'a> {
    /// All words that say something.
    pub(super) all: Vec<&'a str>,
    /// The word each part of the sentence is about. The first one is what the
    /// picture shows.
    heads: Vec<&'a str>,
    /// How many words the first part has.
    first: usize,
    /// The words that aren't in a dictionary, such as the names of places.
    /// They say most about what is meant.
    names: Vec<&'a str>,
}

/// The dictionary every Mac has.
const DICTIONARY: &str = "/usr/share/dict/words";

/// Words that aren't in it, because it is old, and still say little.
const COMMON: [&str; 14] = [
    "laptop",
    "smartphone",
    "phone",
    "app",
    "website",
    "online",
    "tv",
    "laptops",
    "startup",
    "coworking",
    "takeaway",
    "minimalist",
    "cosy",
    "selfie",
];

impl<'a> Words<'a> {
    /// Reads what somebody wrote. There is nothing to look for when it says
    /// nothing.
    pub(super) fn of(text: &'a str) -> Option<Self> {
        let mut parts: Vec<Vec<&str>> = vec![Vec::new()];
        for part in text.split([',', ';', ':', '.', '(', ')', '–', '—', '\n']) {
            parts.push(Vec::new());
            let words = part.split(|own: char| !own.is_alphanumeric() && own != '\'' && own != '-');
            for word in words.map(|word| word.trim_matches(['-', '\''])) {
                let lower = word.to_lowercase();
                if BETWEEN.contains(&&*lower) {
                    parts.push(Vec::new());
                } else if !word.is_empty()
                    && !EMPTY.contains(&&*lower)
                    && let Some(part) = parts.last_mut()
                {
                    part.push(word);
                }
            }
        }
        parts.retain(|part| !part.is_empty());
        let first = parts.first()?.len();
        let heads = parts.iter().filter_map(|part| head(part)).take(4).collect();
        let all: Vec<_> = parts.concat().into_iter().take(12).collect();
        let names = names(&all, &fs::read_to_string(DICTIONARY).unwrap_or_default());
        Some(Self {
            first: first.min(all.len()),
            all,
            heads,
            names,
        })
    }

    /// Whether one of these words is there.
    pub(super) fn has(&self, words: &[&str]) -> bool {
        let mut own = self.all.iter().flat_map(|word| split(word));
        own.any(|own| words.contains(&&*own))
    }

    /// Ways to ask for it, for places that only find what has every word. The
    /// one that says most comes first.
    pub(super) fn ways(&self) -> Vec<Vec<&'a str>> {
        let head = self.heads[0];
        let first = &self.all[..self.first];
        let mut ways = Vec::new();
        // Nothing has all the words of a long sentence.
        if self.all.len() <= 4 {
            ways.push(self.all.clone());
        }
        if first.len() >= 2 {
            ways.push(first[first.len() - 2..].to_vec());
        }
        // Of a sentence, what it is about says more than any two words.
        if self.is_long() {
            ways.push(vec![head]);
        }
        for other in &self.heads[1..] {
            ways.push(vec![head, other]);
        }
        if first.len() >= 3 {
            ways.push(vec![first[0], first[first.len() - 1]]);
            ways.push(first[..2].to_vec());
        }
        ways.push(vec![head]);
        if let Some(name) = self.names.first() {
            // A street somewhere else isn't what is meant.
            for way in &mut ways {
                if !way.iter().any(|word| self.names.contains(word)) {
                    way.insert(0, name);
                }
            }
            ways.push(vec![name]);
        }
        let mut known: Vec<Vec<&str>> = Vec::new();
        for way in ways {
            if !known.contains(&way) {
                known.push(way);
            }
        }
        known.truncate(5);
        known
    }

    /// The one way for a place that can only be asked once.
    pub(super) fn short(&self) -> Vec<&'a str> {
        let mut ways = self.ways();
        ways.swap_remove(0)
    }

    /// How much of it something is about, from 0 to 1. What a title says
    /// counts for more than what is said elsewhere.
    pub(super) fn fit(&self, title: &str, about: &str) -> f64 {
        let (title, about) = (split(title), split(about));
        // What a sentence is about counts for as much as half of the rest.
        #[expect(clippy::cast_precision_loss, reason = "a few words")]
        let main = (self.all.len() as f64 / 2.0).max(1.0);
        let main = if self.is_long() { main } else { 1.0 };
        let (mut sum, mut whole) = (0.0, 0.0);
        for word in &self.all {
            let weight = match *word {
                word if self.names.contains(&word) => main.max(3.0),
                word if word == self.heads[0] => main,
                _ => 1.0,
            };
            let parts = split(word);
            let is_in = |all: &[String]| {
                let mut parts = parts.iter();
                parts.all(|part| all.iter().any(|own| is_like(own, part)))
            };
            whole += weight;
            if is_in(&title) {
                sum += weight;
            } else if is_in(&about) {
                sum += weight * 0.8;
            }
        }
        sum / whole
    }

    /// Whether something with such a fit is what was meant.
    pub(super) fn is_met_by(&self, fit: f64) -> bool {
        fit >= if self.is_long() { FITS_LONG } else { FITS }
    }

    const fn is_long(&self) -> bool {
        self.all.len() > 4
    }
}

/// The word that says what a few words are about: the last one, except for what
/// it is doing.
fn head<'a>(part: &[&'a str]) -> Option<&'a str> {
    let is_doing = |word: &&&str| word.len() > 5 && word.ends_with("ing");
    let named = part.iter().rev().find(|word| !is_doing(word));
    named.or(part.last()).copied()
}

/// Those that a dictionary, which has a word in each line, doesn't know.
fn names<'a>(words: &[&'a str], dictionary: &str) -> Vec<&'a str> {
    if dictionary.is_empty() {
        return Vec::new();
    }
    let plain = |word: &str| word.trim_end_matches("'s").to_lowercase();
    let mut unknown: Vec<(&str, String)> = words.iter().map(|word| (*word, plain(word))).collect();
    unknown.retain(|(_, own)| {
        own.chars().all(char::is_alphabetic) && own.len() > 2 && !COMMON.contains(&&**own)
    });
    for known in dictionary.lines() {
        // Endings such as those of "shelves" and "laughing" are none of its.
        let start = known.trim_end_matches(['e', 'y', 'f']);
        unknown.retain(|(_, own)| {
            let rest = own.strip_prefix(start).filter(|_| known.len() > 2);
            !rest.is_some_and(is_ending)
        });
    }
    unknown.into_iter().map(|(word, _)| word).collect()
}

/// Whether it is what a word ends with when there are several, or when
/// something is done.
fn is_ending(rest: &str) -> bool {
    const ENDINGS: [&str; 14] = [
        "", "s", "es", "ies", "ves", "ing", "ed", "er", "ers", "est", "ly", "e", "y", "f",
    ];
    let doubled = rest.get(1..).filter(|rest| rest.len() > 1);
    ENDINGS.contains(&rest) || doubled.is_some_and(|rest| ENDINGS[5..].contains(&rest))
}

/// The words of a text, in small letters.
pub(super) fn split(text: &str) -> Vec<String> {
    let words = text.split(|own: char| !own.is_alphanumeric());
    let words = words.filter(|word| !word.is_empty());
    words.map(str::to_lowercase).collect()
}

/// Whether two words are the same but for their ending.
fn is_like(one: &str, other: &str) -> bool {
    let (short, long) = if one.len() < other.len() {
        (one, other)
    } else {
        (other, one)
    };
    let more = long.len() - short.len();
    long.starts_with(short) && (more <= 1 || (more <= 3 && short.chars().count() >= 4))
}

#[cfg(test)]
#[path = "words_tests.rs"]
mod tests;
