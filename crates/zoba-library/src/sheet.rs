//
//  Zoba
//  sheet.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A text with a few facts above it, which is how guides and looks are kept:
//!
//! ```text
//! title: Ledger
//! feels: calm, exact
//! ---
//! Rows and rules carry it.
//! ```

/// A text and the facts above it.
#[derive(Clone, Debug)]
pub(crate) struct Sheet {
    facts: Vec<(&'static str, &'static str)>,
    /// What comes under them.
    pub text: &'static str,
}

impl Sheet {
    pub fn read(text: &'static str) -> Self {
        let (facts, text) = text.split_once("\n---\n").unwrap_or(("", text));
        let facts = facts.lines().filter_map(|line| line.split_once(':'));
        Self {
            facts: facts
                .map(|(name, fact)| (name.trim(), fact.trim()))
                .collect(),
            text: text.trim(),
        }
    }

    /// A fact by its name, or nothing.
    pub fn fact(&self, name: &str) -> &'static str {
        let found = self.facts.iter().find(|(own, _)| *own == name);
        found.map_or("", |(_, fact)| fact)
    }

    /// A fact with commas in it, in pieces.
    pub fn list(&self, name: &str) -> Vec<&'static str> {
        let pieces = self.fact(name).split(',').map(str::trim);
        pieces.filter(|piece| !piece.is_empty()).collect()
    }
}

/// How well some words fit a brief: how many of them are in it. Words that are
/// part of a longer one don't count, but `poster` is in `posters`.
pub(crate) fn fits(words: &[&str], brief: &Brief) -> usize {
    words.iter().filter(|word| brief.has(word)).count()
}

/// What somebody wants, in small letters with a space around every word.
pub(crate) struct Brief(String);

impl Brief {
    pub fn new(text: &str) -> Self {
        let mut own = String::from(" ");
        for letter in text.chars() {
            if letter.is_alphanumeric() {
                own.extend(letter.to_lowercase());
            } else if !own.ends_with(' ') {
                own.push(' ');
            }
        }
        if !own.ends_with(' ') {
            own.push(' ');
        }
        Self(own)
    }

    fn has(&self, word: &str) -> bool {
        let word = Self::new(word).0;
        let word = word.trim_end();
        ["", "s", "es"]
            .iter()
            .any(|end| self.0.contains(&format!("{word}{end} ")))
    }
}

#[cfg(test)]
#[path = "sheet_tests.rs"]
mod tests;
