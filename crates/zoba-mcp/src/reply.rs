//
//  Zoba
//  reply.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What a tool answers.

use std::fmt::Display;

/// The most letters a reply has. More than this takes too much of an agent's
/// attention, and Claude Code puts whatever is longer than 50,000 in a file
/// instead of showing it.
pub(crate) const MOST: usize = 48_000;

/// How many tokens a reply with pictures can take. Claude Code refuses one
/// that takes more than 25,000.
const TOKENS: usize = 24_000;

/// How many of those pictures can take.
const SEEN: usize = 18_000;

/// How many pixels an agent sees for each token.
const PIXELS: usize = 750;

/// How many letters there are to a token, at least. IDs and numbers take more
/// of them than words.
const LETTERS: usize = 3;

/// What a tool answers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reply {
    /// Words and pictures, in order.
    pub parts: Vec<Part>,
    /// Whether the tool couldn't do what was asked.
    pub is_error: bool,
}

/// A part of a reply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    /// Words.
    Text(String),
    /// A picture.
    Picture {
        /// The file.
        data: Vec<u8>,
        /// What kind of file it is.
        mime: &'static str,
        /// How many pixels wide and high it is.
        size: (u32, u32),
    },
}

impl Reply {
    /// A reply that says one thing.
    #[must_use]
    pub fn text(text: impl Into<String>) -> Self {
        let mut reply = Self::default();
        reply.say(&text.into());
        reply
    }

    /// Says that something couldn't be done.
    #[must_use]
    pub fn error(text: impl Into<String>) -> Self {
        Self {
            is_error: true,
            ..Self::text(text)
        }
    }

    /// Adds some words on a line of their own.
    pub fn say(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        match self.parts.last_mut() {
            Some(Part::Text(last)) => {
                last.push('\n');
                last.push_str(text);
            }
            _ => self.parts.push(Part::Text(text.to_owned())),
        }
    }

    /// Adds a list under a heading, when there is anything in it.
    pub fn list<T: Display>(&mut self, heading: &str, items: impl IntoIterator<Item = T>) {
        let mut items = items.into_iter().peekable();
        if items.peek().is_some() {
            self.say(heading);
        }
        for item in items {
            self.say(&format!("- {item}"));
        }
    }

    /// Adds a picture.
    pub fn picture(&mut self, data: Vec<u8>, mime: &'static str, size: (u32, u32)) {
        self.parts.push(Part::Picture { data, mime, size });
    }

    /// All of its words.
    #[must_use]
    pub fn words(&self) -> String {
        let words = self.parts.iter().filter_map(|part| match part {
            Part::Text(text) => Some(text.as_str()),
            Part::Picture { .. } => None,
        });
        words.collect::<Vec<_>>().join("\n")
    }

    /// The reply, without what is too much.
    #[must_use]
    pub(crate) fn within_reason(mut self) -> Self {
        let mut seen = 0;
        for part in &mut self.parts {
            let Part::Picture { size: (w, h), .. } = part else {
                continue;
            };
            let side = |side: u32| usize::try_from(side).unwrap_or(usize::MAX);
            let tokens = side(*w).saturating_mul(side(*h)) / PIXELS;
            if seen + tokens <= SEEN || seen == 0 {
                seen += tokens;
                continue;
            }
            *part = Part::Text(
                "This picture was left out, because it is too much to look at together with the \
                 others. Take it by itself, or set `size` to \"overview\"."
                    .to_owned(),
            );
        }
        let mut left = if seen == 0 {
            MOST
        } else {
            MOST.min(TOKENS.saturating_sub(seen) * LETTERS)
        };
        for part in &mut self.parts {
            let Part::Text(text) = part else { continue };
            if text.len() <= left {
                left -= text.len();
                continue;
            }
            let mut end = left;
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            // Half a line helps nobody.
            let end = text[..end].rfind('\n').unwrap_or(end);
            let lost = text.len() - end;
            *text = format!(
                "{}\n… {lost} more letters were left out. Ask for less at a time.",
                &text[..end]
            );
            left = 0;
        }
        self
    }
}

#[cfg(test)]
#[path = "reply_tests.rs"]
mod tests;
