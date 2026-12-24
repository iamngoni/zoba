//
//  Zoba
//  list.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The font families there are.

use std::{
    collections::HashMap,
    io::Read,
    sync::{Arc, LazyLock},
};

use flate2::read::GzDecoder;
use serde_json::Value as Json;

/// What a family looks like, roughly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Without serifs, such as Inter.
    Sans,
    /// With serifs, such as Lora.
    Serif,
    /// For large words, such as Bebas Neue.
    Display,
    /// Like handwriting, such as Caveat.
    Script,
    /// All letters as wide as each other, such as `JetBrains Mono`.
    Mono,
}

impl Kind {
    const ALL: [(&'static str, &'static str, Self); 5] = [
        ("sans", "Sans Serif", Self::Sans),
        ("serif", "Serif", Self::Serif),
        ("display", "Display", Self::Display),
        ("script", "Handwriting", Self::Script),
        ("mono", "Monospace", Self::Mono),
    ];

    /// A word for it.
    #[must_use]
    pub fn word(self) -> &'static str {
        let same = |(_, _, kind): &&(_, _, Self)| *kind == self;
        Self::ALL.iter().find(same).map_or("", |(word, ..)| word)
    }

    /// What a word such as `mono` or `handwriting` stands for.
    #[must_use]
    pub fn named(word: &str) -> Option<Self> {
        let lower = word.to_lowercase();
        Self::ALL
            .iter()
            .find(|(own, theirs, _)| lower == *own || lower == theirs.to_lowercase())
            .map(|(.., kind)| *kind)
    }
}

/// A family of fonts that can be downloaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Family {
    /// Its name.
    pub name: Arc<str>,
    /// What it looks like.
    pub kind: Kind,
    /// The weights it has.
    pub weights: Vec<u16>,
    /// Whether it has letters that slant.
    pub has_italic: bool,
    /// Whether it can have any weight between its lightest and heaviest.
    pub varies: bool,
}

/// All of the families, the most used first.
pub(crate) struct List {
    families: Vec<Family>,
    /// Where each one is, by the letters of its name.
    places: HashMap<String, usize>,
}

/// Google keeps its icons apart from its other fonts.
const SYMBOLS: [&str; 3] = [
    "Material Symbols Rounded",
    "Material Symbols Outlined",
    "Material Symbols Sharp",
];

impl List {
    /// The families there were when this version of Zoba was made.
    pub fn built_in() -> Self {
        let mut text = String::new();
        let packed: &[u8] = include_bytes!("../assets/families.txt.gz");
        // It is part of Zoba, and the tests read all of it.
        let _ = GzDecoder::new(packed).read_to_string(&mut text);
        Self::read(&text)
    }

    /// Reads one family from each line, and skips what isn't one.
    pub fn read(text: &str) -> Self {
        let families: Vec<_> = text.lines().filter_map(family).collect();
        let mut places = HashMap::with_capacity(families.len());
        for (at, family) in families.iter().enumerate() {
            places.entry(letters(&family.name)).or_insert(at);
        }
        Self { families, places }
    }

    pub fn families(&self) -> &[Family] {
        &self.families
    }

    /// The exact name of a family, for any way people write it: `Geist Sans`,
    /// `Inter Variable` or `IBMPlexMono`.
    pub fn name(&self, asked: &str) -> Option<Arc<str>> {
        let symbols = SYMBOLS
            .iter()
            .find(|name| letters(name) == letters(asked))
            .map(|name| Arc::from(*name));
        symbols.or_else(|| self.find(asked).map(|family| family.name.clone()))
    }

    fn find(&self, asked: &str) -> Option<&Family> {
        let asked = letters(asked);
        let shorter = ["variable", "var", "vf", "sans"]
            .iter()
            .filter_map(|end| asked.strip_suffix(end));
        std::iter::once(&*asked)
            .chain(shorter)
            .find_map(|name| self.places.get(name))
            .map(|at| &self.families[*at])
    }

    /// Families that match some words, best first: those whose names start with
    /// them, then those with a word that does, then any others. Words for a
    /// kind, such as `mono`, count too.
    pub fn search(&self, words: &str, most: usize) -> Vec<Family> {
        let words = words.to_lowercase();
        let words: Vec<_> = words.split_whitespace().collect();
        let whole = letters(&words.join(""));
        let score = |family: &Family| {
            let name = family.name.to_lowercase();
            if whole.is_empty() || letters(&name).starts_with(&whole) {
                return Some(0);
            }
            let mut worst = 1;
            for word in &words {
                let starts = name.split(' ').any(|own| own.starts_with(word));
                worst = worst.max(if starts || Kind::named(word) == Some(family.kind) {
                    1
                } else if name.contains(word) {
                    2
                } else {
                    return None;
                });
            }
            Some(worst)
        };
        let mut found: Vec<_> = self
            .families
            .iter()
            .filter_map(|family| Some((score(family)?, family)))
            .collect();
        found.sort_by_key(|(score, _)| *score);
        let found = found.into_iter().take(most);
        found.map(|(_, family)| family.clone()).collect()
    }
}

/// One of Google's families, however its name is written, as it was when this
/// version of Zoba was made.
#[must_use]
pub fn known(name: &str) -> Option<&'static Family> {
    static LIST: LazyLock<List> = LazyLock::new(List::built_in);
    LIST.find(name)
}

fn family(line: &str) -> Option<Family> {
    let mut parts = line.split('\t');
    let (name, kind, styles) = (parts.next()?, parts.next()?, parts.next()?);
    let mut weights: Vec<u16> = styles
        .split(',')
        .filter_map(|style| style.trim_end_matches('i').parse().ok())
        .collect();
    weights.sort_unstable();
    weights.dedup();
    (!name.is_empty() && !weights.is_empty()).then_some(Family {
        name: name.into(),
        kind: Kind::named(kind)?,
        weights,
        has_italic: styles.contains('i'),
        varies: parts.next() == Some("varies"),
    })
}

/// Google's own list, in the form [`List::read`] takes. `None` when it isn't
/// that list.
pub(crate) fn from_google(list: &[u8]) -> Option<String> {
    let list: Json = serde_json::from_slice(list).ok()?;
    let mut families: Vec<_> = list["familyMetadataList"]
        .as_array()?
        .iter()
        .filter_map(|family| {
            let name = family["family"].as_str()?;
            let kind = Kind::named(family["category"].as_str()?)?;
            let styles: Vec<_> = family["fonts"]
                .as_object()?
                .keys()
                .map(|key| &**key)
                .collect();
            let axes = family["axes"].as_array()?;
            let varies = axes.iter().any(|axis| axis["tag"] == "wght");
            let rank = family["popularity"].as_u64().unwrap_or(u64::MAX);
            let is_plain = |text: &str| !text.contains(['\t', '\n']);
            let is_fine = is_plain(name) && styles.iter().all(|style| is_plain(style));
            is_fine.then(|| {
                let varies = if varies { "varies" } else { "" };
                let line = [name, kind.word(), &styles.join(","), varies].join("\t");
                (rank, line)
            })
        })
        .collect();
    families.sort();
    let lines: Vec<_> = families.into_iter().map(|(_, line)| line).collect();
    // Anything much shorter isn't the list, whatever it says it is.
    (lines.len() > 1000).then(|| lines.join("\n"))
}

/// A name without what people leave out or write in different ways.
fn letters(name: &str) -> String {
    name.chars()
        .filter(|letter| letter.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
#[path = "list_tests.rs"]
mod tests;
