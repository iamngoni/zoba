//
//  Zoba
//  looks.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Looks: colours in light and dark, fonts, corners and what to do with them.
//!
//! Every look sets the same variables, so a design made with one can change to
//! another, and components that use them take on any of them.

use std::sync::LazyLock;

use serde_json::{Value as Json, json};
use zoba_file::Color;

use crate::{
    palette::{contrast, ink_on, readable, tinted},
    sheet::{Brief, Sheet, fits},
};

/// A font and the weight it is used in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Font {
    /// Its family.
    pub name: &'static str,
    /// Its usual weight.
    pub weight: u16,
}

/// The colours a look has in light or in dark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tone {
    /// Behind everything.
    pub ground: Color,
    /// Cards, sheets and bars.
    pub surface: Color,
    /// Fields, wells and what lies lower than a surface.
    pub sunken: Color,
    /// Hairlines and borders.
    pub line: Color,
    /// Words.
    pub ink: Color,
    /// Words that come second.
    pub ink_soft: Color,
    /// Hints and marks, for what nobody has to read.
    pub ink_faint: Color,
    /// The one colour that asks to be pressed.
    pub accent: Color,
    /// Words on it.
    pub on_accent: Color,
    /// Behind what is selected.
    pub accent_soft: Color,
    /// The accent as words.
    pub accent_ink: Color,
    /// Another colour, for charts, marks and drawings.
    pub second: Color,
    /// Words on it.
    pub on_second: Color,
    /// The second colour as words.
    pub second_ink: Color,
    /// What went well, and what it is written on.
    pub good: [Color; 2],
    /// What needs a look, and what it is written on.
    pub warn: [Color; 2],
    /// What went wrong, and what it is written on.
    pub bad: [Color; 2],
    /// What shadows are made of.
    pub shade: Color,
}

/// How a design can look.
#[derive(Clone, Debug)]
pub struct Look {
    /// What it is asked for by.
    pub name: &'static str,
    /// Its name for people.
    pub title: &'static str,
    /// What it is like, in a line.
    pub about: &'static str,
    /// What it is good for.
    pub suits: Vec<&'static str>,
    /// What people feel when they see it.
    pub feels: Vec<&'static str>,
    /// For the largest words.
    pub display: Font,
    /// For everything that is read.
    pub text: Font,
    /// For labels and buttons.
    pub label: Font,
    /// For code and for figures that have to line up.
    pub mono: Font,
    /// How round small, middle and large things are.
    pub radius: [u16; 3],
    /// How wide borders are.
    pub border: u16,
    /// Whether it is at home in the dark.
    pub is_dark_first: bool,
    /// Whether anything casts a shadow.
    pub has_shadows: bool,
    /// How to use it.
    pub text_about: &'static str,
    light: Tone,
    dark: Tone,
}

/// Lists the files there are.
macro_rules! looks {
    ($($name:literal)+) => {
        &[$(($name, include_str!(concat!("../looks/", $name, ".txt")))),+]
    };
}

const FILES: &[(&str, &str)] = looks!(
    "ledger" "civic" "clinic" "workbench" "nightshift" "current"
    "broadsheet" "gallery" "atelier" "studio" "signal" "concrete"
    "kitchen" "orchard" "harbour" "keepsake" "velvet" "cassette"
    "playground" "chalk" "pixel" "poster" "riso" "signwriter" "cloth"
    "fieldbook" "blueprint" "observatory" "transit" "pitch"
);

fn color(text: &str) -> Option<Color> {
    text.trim().parse().ok()
}

fn font(text: &'static str) -> Option<Font> {
    let (name, weight) = text.rsplit_once(' ')?;
    Some(Font {
        name: name.trim(),
        weight: weight.parse().ok()?,
    })
}

impl Look {
    fn read(name: &'static str, text: &'static str) -> Option<Self> {
        let sheet = Sheet::read(text);
        let radius: Vec<u16> = sheet
            .fact("radius")
            .split_whitespace()
            .filter_map(|one| one.parse().ok())
            .collect();
        let words = font(sheet.fact("text"))?;
        let tone = |at: usize| Tone::read(&sheet, at);
        Some(Self {
            name,
            title: sheet.fact("title"),
            about: sheet.fact("about"),
            suits: sheet.list("suits"),
            feels: sheet.list("feels"),
            display: font(sheet.fact("display"))?,
            text: words,
            label: font(sheet.fact("label")).unwrap_or(Font {
                weight: 600,
                ..words
            }),
            mono: font(sheet.fact("mono"))?,
            radius: radius.try_into().ok()?,
            border: sheet.fact("border").parse().ok()?,
            is_dark_first: sheet.fact("first") == "dark",
            has_shadows: sheet.fact("shadows") != "none",
            text_about: sheet.text,
            light: tone(0)?,
            dark: tone(1)?,
        })
    }

    /// All of them.
    #[must_use]
    pub fn all() -> &'static [Self] {
        static ALL: LazyLock<Vec<Look>> = LazyLock::new(|| {
            let read = |(name, text): &(&'static str, &'static str)| Look::read(name, text);
            FILES.iter().filter_map(read).collect()
        });
        &ALL
    }

    /// One by its name, however it is written.
    #[must_use]
    pub fn named(name: &str) -> Option<&'static Self> {
        let name = name.trim().to_lowercase();
        Self::all().iter().find(|look| look.name == name)
    }

    /// The looks that fit a brief, best first. None when nothing in it says
    /// what it should look like.
    #[must_use]
    pub fn for_brief(brief: &str) -> Vec<&'static Self> {
        let brief = Brief::new(brief);
        let mut found: Vec<(usize, &Self)> = Self::all()
            .iter()
            .map(|look| {
                let title = fits(&[look.name], &brief);
                let own = fits(&look.suits, &brief) * 2 + fits(&look.feels, &brief);
                (title * 20 + own, look)
            })
            .filter(|(score, _)| *score > 0)
            .collect();
        found.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        found.into_iter().map(|(_, look)| look).collect()
    }

    /// Its colours, in light and in dark. With an accent of somebody's own,
    /// everything that depends on it is worked out again.
    #[must_use]
    pub fn tones(&self, accent: Option<Color>) -> [Tone; 2] {
        let tones = [self.light, self.dark];
        match accent {
            Some(accent) => [tones[0].with_accent(accent), tones[1].with_accent(accent)],
            None => tones,
        }
    }

    /// The variables that make a design look like this, by name: `{"light",
    /// "dark", "about"}` for colours and `{"value", "about"}` for the rest.
    #[must_use]
    pub fn variables(&self, accent: Option<Color>) -> Vec<(&'static str, Json)> {
        let [light, dark] = self.tones(accent);
        let tones = light.named().into_iter().zip(dark.named());
        let colors = tones.map(|((name, about, light), (_, _, dark))| {
            let [light, dark] = if self.has_shadows || name != "shade" {
                [light, dark]
            } else {
                [Color::CLEAR; 2]
            };
            let said = json!({
                "light": light.to_string(),
                "dark": dark.to_string(),
                "about": about,
            });
            (name, said)
        });
        let [small, middle, large] = self.radius;
        let others = [
            (
                "font-display",
                json!(self.display.name),
                "The largest words",
            ),
            (
                "font-text",
                json!(self.text.name),
                "Everything that is read",
            ),
            (
                "font-label",
                json!(self.label.name),
                "Labels, buttons and tabs",
            ),
            (
                "font-mono",
                json!(self.mono.name),
                "Code, and figures that line up",
            ),
            (
                "weight-display",
                json!(self.display.weight),
                "For font-display",
            ),
            ("weight-text", json!(self.text.weight), "For font-text"),
            ("weight-label", json!(self.label.weight), "For font-label"),
            ("radius-s", json!(small), "Buttons, fields and chips"),
            ("radius-m", json!(middle), "Cards and menus"),
            (
                "radius-l",
                json!(large),
                "Sheets, dialogs and large pictures",
            ),
            ("border", json!(self.border), "How wide borders are"),
        ];
        let others = others.map(|(name, value, about)| {
            let said = json!({"value": value, "about": about});
            (name, said)
        });
        colors.chain(others).collect()
    }

    /// The ways a design with this look can be seen, the usual one first.
    #[must_use]
    pub const fn modes(&self) -> [&'static str; 2] {
        if self.is_dark_first {
            ["dark", "light"]
        } else {
            ["light", "dark"]
        }
    }
}

impl Tone {
    fn read(sheet: &Sheet, at: usize) -> Option<Self> {
        let get = |name: &str| sheet.fact(name).split_whitespace().nth(at).and_then(color);
        let (ground, surface) = (get("ground")?, get("surface")?);
        let state = |name: &str| {
            let color = get(name)?;
            let soft = tinted(surface, color, soft_part(surface));
            Some([readable(color, &[soft, surface, ground], 4.5), soft])
        };
        let (accent, second, ink) = (get("accent")?, get("second")?, get("ink")?);
        let inks = light_and_dark(ink, surface);
        let own = Self {
            ground,
            surface,
            sunken: get("sunken")?,
            line: get("line")?,
            ink,
            ink_soft: get("ink-soft")?,
            ink_faint: get("ink-faint")?,
            accent,
            on_accent: get("on-accent")?,
            accent_soft: ground,
            accent_ink: accent,
            second,
            on_second: ink_on(second, inks),
            second_ink: readable(second, &[ground, surface], 4.5),
            good: state("good")?,
            warn: state("warn")?,
            bad: state("bad")?,
            shade: shade(ground, ink),
        };
        Some(own.around_accent())
    }

    /// The colours that follow from the accent.
    fn around_accent(self) -> Self {
        let Self {
            ground,
            surface,
            accent,
            ..
        } = self;
        let accent_soft = tinted(surface, accent, soft_part(surface));
        Self {
            accent_soft,
            accent_ink: readable(accent, &[ground, surface, accent_soft], 4.5),
            ..self
        }
    }

    /// The same with somebody's own accent, which gets darker or lighter where
    /// it couldn't be seen.
    fn with_accent(self, accent: Color) -> Self {
        let accent = readable(accent.with_alpha(255), &[self.ground, self.surface], 3.0);
        Self {
            accent,
            on_accent: ink_on(accent, light_and_dark(self.ink, self.surface)),
            ..self
        }
        .around_accent()
    }

    /// Every colour with the name of its variable and what it is for.
    #[must_use]
    pub const fn named(&self) -> [(&'static str, &'static str, Color); 21] {
        [
            ("ground", "Behind everything", self.ground),
            ("surface", "Cards, sheets and bars", self.surface),
            ("sunken", "Fields, wells and pressed rows", self.sunken),
            ("line", "Hairlines and borders", self.line),
            ("ink", "Words and icons", self.ink),
            ("ink-soft", "Words that come second", self.ink_soft),
            (
                "ink-faint",
                "Hints and marks, not for words that matter",
                self.ink_faint,
            ),
            ("accent", "What asks to be pressed", self.accent),
            ("on-accent", "Words on the accent", self.on_accent),
            ("accent-soft", "Behind what is selected", self.accent_soft),
            (
                "accent-ink",
                "The accent as words, such as links",
                self.accent_ink,
            ),
            (
                "second",
                "Another colour, for charts and drawings",
                self.second,
            ),
            ("on-second", "Words on the second colour", self.on_second),
            ("second-ink", "The second colour as words", self.second_ink),
            ("good", "What went well", self.good[0]),
            ("good-soft", "Behind it", self.good[1]),
            ("warn", "What needs a look", self.warn[0]),
            ("warn-soft", "Behind it", self.warn[1]),
            ("bad", "What went wrong", self.bad[0]),
            ("bad-soft", "Behind it", self.bad[1]),
            ("shade", "What shadows are made of", self.shade),
        ]
    }

    /// Whether words in it can be read, and what can't when not.
    #[must_use]
    pub fn unreadable(&self) -> Vec<String> {
        let grounds = [self.ground, self.surface];
        let wells = [self.ground, self.surface, self.sunken];
        let pairs: [(&str, Color, &[Color], f64); 13] = [
            ("ink", self.ink, &wells, 7.0),
            ("ink-soft", self.ink_soft, &wells, 4.5),
            ("ink-faint", self.ink_faint, &grounds, 3.0),
            ("on-accent", self.on_accent, &[self.accent], 4.5),
            ("accent", self.accent, &grounds, 3.0),
            ("accent-ink", self.accent_ink, &grounds, 4.5),
            ("accent-ink", self.accent_ink, &[self.accent_soft], 4.5),
            ("on-second", self.on_second, &[self.second], 4.5),
            ("second-ink", self.second_ink, &grounds, 4.5),
            ("good", self.good[0], &[self.good[1], self.surface], 4.5),
            ("warn", self.warn[0], &[self.warn[1], self.surface], 4.5),
            ("bad", self.bad[0], &[self.bad[1], self.surface], 4.5),
            ("ink", self.ink, &[self.accent_soft], 4.5),
        ];
        let weak = pairs.into_iter().filter_map(|(name, color, on, least)| {
            let own = contrast(color, on);
            (own < least).then(|| format!("{name} {color} has {own:.2}, not {least}"))
        });
        weak.collect()
    }
}

/// Two inks to choose from for words on a colour, the light one first.
fn light_and_dark(ink: Color, surface: Color) -> [Color; 2] {
    if ink.luminance() < surface.luminance() {
        [surface, ink]
    } else {
        [ink, surface]
    }
}

/// How much of a colour is in what lies behind it. The dark takes more.
fn soft_part(surface: Color) -> f32 {
    if surface.luminance() > 0.18 {
        0.13
    } else {
        0.22
    }
}

/// Shadows are made of the ink where it is light, and of black in the dark.
fn shade(ground: Color, ink: Color) -> Color {
    if ground.luminance() > 0.18 {
        ink.with_alpha(0x1F)
    } else {
        Color::BLACK.with_alpha(0x80)
    }
}

#[cfg(test)]
#[path = "looks_tests.rs"]
mod tests;
