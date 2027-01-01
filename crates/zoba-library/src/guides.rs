//
//  Zoba
//  guides.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What agents can read about designing with Zoba, by topic.

use std::sync::LazyLock;

use crate::sheet::{Brief, Sheet, fits};

/// What a guide is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shelf {
    /// How Zoba works.
    Basics,
    /// How to do something well, whatever is being made.
    Craft,
    /// How to go about one kind of thing.
    Jobs,
}

impl Shelf {
    /// Every one, in the order to list them.
    pub const ALL: [Self; 3] = [Self::Basics, Self::Craft, Self::Jobs];

    /// Its name for people.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Basics => "How Zoba works",
            Self::Craft => "Doing it well",
            Self::Jobs => "What is being made",
        }
    }
}

/// Something to read before doing something.
#[derive(Clone, Debug)]
pub struct Guide {
    /// What it is asked for by.
    pub name: &'static str,
    /// Its name for people.
    pub title: &'static str,
    /// What is in it, in a line.
    pub about: &'static str,
    /// Where it belongs.
    pub shelf: Shelf,
    /// What it says.
    pub text: &'static str,
    /// Guides that are worth reading along with it.
    pub with: Vec<&'static str>,
    /// Other names people look for it under.
    also: Vec<&'static str>,
    /// Words in a brief that ask for it.
    words: Vec<&'static str>,
}

/// Lists the files there are.
macro_rules! guides {
    ($($shelf:ident: $($name:literal)+;)+) => {
        &[$($((Shelf::$shelf, $name, include_str!(concat!("../guides/", $name, ".txt")))),+),+]
    };
}

const FILES: &[(Shelf, &str, &str)] = guides!(
    Basics: "drawing" "format" "layout" "components" "themes";
    Craft: "start" "type" "colour" "composition" "pictures" "shaders" "scripts" "charts" "tables"
        "words" "review";
    Jobs: "website" "app" "phone" "slides" "logo" "poster" "code" "tailwind" "responsive" "motion"
        "prototype";
);

impl Guide {
    fn read((shelf, name, text): (Shelf, &'static str, &'static str)) -> Self {
        let sheet = Sheet::read(text);
        Self {
            name,
            title: sheet.fact("title"),
            about: sheet.fact("about"),
            shelf,
            text: sheet.text,
            with: sheet.list("with"),
            also: sheet.list("also"),
            words: sheet.list("words"),
        }
    }

    /// All of them.
    #[must_use]
    pub fn all() -> &'static [Self] {
        static ALL: LazyLock<Vec<Guide>> =
            LazyLock::new(|| FILES.iter().copied().map(Guide::read).collect());
        &ALL
    }

    /// One by its name, or by another that people know it by.
    #[must_use]
    pub fn named(name: &str) -> Option<&'static Self> {
        let name = name.trim().to_lowercase().replace([' ', '_'], "-");
        let name = name.strip_suffix(".md").unwrap_or(&name);
        let all = Self::all();
        let own = all.iter().find(|guide| guide.name == name);
        own.or_else(|| all.iter().find(|guide| guide.also.contains(&name)))
    }

    /// The jobs a brief asks for, best first, and the crafts they need.
    #[must_use]
    pub fn for_brief(brief: &str) -> Vec<&'static Self> {
        let brief = Brief::new(brief);
        let mut found: Vec<(usize, &Self)> = Self::all()
            .iter()
            .map(|guide| (fits(&guide.words, &brief), guide))
            .filter(|(score, _)| *score > 0)
            .collect();
        found.sort_by_key(|(score, guide)| (guide.shelf != Shelf::Jobs, std::cmp::Reverse(*score)));
        found.into_iter().map(|(_, guide)| guide).collect()
    }
}

#[cfg(test)]
#[path = "guides_tests.rs"]
mod tests;
