//
//  Zoba
//  words.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What somebody looks for, in the words that say it.

use std::{collections::HashMap, mem};

use crate::{
    look::THINGS,
    sense::{Class, Sense, Sign, alike, pair},
};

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

/// How many words are read.
const MOST: usize = 12;

/// How many ways of asking are worth trying.
const WAYS: usize = 5;

/// What is looked for.
#[derive(Debug, PartialEq)]
pub(super) struct Words<'a> {
    /// All words that say something.
    pub(super) all: Vec<&'a str>,
    /// The same as the Mac knows them.
    plain: Vec<String>,
    /// The word each part of the sentence is about. The first one is what the
    /// picture shows.
    heads: Vec<&'a str>,
    /// How many words the first part has.
    first: usize,
    /// Whether the last two words of the first part only mean something
    /// together, such as "living room".
    is_pair: bool,
    /// Names, and words so rare that they say most about what is meant.
    names: Vec<&'a str>,
}

/// What somebody has said about a picture.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Said<'a> {
    pub(super) title: &'a str,
    /// Single words for it, and the names of what it belongs to.
    pub(super) kinds: &'a str,
    /// Whole sentences, which mention a lot that hardly matters.
    pub(super) about: &'a str,
}

impl<'a> Words<'a> {
    /// Reads what somebody wrote. There is nothing to look for when it says
    /// nothing.
    pub(super) fn of(text: &'a str) -> Option<Self> {
        // Each word, and whether it starts something new.
        let mut all: Vec<(bool, &str)> = Vec::new();
        for part in text.split([',', ';', ':', '.', '(', ')', '–', '—', '\n']) {
            let mut starts = true;
            let words = part.split(|own: char| !own.is_alphanumeric() && own != '\'' && own != '-');
            for word in words.map(|word| word.trim_matches(['-', '\''])) {
                let lower = word.to_lowercase();
                if BETWEEN.contains(&&*lower) {
                    starts = true;
                } else if !word.is_empty() && !EMPTY.contains(&&*lower) {
                    all.push((mem::take(&mut starts), word));
                }
            }
        }
        all.truncate(MOST);
        let words: Vec<&str> = all.iter().map(|(_, word)| *word).collect();
        let sense = Sense::new();
        let classes = sense.classes(text, &words);
        let plain = words.iter().map(|word| {
            let own = sense.plain(word);
            own.unwrap_or_else(|| word.to_lowercase())
        });
        let plain: Vec<String> = plain.collect();
        let mut parts: Vec<Vec<(&str, Class)>> = Vec::new();
        for ((starts, word), class) in all.iter().zip(&classes) {
            match parts.last_mut() {
                Some(part) if !starts && !is_deed(part) => part.push((word, *class)),
                _ => parts.push(vec![(word, *class)]),
            }
        }
        let first = parts.first()?;
        let main = &plain[first.len().saturating_sub(2)..first.len()];
        let names = words.iter().zip(&classes);
        let names = names.filter(|(_, class)| **class == Class::Name);
        Some(Self {
            first: first.len(),
            is_pair: matches!(main, [one, two] if pair(one, two).is_some()),
            heads: parts.iter().filter_map(|part| head(part)).take(4).collect(),
            names: names.map(|(word, _)| *word).collect(),
            all: words,
            plain,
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
        let first = &self.all[..self.first];
        let (head, others) = (self.heads[0], &self.heads[1..]);
        // What it is, and what is said about that right before it.
        let main = &first[first.len().saturating_sub(2)..];
        let mut ways = Vec::new();
        // Hardly anything has all the words of a longer sentence.
        if self.all.len() <= 3 || (others.is_empty() && self.all.len() == 4) {
            ways.push(self.all.clone());
        }
        if let Some(other) = others.first() {
            if self.is_pair {
                ways.push([main, &[*other]].concat());
            } else {
                ways.push(vec![head, other]);
            }
        }
        ways.push(main.to_vec());
        ways.extend(others.iter().skip(1).map(|other| vec![head, other]));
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
            let is_same = |known: &Vec<&str>| {
                known.len() == way.len() && known.iter().all(|word| way.contains(word))
            };
            if !known.iter().any(is_same) {
                known.push(way);
            }
        }
        known.truncate(WAYS);
        known
    }

    /// The one way for a place that can only be asked a few times a day.
    pub(super) fn short(&self) -> Vec<&'a str> {
        let mut ways = self.ways();
        let short = ways.iter().position(|way| way.len() <= 2);
        ways.swap_remove(short.unwrap_or(0))
    }

    /// How much a word matters. What it is about counts for as much as half of
    /// the rest, and a name for even more.
    fn weight(&self, word: &str) -> f64 {
        #[expect(clippy::cast_precision_loss, reason = "a few words")]
        let main = (self.all.len() as f64 / 2.0).max(1.0);
        match word {
            word if self.names.contains(&word) => main.max(3.0),
            word if word == self.heads[0] => main,
            _ => 1.0,
        }
    }

    /// How much of it something is about, from 0 to 1.
    pub(super) fn fit(&self, said: Said) -> f64 {
        let words = |text| split(text).into_iter().map(alike).collect::<Vec<_>>();
        let [title, kinds, about] = [said.title, said.kinds, said.about].map(words);
        let (mut sum, mut whole) = (0.0, 0.0);
        for word in &self.all {
            let weight = self.weight(word);
            let parts = words(word);
            let is_in = |all: &[String]| {
                let mut parts = parts.iter();
                parts.all(|part| all.iter().any(|own| is_like(own, part)))
            };
            whole += weight;
            sum += weight
                * if is_in(&title) {
                    1.0
                } else if is_in(&kinds) {
                    0.9
                } else if !is_in(&about) {
                    0.0
                } else if *word == self.heads[0] {
                    // It would be odd if only the small print said so.
                    0.5
                } else {
                    0.7
                };
        }
        sum / whole
    }

    /// Whether a title names what this is about.
    pub(super) fn are_about(&self, title: &str) -> bool {
        let head = alike(self.heads[0].to_lowercase());
        let mut title = split(title).into_iter().map(alike);
        title.any(|own| is_like(&own, &head))
    }

    /// Whether something with such a fit is what was meant.
    pub(super) fn is_met_by(&self, fit: f64) -> bool {
        fit >= if self.is_long() { FITS_LONG } else { FITS }
    }

    const fn is_long(&self) -> bool {
        self.all.len() > 4
    }

    /// What a Mac would see in a picture of it.
    pub(super) fn signs(&self) -> Signs {
        if THINGS.is_empty() {
            // Nobody will look at the pictures.
            return Signs::default();
        }
        let sense = Sense::new();
        let count = self.all.len();
        let both = |at: usize| {
            let other = self.plain.get(at + 1).filter(|_| at + 1 != self.first)?;
            pair(&self.plain[at], other)
        };
        let all = (0..count).map(|at| {
            let word = self.all[at];
            let pair = both(at).or_else(|| both(at.checked_sub(1)?));
            let signs = match pair {
                Some(own) => vec![(own, 1.0)],
                None if self.names.contains(&word) => Vec::new(),
                None => sense.signs(&self.plain[at]),
            };
            Sought {
                weight: self.weight(word),
                is_main: word == self.heads[0],
                signs,
            }
        });
        Signs(all.filter(|own| !own.signs.is_empty()).collect())
    }
}

/// What a Mac would see in a picture of what is looked for.
#[derive(Debug, Default)]
pub(super) struct Signs(Vec<Sought>);

/// One word of it.
#[derive(Debug)]
struct Sought {
    weight: f64,
    is_main: bool,
    /// Each of them would do.
    signs: Vec<Sign>,
}

impl Signs {
    /// How much of it the Mac has seen in a picture, from 0 to 1.
    pub(super) fn seen(&self, things: &HashMap<String, f32>) -> f64 {
        let (mut sum, mut whole) = (0.0, 0.0);
        for own in &self.0 {
            whole += own.weight;
            sum += own.weight * f64::from(own.seen(things));
        }
        if whole > 0.0 { sum / whole } else { 0.0 }
    }

    /// Whether there is no trace of what it is about, though the Mac knows what
    /// that looks like.
    pub(super) fn is_missing(&self, things: &HashMap<String, f32>) -> bool {
        let main = self.0.iter().find(|own| own.is_main);
        main.is_some_and(|own| own.seen(things) <= 0.0)
    }
}

impl Sought {
    fn seen(&self, things: &HashMap<String, f32>) -> f32 {
        let seen = self.signs.iter().filter_map(|(name, close)| {
            // It is careful, and what it is only a little sure of is there as
            // well most of the time.
            Some(close * things.get(*name)?.sqrt())
        });
        seen.fold(0.0, f32::max)
    }
}

/// Whether a word says what somebody is doing.
fn is_doing((word, class): (&str, Class)) -> bool {
    word.len() > 5 && word.ends_with("ing") && !matches!(class, Class::Noun | Class::Name)
}

/// Whether the last word says what the one before it is doing. What comes after
/// that is something else.
fn is_deed(part: &[(&str, Class)]) -> bool {
    match part {
        [.., (_, Class::Noun | Class::Name), last] => is_doing(*last),
        _ => false,
    }
}

/// The word that says what a few words are about: the last one, except for what
/// it is doing.
fn head<'a>(part: &[(&'a str, Class)]) -> Option<&'a str> {
    let named = part.iter().rev().find(|own| !is_doing(**own));
    named.or(part.last()).map(|(word, _)| *word)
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
