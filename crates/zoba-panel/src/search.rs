//
//  Zoba
//  search.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Finding things by a few letters of their name.

use std::ops::Range;

/// What somebody is looking for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wanted(Vec<String>);

/// How well something fits, and which letters of its name do.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fit {
    /// More is better.
    pub score: i32,
    /// The bytes of the name that were looked for.
    pub letters: Vec<Range<usize>>,
}

/// One word of a name: where it is, and what it is in small letters.
struct Word {
    range: Range<usize>,
    small: String,
}

/// The words of a name. `billRow` and `bill-row` are both two of them.
fn words(name: &str) -> Vec<Word> {
    let mut all: Vec<Word> = Vec::new();
    let mut before = ' ';
    for (at, letter) in name.char_indices() {
        let end = at + letter.len_utf8();
        let starts = !before.is_alphanumeric()
            || (letter.is_uppercase() && before.is_lowercase())
            || (letter.is_numeric() != before.is_numeric());
        if letter.is_alphanumeric() {
            match all.last_mut().filter(|_| !starts) {
                Some(word) => {
                    word.range.end = end;
                    word.small.extend(letter.to_lowercase());
                }
                None => all.push(Word {
                    range: at..end,
                    small: letter.to_lowercase().collect(),
                }),
            }
        }
        before = letter;
    }
    all
}

/// Where `wanted` is in `name`, whatever the size of the letters.
fn find(name: &str, wanted: &str) -> Option<Range<usize>> {
    let starts = name.char_indices().map(|(at, _)| at);
    starts.into_iter().find_map(|start| {
        let mut left = wanted.chars();
        let mut next = left.next();
        for (at, letter) in name[start..].char_indices() {
            for small in letter.to_lowercase() {
                if next != Some(small) {
                    return None;
                }
                next = left.next();
            }
            if next.is_none() {
                return Some(start..start + at + letter.len_utf8());
            }
        }
        None
    })
}

impl Wanted {
    /// What these words look for. All of them have to fit.
    #[must_use]
    pub fn new(words: &str) -> Self {
        let own = words.split_whitespace().map(str::to_lowercase);
        Self(own.collect())
    }

    /// Whether anything fits.
    #[must_use]
    pub fn is_anything(&self) -> bool {
        self.0.is_empty()
    }

    /// How well something fits, by its name and other words for it. `None`
    /// when it doesn't.
    #[must_use]
    pub fn fit(&self, name: &str, others: &str) -> Option<Fit> {
        let own = words(name);
        let others = words(others);
        let mut fit = Fit::default();
        for wanted in &self.0 {
            let (score, letters) = fit_one(wanted, name, &own, &others)?;
            fit.score += score;
            fit.letters.extend(letters);
        }
        if !self.0.is_empty() {
            // Of two that fit as well, the shorter name is meant.
            let long = i32::try_from(name.chars().count()).unwrap_or(i32::MAX);
            fit.score -= long.min(60) / 4;
        }
        fit.letters.sort_by_key(|own| own.start);
        Some(fit)
    }
}

/// How well one word that is looked for fits.
fn fit_one(
    wanted: &str,
    name: &str,
    own: &[Word],
    others: &[Word],
) -> Option<(i32, Vec<Range<usize>>)> {
    // The start of a word counts for more than the middle, and the first word
    // for more than the others.
    if let Some(at) = own.iter().position(|word| word.small.starts_with(wanted)) {
        let word = &own[at];
        let is_whole = word.small == wanted;
        let score = 100 + if at == 0 { 20 } else { 0 } + if is_whole { 15 } else { 0 };
        let found = find(&name[word.range.clone()], wanted)?;
        let start = word.range.start;
        let found = start + found.start..start + found.end;
        return Some((score, Vec::from([found])));
    }
    if let Some(found) = find(name, wanted) {
        return Some((70, vec![found]));
    }
    if others.iter().any(|word| word.small.starts_with(wanted)) {
        return Some((50, Vec::new()));
    }
    first_letters(wanted, own).map(|letters| (40, letters))
}

/// Whether the letters looked for are how the words start one after another,
/// such as `br` in `Bill row`.
fn first_letters(wanted: &str, own: &[Word]) -> Option<Vec<Range<usize>>> {
    if wanted.chars().count() < 2 {
        return None;
    }
    let mut left = own.iter();
    wanted
        .chars()
        .map(|letter| {
            let word = left.find(|word| word.small.starts_with(letter))?;
            // The small letter may be longer than the one that is there.
            let start = word.range.start;
            let own = letter.len_utf8().min(word.range.len());
            Some(start..start + own)
        })
        .collect()
}

/// Everything that fits, the best first, with how it does. Those that fit as
/// well stay in their order.
pub fn best<T>(
    wanted: &Wanted,
    all: impl IntoIterator<Item = T>,
    words: impl Fn(&T) -> (String, String),
) -> Vec<(T, Fit)> {
    let mut found: Vec<(T, Fit)> = all
        .into_iter()
        .filter_map(|one| {
            let (name, others) = words(&one);
            let fit = wanted.fit(&name, &others)?;
            Some((one, fit))
        })
        .collect();
    if !wanted.is_anything() {
        found.sort_by_key(|(_, fit)| std::cmp::Reverse(fit.score));
    }
    found
}

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;
