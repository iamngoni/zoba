//
//  Zoba
//  shelf.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Shaders and scripts that are ready to use.
//!
//! Each says what it is in the comment it starts with: its name, then a few
//! words about it, then `@for` and where it belongs. What it takes stands
//! where it is declared, so this only has to read it.

use std::sync::LazyLock;

use zoba_doc::did_you_mean;
use zoba_file::Asset;

use crate::sheet::{Brief, fits};

/// What something is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sort {
    /// Behind a section, a screen or a panel.
    Ground,
    /// What a surface is made of.
    Texture,
    /// Over a photograph.
    Photo,
    /// Over what is behind the layer.
    Glass,
    /// What letters and shapes are made of.
    Material,
    /// Over everything in a frame.
    Effect,
    /// Draws layers.
    Script,
}

impl Sort {
    /// Every one, in the order to list them.
    pub const ALL: [Self; 7] = [
        Self::Ground,
        Self::Texture,
        Self::Photo,
        Self::Glass,
        Self::Material,
        Self::Effect,
        Self::Script,
    ];

    const fn word(self) -> &'static str {
        match self {
            Self::Ground => "ground",
            Self::Texture => "texture",
            Self::Photo => "photo",
            Self::Glass => "glass",
            Self::Material => "material",
            Self::Effect => "effect",
            Self::Script => "script",
        }
    }

    /// Its name for people.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Ground => "Grounds",
            Self::Texture => "Textures",
            Self::Photo => "Photographs",
            Self::Glass => "Glass and water",
            Self::Material => "Materials",
            Self::Effect => "Effects",
            Self::Script => "Drawn by scripts",
        }
    }
}

/// Something a shader or script takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Given {
    /// Its name.
    pub name: &'static str,
    /// What it is when nobody says.
    pub usual: &'static str,
    /// The variable it follows instead, in designs that have it. Empty when it
    /// follows none.
    pub variable: &'static str,
    /// Between which numbers it makes sense, or the words to choose from.
    pub range: &'static str,
    /// What it does.
    pub about: &'static str,
}

/// A shader or script that is ready to use.
#[derive(Clone, Debug)]
pub struct Ready {
    /// What it is asked for by.
    pub name: &'static str,
    /// Its name for people.
    pub title: &'static str,
    /// What it looks like, and what it is good for.
    pub about: String,
    /// Where it belongs.
    pub sort: Sort,
    /// What it takes.
    pub takes: Vec<Given>,
    /// All of it.
    pub text: &'static str,
}

/// Lists the files there are.
macro_rules! ready {
    ($folder:literal, $ending:literal: $($name:literal)+) => {
        &[$(($name, include_str!(concat!("../", $folder, "/", $name, $ending)))),+]
    };
}

const SHADERS: &[(&str, &str)] = ready!("shaders", ".glsl":
    "drift" "folds" "dawn" "horizon" "rays" "eclipse" "tiles" "petals" "strata" "embers"
    "curtain" "print" "paper" "linen" "plaster" "steel" "screen" "drafting" "wood"
    "terrazzo" "slate" "duotone" "halftone" "overprint" "engraving" "dither" "blocks" "film"
    "reeded" "lens" "frosted" "ribs" "ice" "water" "phosphor" "flare" "gel" "soft" "key"
    "chrome" "gold" "mercury" "gem" "enamel" "neon" "glow" "foil" "pressed" "weathered"
    "grain" "scanlines" "sketch" "oil" "misprint" "submerge"
);

const SCRIPTS: &[(&str, &str)] = ready!("scripts", ".js":
    "lines" "bars" "spark" "ring" "gauge" "points" "radar" "heat" "candles" "sound" "qr"
    "barcode" "streets" "faces" "stops" "contours" "flow" "dots" "cloth" "stripes" "burst"
    "round-words" "confetti" "stars"
);

impl Ready {
    fn read(name: &'static str, text: &'static str) -> Option<Self> {
        let start = text.find("/**")? + 3;
        let head = &text[start..start + text[start..].find("*/")?];
        let mut lines = head
            .lines()
            .map(|line| line.trim().trim_start_matches('*').trim())
            .filter(|line| !line.is_empty());
        let title = lines.next()?;
        let (mut about, mut sort, mut takes) = (String::new(), None, Vec::new());
        for line in lines {
            if let Some(word) = line.strip_prefix("@for ") {
                sort = Sort::ALL
                    .into_iter()
                    .find(|sort| sort.word() == word.trim());
            } else if let Some(input) = line.strip_prefix("@input ") {
                takes.push(taken_by_script(input)?);
            } else if !line.starts_with('@') {
                if !about.is_empty() {
                    about.push(' ');
                }
                about.push_str(line);
            }
        }
        takes.extend(text.lines().filter_map(taken_by_shader));
        Some(Self {
            name,
            title,
            about,
            sort: sort?,
            takes,
            text,
        })
    }

    /// All of them.
    #[must_use]
    pub fn all() -> &'static [Self] {
        static ALL: LazyLock<Vec<Ready>> = LazyLock::new(|| {
            let files = SHADERS.iter().chain(SCRIPTS);
            files
                .filter_map(|(name, text)| Ready::read(name, text))
                .collect()
        });
        &ALL
    }

    /// One by its name, with or without the ending of its file.
    #[must_use]
    pub fn named(name: &str) -> Option<&'static Self> {
        let name = name.trim().to_lowercase().replace([' ', '_'], "-");
        let name = [".glsl", ".js"]
            .iter()
            .find_map(|ending| name.strip_suffix(ending))
            .unwrap_or(&name);
        Self::all().iter().find(|ready| ready.name == name)
    }

    /// What somebody may have meant who asked for one that isn't there, as a
    /// question that can follow a sentence. Empty when nothing comes close.
    #[must_use]
    pub fn meant(name: &str) -> String {
        let hint = did_you_mean(name, Self::all().iter().map(|ready| ready.name));
        if !hint.is_empty() {
            return hint;
        }
        let like = Self::for_words(name);
        let like: Vec<&str> = like.iter().take(4).map(|ready| ready.name).collect();
        if like.is_empty() {
            String::new()
        } else {
            format!(". Close to it: {}", like.join(", "))
        }
    }

    /// The file that goes into a design.
    #[must_use]
    pub fn asset(&self) -> Asset {
        Asset::text(&self.file_name(), self.mime(), self.text)
    }

    /// Those whose names or descriptions have words of a brief in them.
    #[must_use]
    pub fn for_words(words: &str) -> Vec<&'static Self> {
        let words: Vec<&str> = words
            .split_whitespace()
            .filter(|word| word.len() > 3)
            .collect();
        let mut found: Vec<(usize, &Self)> = Self::all()
            .iter()
            .map(|ready| {
                let own = Brief::new(&format!("{} {}", ready.title, ready.about));
                (fits(&words, &own), ready)
            })
            .filter(|(score, _)| *score > 0)
            .collect();
        found.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        found.into_iter().map(|(_, ready)| ready).collect()
    }

    /// What its file is called.
    #[must_use]
    pub fn file_name(&self) -> String {
        let ending = if self.sort == Sort::Script {
            "js"
        } else {
            "glsl"
        };
        format!("{}.{ending}", self.name)
    }

    /// What kind of file it is.
    #[must_use]
    pub const fn mime(&self) -> &'static str {
        match self.sort {
            Sort::Script => "text/javascript",
            _ => "x-shader/x-fragment",
        }
    }
}

/// `lines: number = 24 [4, 80]  How many lines`
fn taken_by_script(input: &'static str) -> Option<Given> {
    let (name, rest) = input.split_once(':')?;
    // What it is stands before two spaces, and what it does after them.
    let (what, about) = rest.trim().split_once("  ").unwrap_or((rest.trim(), ""));
    let (kind, usual) = what.split_once('=').unwrap_or((what, ""));
    // The list in `numbers = [4, 8]` is what it starts as.
    let range = usual.rsplit_once(" [").filter(|_| kind.trim() != "numbers");
    let (usual, range) = match range {
        Some((usual, range)) => (usual, range.trim_end_matches(']')),
        None => (usual, ""),
    };
    // `$font-text or "Inter"` is a variable, and what to take without it.
    let (variable, usual) = match usual.split_once(" or ") {
        Some((variable, other)) if variable.trim().starts_with('$') => (variable.trim(), other),
        _ => ("", usual),
    };
    let choices = kind.trim().strip_prefix("enum(");
    let choices = choices.map(|words| words.trim_end_matches(')'));
    Some(Given {
        name: name.trim(),
        usual: usual.trim().trim_matches('"'),
        variable,
        range: choices.unwrap_or(range).trim(),
        about: about.trim(),
    })
}

/// `uniform float size; // @range 1, 40 @default 8 @label How big a dot is`
fn taken_by_shader(line: &'static str) -> Option<Given> {
    let (what, notes) = line.trim().strip_prefix("uniform ")?.split_once("//")?;
    let note = |name: &str| {
        let (_, rest) = notes.split_once(name)?;
        Some(rest.split('@').next().unwrap_or("").trim())
    };
    Some(Given {
        name: what
            .trim()
            .trim_end_matches(';')
            .split_whitespace()
            .next_back()?,
        variable: "",
        usual: note("@default")?,
        range: note("@range").unwrap_or(""),
        about: note("@label").unwrap_or(""),
    })
}

#[cfg(test)]
#[path = "shelf_tests.rs"]
mod tests;
