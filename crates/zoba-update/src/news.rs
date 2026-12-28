//
//  Zoba
//  news.rs
//
//  Created by Ngonidzashe Mangudya on 29/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What is new in each version, in words.
//!
//! `news.json` has all of it, the newest version first. Every Zoba has the one
//! it was made with, and every release comes with its own, so that people can
//! read what is new before it goes in.

use serde::Deserialize;
use serde_json::Value;

use crate::Version;

/// What this Zoba knows.
const OWN: &str = include_str!("../news.json");

/// What is new in one version.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct News {
    /// Which one.
    pub version: Version,
    /// The day it came out, such as `2026-12-29`.
    #[serde(default)]
    pub date: String,
    /// All of it in a sentence.
    #[serde(default)]
    pub about: String,
    /// What wasn't there before.
    #[serde(default)]
    pub new: Vec<Item>,
    /// What was there and is better now.
    #[serde(default)]
    pub better: Vec<Item>,
    /// What else to know about it.
    #[serde(default)]
    pub know: Vec<Item>,
}

/// One thing in it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Item {
    /// What it is called.
    pub title: String,
    /// What there is to say about it.
    pub words: String,
}

impl News {
    /// Everything in it, by what it is.
    #[must_use]
    pub fn parts(&self) -> [(&'static str, &[Item]); 3] {
        [
            ("New", &self.new),
            ("Better", &self.better),
            ("Good to know", &self.know),
        ]
    }
}

/// What is new in this Zoba and in those before it, the newest first.
#[must_use]
pub fn own_news() -> Vec<News> {
    read(OWN.as_bytes())
}

/// Reads all of it. Later versions may say something in another way, and that
/// is left out.
pub(crate) fn read(bytes: &[u8]) -> Vec<News> {
    let all: Vec<Value> = serde_json::from_slice(bytes).unwrap_or_default();
    let news = all.into_iter();
    let mut news: Vec<News> = news
        .filter_map(|own| serde_json::from_value(own).ok())
        .collect();
    news.sort_by_key(|own| std::cmp::Reverse(own.version));
    news
}

#[cfg(test)]
#[path = "news_tests.rs"]
mod tests;
