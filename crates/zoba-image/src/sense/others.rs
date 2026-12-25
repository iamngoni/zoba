//
//  Zoba
//  others.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What is known about words where the system says nothing about them. It goes by
//! how they are written, and by the words that are in Zoba's own lists.

use super::super::{Class, SPELLED, Sign, american, means, one_of, thing};

/// What is known about words.
pub(crate) struct Sense;

impl Sense {
    pub(crate) const fn new() -> Self {
        Self
    }

    /// A word in small letters, and as Americans write it. There is none for
    /// what looks like a name.
    #[expect(clippy::unused_self, reason = "it knows more elsewhere")]
    pub(crate) fn plain(&self, word: &str) -> Option<String> {
        let word = word.trim_end_matches("'s");
        let lower = word.to_lowercase();
        if means(&lower).is_some() {
            return Some(lower);
        }
        if let Some(own) = american(&lower) {
            return Some(own);
        }
        if word.chars().next().is_some_and(char::is_uppercase) {
            return None;
        }
        let spelled = SPELLED.iter().filter(|(own, _)| lower.contains(own));
        let mut spelled = spelled.map(|(own, american)| lower.replacen(own, american, 1));
        Some(spelled.find(|own| means(own).is_some()).unwrap_or(lower))
    }

    /// What each of these words, which are parts of a text, is in it.
    pub(crate) fn classes(&self, text: &str, words: &[&str]) -> Vec<Class> {
        let class = |word: &&str| {
            let start = word.as_ptr().addr() - text.as_ptr().addr();
            let is_first = text.get(..start).is_some_and(|own| own.trim().is_empty());
            if self.plain(word).is_none() && !is_first {
                Class::Name
            } else if word.len() > 5 && word.ends_with("ing") {
                Class::Verb
            } else if word.chars().all(char::is_alphabetic) {
                Class::Noun
            } else {
                Class::Other
            }
        };
        words.iter().map(class).collect()
    }

    /// What would be seen in a picture of a plain word. There is nothing when
    /// nobody can see it.
    #[expect(clippy::unused_self, reason = "it knows more elsewhere")]
    pub(crate) fn signs(&self, word: &str) -> Vec<Sign> {
        if let Some(things) = means(word) {
            let things = things.split(' ').filter_map(thing);
            return things.map(|own| (own, 1.0)).collect();
        }
        let own = one_of(word).find_map(thing);
        own.map(|own| (own, 1.0)).into_iter().collect()
    }
}
