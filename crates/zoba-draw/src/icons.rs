//
//  Zoba
//  icons.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The icon collections: finding icons and drawing them.
//!
//! Lucide, Feather and Phosphor are packed into Zoba and unpacked when the
//! first icon is needed. Material Symbols are a font, which comes from a
//! [`FontSource`](crate::FontSource) like any other. `tools/pack_icons.py`
//! makes the packs.

use std::{
    borrow::Cow,
    collections::HashMap,
    io::Read,
    sync::{Arc, LazyLock},
};

use flate2::read::GzDecoder;
use skia_safe::{
    Font, Matrix, Paint, PaintCap, PaintJoin, PaintStyle, Path, PathBuilder, Rect as SkRect,
};
use zoba_doc::{Icon, Node, Shape};
use zoba_file::Pack;

use crate::{
    fonts::Fonts,
    num::{px, read_path},
    shape::{Outline, stroked},
    svg::{Fine, data},
};

/// How see-through the back of a two-tone icon is.
pub(crate) const FAINT: f32 = 0.2;

/// Weights and how thick they make a line in a box of 24.
const WIDTHS: [(f32, f32); 7] = [
    (100.0, 1.0),
    (200.0, 1.25),
    (300.0, 1.5),
    (400.0, 2.0),
    (500.0, 2.25),
    (600.0, 2.5),
    (700.0, 3.0),
];

/// How many drawings are kept.
const KEPT: usize = 4_000;

/// One line of a pack.
struct Entry {
    name: &'static str,
    /// What it was called before, with commas between.
    aliases: &'static str,
    /// Words to find it by, with commas between them.
    words: &'static str,
    /// What comes after: a drawing for each weight, or a code point.
    drawings: Vec<&'static str>,
}

/// An unpacked collection.
struct Shelf {
    entries: Vec<Entry>,
    /// Where each name is. Names an icon had before count too.
    names: HashMap<&'static str, usize>,
    /// The same by the [`letters`] of the names.
    places: HashMap<String, usize>,
}

impl Shelf {
    fn unpack(pack: &[u8]) -> Self {
        let mut text = String::new();
        // The packs are part of Zoba, and the tests read all of them.
        let _ = GzDecoder::new(pack).read_to_string(&mut text);
        let text: &'static str = Box::leak(text.into_boxed_str());
        let mut entries = Vec::new();
        let (mut names, mut places) = (HashMap::new(), HashMap::new());
        for line in text.lines() {
            let mut parts = line.split('\t');
            let (Some(name), Some(aliases), Some(words)) =
                (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            for alias in aliases.split(',').filter(|alias| !alias.is_empty()) {
                names.entry(alias).or_insert(entries.len());
                places.entry(letters(alias)).or_insert(entries.len());
            }
            names.insert(name, entries.len());
            places.insert(letters(name), entries.len());
            entries.push(Entry {
                name,
                aliases,
                words,
                drawings: parts.collect(),
            });
        }
        Self {
            entries,
            names,
            places,
        }
    }

    fn named(&self, name: &str) -> Option<&Entry> {
        self.names.get(name).map(|place| &self.entries[*place])
    }

    fn get(&self, letters: &str) -> Option<&Entry> {
        self.places.get(letters).map(|place| &self.entries[*place])
    }
}

static LUCIDE: LazyLock<Shelf> =
    LazyLock::new(|| Shelf::unpack(include_bytes!("../assets/icons/lucide.txt.gz")));
static FEATHER: LazyLock<Shelf> =
    LazyLock::new(|| Shelf::unpack(include_bytes!("../assets/icons/feather.txt.gz")));
static PHOSPHOR: LazyLock<Shelf> =
    LazyLock::new(|| Shelf::unpack(include_bytes!("../assets/icons/phosphor.txt.gz")));
static MATERIAL: LazyLock<Shelf> =
    LazyLock::new(|| Shelf::unpack(include_bytes!("../assets/icons/material.txt.gz")));

fn shelf(pack: Pack) -> &'static Shelf {
    match pack {
        Pack::Lucide => &LUCIDE,
        Pack::Feather => &FEATHER,
        Pack::Phosphor => &PHOSPHOR,
        Pack::MaterialRounded | Pack::MaterialOutlined | Pack::MaterialSharp => &MATERIAL,
    }
}

/// The font that the icons of a collection are in, if they are in one.
#[must_use]
pub const fn icon_font(pack: Pack) -> Option<&'static str> {
    match pack {
        Pack::MaterialRounded => Some("Material Symbols Rounded"),
        Pack::MaterialOutlined => Some("Material Symbols Outlined"),
        Pack::MaterialSharp => Some("Material Symbols Sharp"),
        Pack::Lucide | Pack::Feather | Pack::Phosphor => None,
    }
}

/// The kinds of drawing an icon's name can end with, such as `heart-fill`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ending {
    Thin,
    Light,
    Regular,
    Bold,
    Fill,
    Duotone,
}

impl Ending {
    const ALL: [(&'static str, Self); 7] = [
        ("thin", Self::Thin),
        ("light", Self::Light),
        ("regular", Self::Regular),
        ("bold", Self::Bold),
        ("filled", Self::Fill),
        ("fill", Self::Fill),
        ("duotone", Self::Duotone),
    ];

    /// Which of Phosphor's drawings suits a weight.
    fn of(weight: f32) -> Self {
        match weight {
            ..=150.0 => Self::Thin,
            ..=350.0 => Self::Light,
            ..=550.0 => Self::Regular,
            _ => Self::Bold,
        }
    }
}

/// An icon that was looked up.
struct Found {
    pack: Pack,
    entry: &'static Entry,
    ending: Option<Ending>,
}

/// Finds an icon by any name people have for it: `arrow-right`, `ArrowRight`,
/// `arrow_right`, or what it was called before.
fn look_up(pack: Pack, name: &str) -> Option<Found> {
    // `letter-s` isn't `letters`, so the exact name goes first.
    if let Some(entry) = shelf(pack).named(name) {
        return Some(Found {
            pack,
            entry,
            ending: None,
        });
    }
    let name = letters(name);
    let names = [
        Some(name.as_str()),
        name.strip_prefix("lucide"),
        name.strip_suffix("icon"),
    ];
    for name in names.into_iter().flatten() {
        if let Some(entry) = shelf(pack).get(name) {
            let ending = None;
            return Some(Found {
                pack,
                entry,
                ending,
            });
        }
        for (word, ending) in Ending::ALL {
            let entry = name
                .strip_suffix(word)
                .and_then(|name| shelf(pack).get(name));
            if let Some(entry) = entry {
                let ending = Some(ending);
                return Some(Found {
                    pack,
                    entry,
                    ending,
                });
            }
        }
    }
    // Lucide grew out of Feather and draws alike, but left out the logos.
    let other = match pack {
        Pack::Lucide => Pack::Feather,
        Pack::Feather => Pack::Lucide,
        _ => return None,
    };
    shelf(other).get(&name).map(|entry| Found {
        pack: other,
        entry,
        ending: None,
    })
}

/// A name without anything between its words, as people write that in so many
/// ways.
fn letters(name: &str) -> String {
    name.chars()
        .filter(|letter| letter.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// An icon in one of the collections.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct IconName {
    /// The collection.
    pub pack: Pack,
    /// Its name there.
    pub name: &'static str,
}

/// The icon a name stands for, or `None` when nothing is drawn for it. Older
/// names, and names as code writes them, count.
#[must_use]
pub fn icon(pack: Pack, name: &str) -> Option<IconName> {
    look_up(pack, name).map(|found| IconName {
        pack: found.pack,
        name: found.entry.name,
    })
}

/// The icons by their paths, for those that are nothing but paths. Two-tone
/// ones are drawn in two parts, which no path tells.
static PATHS: LazyLock<HashMap<&'static str, (Pack, usize, Ending)>> = LazyLock::new(|| {
    let drawings: [(Pack, &[Ending]); 3] = [
        (Pack::Feather, &[Ending::Regular]),
        (
            Pack::Phosphor,
            &[
                Ending::Thin,
                Ending::Light,
                Ending::Regular,
                Ending::Bold,
                Ending::Fill,
            ],
        ),
        (Pack::Lucide, &[Ending::Regular]),
    ];
    let mut paths = HashMap::new();
    for (pack, endings) in drawings {
        for (at, entry) in shelf(pack).entries.iter().enumerate() {
            for (drawing, ending) in entry.drawings.iter().zip(endings) {
                paths.insert(*drawing, (pack, at, *ending));
            }
        }
    }
    paths
});

/// The icon that some paths of an SVG are, and its weight, when they are just
/// what its collection wrote. Lines have the weight that their width tells.
#[must_use]
pub fn icon_drawn_as<S: AsRef<str>>(paths: &[S]) -> Option<(IconName, Cow<'static, str>, f32)> {
    let paths: Vec<&str> = paths.iter().map(AsRef::as_ref).collect();
    let (pack, at, ending) = PATHS.get(&*paths.join("|"))?;
    let name = shelf(*pack).entries[*at].name;
    let icon = IconName { pack: *pack, name };
    Some(match ending {
        Ending::Thin => (icon, name.into(), 100.0),
        Ending::Light => (icon, name.into(), 300.0),
        Ending::Bold => (icon, name.into(), 700.0),
        Ending::Fill => (icon, format!("{name}-fill").into(), 400.0),
        Ending::Regular | Ending::Duotone => (icon, name.into(), 400.0),
    })
}

/// The weight at which the lines of an icon are this thick, in a box of 24.
#[must_use]
pub fn icon_weight(width: f32) -> f32 {
    let (thinnest, thickest) = (WIDTHS[0], WIDTHS[WIDTHS.len() - 1]);
    let width = width.clamp(thinnest.1, thickest.1);
    let pair = WIDTHS.windows(2).find(|pair| width <= pair[1].1);
    pair.map_or(thickest.0, |pair| {
        let ((from, thin), (to, thick)) = (pair[0], pair[1]);
        from + (to - from) * (width - thin) / (thick - thin)
    })
}

/// Icons that suit some words, the best first. Without words, all of them by
/// name. Without a pack, Lucide's come before equally good ones of others.
#[must_use]
pub fn find_icons(words: &str, pack: Option<Pack>, most: usize) -> Vec<IconName> {
    let packs = match &pack {
        Some(pack) => std::slice::from_ref(pack),
        None => &[Pack::Lucide, Pack::Phosphor, Pack::MaterialRounded][..],
    };
    let words = words.to_lowercase();
    let words: Vec<_> = words
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let mut found: Vec<_> = packs
        .iter()
        .flat_map(|pack| shelf(*pack).entries.iter().map(|entry| (*pack, entry)))
        .filter_map(|(pack, entry)| {
            let name = entry.name;
            Some((entry.suits(&words)?, IconName { pack, name }))
        })
        .collect();
    if !words.is_empty() {
        // A sort that keeps the order of packs, and of names, among equals.
        found.sort_by_key(|(points, icon)| (std::cmp::Reverse(*points), icon.name.len()));
    }
    found.into_iter().take(most).map(|(_, icon)| icon).collect()
}

impl Entry {
    /// How well it suits some words. `None` when one of them doesn't fit.
    fn suits(&self, words: &[&str]) -> Option<u32> {
        let mut points = 0;
        for word in words {
            let best = |text: &str, between: [char; 2], whole, start, inside| {
                text.split(between)
                    .map(|part| match part.find(word) {
                        Some(0) if part.len() == word.len() => whole,
                        Some(0) => start,
                        Some(_) if word.len() > 2 => inside,
                        _ => 0,
                    })
                    .max()
                    .unwrap_or(0)
            };
            let fit = best(self.name, ['-', '_'], 12, 6, 2)
                .max(best(self.aliases, ['-', ','], 11, 5, 2))
                .max(best(self.words, [',', ' '], 5, 3, 1));
            if fit == 0 {
                return None;
            }
            points += fit;
        }
        Some(points)
    }
}

/// An icon ready to draw, in a square with sides of `side`.
#[derive(Clone, Debug)]
pub(crate) struct Drawing {
    pub front: Path,
    /// The faint part of a two-tone icon.
    pub back: Option<Path>,
    side: f32,
}

impl Drawing {
    /// From its square to the middle of a box.
    pub fn place(&self, w: f64, h: f64) -> Matrix {
        let (w, h) = (px(w), px(h));
        let scale = w.min(h) / self.side;
        let left = |length: f32| (length - self.side * scale) / 2.0;
        Matrix::scale_translate((scale, scale), (left(w), left(h)))
    }

    /// Everything it covers, in a box.
    pub fn outline(&self, w: f64, h: f64) -> Outline {
        let place = self.place(w, h);
        let mut path = PathBuilder::new_path(&self.front.with_transform(&place));
        if let Some(back) = &self.back {
            path.add_path(&back.with_transform(&place), None);
        }
        path.detach().into()
    }
}

#[derive(PartialEq, Eq, Hash)]
struct Key {
    pack: Pack,
    name: Arc<str>,
    weight: u32,
}

/// Makes the drawings of icons, and keeps them.
#[derive(Default)]
pub(crate) struct Icons {
    drawn: HashMap<Key, Option<Arc<Drawing>>>,
}

/// The font families a layer asks for by itself, without what is inside it.
/// Each may be a list, such as `Geist, sans-serif`.
#[must_use]
pub fn families(node: &Node) -> Vec<Arc<str>> {
    match &node.shape {
        Shape::Text(words) => {
            let fonts = words.runs.iter().map(|run| Arc::clone(&run.style.font));
            fonts.collect()
        }
        Shape::Icon(icon) => icon_font(icon.pack).map(Arc::from).into_iter().collect(),
        _ => Vec::new(),
    }
}

/// What there is to draw for an icon.
pub(crate) enum Sketch {
    Ready(Arc<Drawing>),
    /// Its font is on its way.
    Coming,
    /// No collection has it.
    Unknown,
}

impl Icons {
    pub fn sketch(&mut self, icon: &Icon, fonts: &Fonts) -> Sketch {
        let key = Key {
            pack: icon.pack,
            name: icon.name.clone(),
            weight: icon.weight.to_bits(),
        };
        if let Some(drawn) = self.drawn.get(&key) {
            return drawn.clone().map_or(Sketch::Unknown, Sketch::Ready);
        }
        let drawing = match look_up(icon.pack, &icon.name) {
            None => None,
            Some(found) => match icon_font(found.pack) {
                Some(family) => match material(&found, family, icon.weight, fonts) {
                    Some(drawing) => Some(drawing),
                    // It may arrive later, so nothing is kept.
                    None if fonts.has(family) => return Sketch::Coming,
                    None => return Sketch::Unknown,
                },
                None => Some(packed(&found, icon.weight)),
            },
        };
        if self.drawn.len() >= KEPT {
            self.drawn.clear();
        }
        let drawn = self.drawn.entry(key).or_insert(drawing.map(Arc::new));
        drawn.clone().map_or(Sketch::Unknown, Sketch::Ready)
    }
}

/// An icon as the paths of an SVG, the way its collection wrote them.
#[derive(Clone, Debug, PartialEq)]
pub struct IconPaths {
    /// The side of the square they are in.
    pub side: f32,
    /// Its paths.
    pub paths: Vec<Cow<'static, str>>,
    /// The faint paths behind them, which a two-tone icon has.
    pub faint: Vec<Cow<'static, str>>,
    /// How thick its lines are, which have round ends and corners. `None` for
    /// an icon that is filled instead.
    pub line: Option<f32>,
    /// Whether its lines are filled too.
    pub is_filled: bool,
}

impl IconPaths {
    /// What an SVG has to say for these paths to be drawn in a colour.
    #[must_use]
    pub fn attributes(&self, color: &str) -> Vec<(&'static str, String)> {
        let is_filled = self.line.is_none() || self.is_filled;
        let fill = if is_filled { color } else { "none" };
        let mut all = vec![
            ("viewBox", format!("0 0 {0} {0}", self.side)),
            ("fill", fill.to_owned()),
        ];
        if let Some(width) = self.line {
            all.extend([
                ("stroke", color.to_owned()),
                ("stroke-width", ((width * 1e3).round() / 1e3).to_string()),
                ("stroke-linecap", "round".to_owned()),
                ("stroke-linejoin", "round".to_owned()),
            ]);
        }
        all
    }

    /// The paths as elements of an SVG, the furthest back first.
    #[must_use]
    pub fn elements(&self) -> Vec<String> {
        let faint = self.faint.iter();
        let faint = faint.map(|path| format!("<path opacity=\"{FAINT}\" d=\"{path}\"/>"));
        let front = self.paths.iter();
        let front = front.map(|path| format!("<path d=\"{path}\"/>"));
        faint.chain(front).collect()
    }
}

/// The paths of an icon. Those of Material Symbols are in a font, which `fonts`
/// may not have yet.
#[must_use]
pub fn icon_paths(pack: Pack, name: &str, weight: f32, fonts: &Fonts) -> Option<IconPaths> {
    let found = look_up(pack, name)?;
    if let Some(family) = icon_font(found.pack) {
        let drawing = material(&found, family, weight, fonts)?;
        return Some(IconPaths {
            side: drawing.side,
            paths: vec![data(&drawing.front, Fine::Enough).into()],
            faint: Vec::new(),
            line: None,
            is_filled: true,
        });
    }
    let get = |at: usize| {
        let own = found.entry.drawings.get(at).copied().unwrap_or_default();
        own.split('|').map(Cow::from).collect()
    };
    if found.pack == Pack::Phosphor {
        let (front, back) = phosphor(&found, weight);
        return Some(IconPaths {
            side: 256.0,
            paths: get(front),
            faint: back.map_or_default(get),
            line: None,
            is_filled: true,
        });
    }
    Some(IconPaths {
        side: 24.0,
        paths: get(0),
        faint: Vec::new(),
        line: Some(width(weight)),
        is_filled: found.ending == Some(Ending::Fill),
    })
}

/// An icon as an SVG picture in black, for windows that show it themselves.
/// Those of Material Symbols are in a font, which `fonts` may not have yet.
#[must_use]
pub fn icon_svg(pack: Pack, name: &str, weight: f32, fonts: &Fonts) -> Option<String> {
    let icon = icon_paths(pack, name, weight, fonts)?;
    let mut svg = "<svg xmlns=\"http://www.w3.org/2000/svg\"".to_owned();
    for (key, value) in icon.attributes("#000") {
        svg.extend([" ", key, "=\"", &*value, "\""]);
    }
    svg.push('>');
    svg.extend(icon.elements());
    svg.push_str("</svg>");
    Some(svg)
}

/// Which of Phosphor's drawings an icon is, and the one behind it.
fn phosphor(found: &Found, weight: f32) -> (usize, Option<usize>) {
    match found.ending.unwrap_or_else(|| Ending::of(weight)) {
        Ending::Thin => (0, None),
        Ending::Light => (1, None),
        Ending::Regular => (2, None),
        Ending::Bold => (3, None),
        Ending::Fill => (4, None),
        Ending::Duotone => (5, Some(6)),
    }
}

/// The drawing of an icon that is part of Zoba.
fn packed(found: &Found, weight: f32) -> Drawing {
    let get = |at: usize| read(found.entry.drawings.get(at).copied().unwrap_or_default());
    if found.pack == Pack::Phosphor {
        let (front, back) = phosphor(found, weight);
        return Drawing {
            front: get(front),
            back: back.map(get),
            side: 256.0,
        };
    }
    let mut pen = Paint::default();
    pen.set_style(PaintStyle::Stroke)
        .set_stroke_width(width(weight))
        .set_stroke_cap(PaintCap::Round)
        .set_stroke_join(PaintJoin::Round);
    let line = get(0);
    let front = if found.ending == Some(Ending::Fill) {
        let mut both = PathBuilder::new_path(&line);
        both.add_path(&stroked(&line, &pen), None);
        both.detach()
    } else {
        stroked(&line, &pen)
    };
    Drawing {
        front,
        back: None,
        side: 24.0,
    }
}

/// The drawing of an icon in the Material Symbols font.
fn material(found: &Found, family: &str, weight: f32, fonts: &Fonts) -> Option<Drawing> {
    const SIDE: f32 = 960.0;
    let is_filled = found.ending == Some(Ending::Fill);
    let typeface = fonts.symbols(family, weight, is_filled)?;
    let code = i32::from_str_radix(found.entry.drawings.first()?, 16).ok()?;
    let font = Font::new(typeface, SIDE);
    let path = font.get_path(font.unichar_to_glyph(code))?;
    Some(Drawing {
        // It stands on a line at the bottom of its square.
        front: path.with_offset((0.0, SIDE)),
        back: None,
        side: SIDE,
    })
}

/// Paths with `|` between them.
fn read(drawing: &str) -> Path {
    let mut whole = PathBuilder::new();
    for path in drawing.split('|').filter_map(read_path) {
        whole.add_path(&path, None);
    }
    whole.detach()
}

/// How thick lines are at a weight.
fn width(weight: f32) -> f32 {
    let (lightest, heaviest) = (WIDTHS[0], WIDTHS[WIDTHS.len() - 1]);
    let weight = weight.clamp(lightest.0, heaviest.0);
    WIDTHS
        .windows(2)
        .find(|pair| weight <= pair[1].0)
        .map_or(heaviest.1, |pair| {
            let ((from, thin), (to, thick)) = (pair[0], pair[1]);
            thin + (thick - thin) * (weight - from) / (to - from)
        })
}

/// What stands in for an icon nobody knows: a dashed square.
pub(crate) fn unknown(w: f64, h: f64) -> (SkRect, f32) {
    let side = px(w.min(h));
    let line = (side / 16.0).max(0.5);
    let inset = line * 2.0;
    let left = (px(w) - side) / 2.0 + inset;
    let top = (px(h) - side) / 2.0 + inset;
    let side = (side - inset * 2.0).max(0.0);
    (SkRect::from_xywh(left, top, side, side), line)
}

#[cfg(test)]
#[path = "icons_tests.rs"]
mod tests;
