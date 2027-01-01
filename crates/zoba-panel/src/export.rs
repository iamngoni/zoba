//
//  Zoba
//  export.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What somebody exports, and how they want it.

use std::{collections::BTreeSet, ops::Range};

use serde::{Deserialize, Serialize};
use zoba_draw::Letters;
use zoba_export::{Kind, Order, To, layers_of};
use zoba_file::{Color, Kind as LayerKind, Path};
use zoba_hand::{Hand, name_of};

/// What files are made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Of {
    /// Layers, each in a file of its own.
    #[default]
    Layers,
    /// The design's variables, in every theme.
    Variables,
}

/// Kinds that are alike, which are shown on a line of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    /// What they are.
    pub title: &'static str,
    /// What they are made of.
    pub of: Of,
    /// The kinds, in the order they are shown.
    pub kinds: &'static [Kind],
}

/// Everything there is to choose from.
pub const LINES: [Line; 3] = [
    Line {
        title: "Pictures",
        of: Of::Layers,
        kinds: &[Kind::Png, Kind::Jpeg, Kind::Webp, Kind::Svg, Kind::Pdf],
    },
    Line {
        title: "Code",
        of: Of::Layers,
        kinds: &[Kind::Html, Kind::Tailwind, Kind::Css, Kind::Prototype],
    },
    Line {
        title: "Variables",
        of: Of::Variables,
        kinds: &[
            Kind::Css,
            Kind::Tailwind,
            Kind::Dart,
            Kind::Swift,
            Kind::Rust,
        ],
    },
];

/// How many pixels a unit can take.
pub const SCALES: [u8; 4] = [1, 2, 3, 4];

/// Something that somebody can want, or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Extra {
    /// The text of a drawing stays text.
    Words,
    /// There is room for the shadows that fall outside.
    Shadows,
    /// The page's colour is behind it.
    Page,
}

impl Extra {
    /// What it says beside its check.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Words => "Text as text",
            Self::Shadows => "Shadows",
            Self::Page => "Page behind it",
        }
    }

    /// What it is good for.
    #[must_use]
    pub const fn about(self) -> &'static str {
        match self {
            Self::Words => "Smaller, but it needs the fonts to be there. Otherwise text is shapes",
            Self::Shadows => "Makes room for the shadows that fall outside the layer",
            Self::Page => "The page's colour shows where the layer is see-through",
        }
    }
}

/// What somebody chose. It is kept for the next time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Kept")]
pub struct Choice {
    /// What the files are made of.
    pub of: Of,
    /// The kind that was chosen last for layers.
    pub layers: Kind,
    /// The kind that was chosen last for variables.
    pub variables: Kind,
    /// How big pictures are. There is always one at least.
    scales: BTreeSet<u8>,
    /// What else they want.
    extras: BTreeSet<Extra>,
}

/// The same as it is in a file, which may say anything.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Kept {
    of: Of,
    layers: Option<Kind>,
    variables: Option<Kind>,
    scales: BTreeSet<u8>,
    extras: BTreeSet<Extra>,
}

impl From<Kept> for Choice {
    fn from(kept: Kept) -> Self {
        let mut own = Self {
            of: kept.of,
            extras: kept.extras,
            ..Self::default()
        };
        if let Some(kind) = kept.layers.filter(|kind| kind.is_for_layers()) {
            own.layers = kind;
        }
        if let Some(kind) = kept.variables.filter(|kind| kind.is_for_variables()) {
            own.variables = kind;
        }
        let scales = kept.scales.into_iter().filter(|own| SCALES.contains(own));
        let scales: BTreeSet<u8> = scales.collect();
        if !scales.is_empty() {
            own.scales = scales;
        }
        own
    }
}

impl Default for Choice {
    fn default() -> Self {
        Self {
            of: Of::Layers,
            layers: Kind::Png,
            variables: Kind::Css,
            scales: [2].into(),
            extras: BTreeSet::new(),
        }
    }
}

impl Choice {
    /// The kind that is chosen.
    #[must_use]
    pub const fn kind(&self) -> Kind {
        match self.of {
            Of::Layers => self.layers,
            Of::Variables => self.variables,
        }
    }

    /// Whether this is the one that is chosen.
    #[must_use]
    pub fn is_on(&self, of: Of, kind: Kind) -> bool {
        self.of == of && self.kind() == kind
    }

    /// Chooses a kind.
    pub const fn take(&mut self, of: Of, kind: Kind) {
        self.of = of;
        match of {
            Of::Layers => self.layers = kind,
            Of::Variables => self.variables = kind,
        }
    }

    /// Goes to a kind beside or below this one, among those there is
    /// something to make of.
    pub fn step(&mut self, across: isize, down: isize, things: &Things) {
        let lines: Vec<&Line> = LINES.iter().filter(|line| things.has(line.of)).collect();
        let place = lines.iter().enumerate().find_map(|(at, line)| {
            let mut kinds = line.kinds.iter();
            let own = kinds.position(|kind| self.is_on(line.of, *kind))?;
            Some((at, own))
        });
        let Some((line, own)) = place else {
            if let Some(first) = lines.first() {
                self.take(first.of, first.kinds[0]);
            }
            return;
        };
        let next = lines[line.saturating_add_signed(down).min(lines.len() - 1)];
        let at = own.saturating_add_signed(across).min(next.kinds.len() - 1);
        self.take(next.of, next.kinds[at]);
    }

    /// Whether pictures are made this big.
    #[must_use]
    pub fn has_scale(&self, scale: u8) -> bool {
        self.scales.contains(&scale)
    }

    /// Chooses how big pictures are: only this, or this too.
    pub fn take_scale(&mut self, scale: u8, is_too: bool) {
        if !is_too {
            self.scales.clear();
        }
        if !self.scales.insert(scale) && self.scales.len() > 1 {
            self.scales.remove(&scale);
        }
    }

    /// What else one can want of the chosen kind.
    #[must_use]
    pub const fn extras(&self) -> &'static [Extra] {
        if matches!(self.of, Of::Variables) {
            return &[];
        }
        match self.layers {
            Kind::Png | Kind::Jpeg | Kind::Webp => &[Extra::Shadows, Extra::Page],
            Kind::Svg => &[Extra::Words, Extra::Shadows, Extra::Page],
            Kind::Pdf => &[Extra::Page],
            _ => &[],
        }
    }

    /// Whether this is wanted, and the chosen kind can have it.
    #[must_use]
    pub fn has(&self, extra: Extra) -> bool {
        self.extras.contains(&extra) && self.extras().contains(&extra)
    }

    /// Wants something, or no longer.
    pub fn turn(&mut self, extra: Extra) {
        if !self.extras.insert(extra) {
            self.extras.remove(&extra);
        }
    }

    /// Whether one file comes of it, which another program can paste.
    #[must_use]
    pub const fn can_be_copied(&self, things: &Things) -> bool {
        match self.of {
            Of::Layers => things.layers.len() == 1 && !self.layers.is_for_all(),
            Of::Variables => things.has(Of::Variables),
        }
    }

    /// What layers are written as, in a few words: `PNG, 2x`.
    #[must_use]
    pub fn of_layers(&self) -> String {
        let title = self.layers.title();
        if !self.layers.has_pixels() {
            return title.to_owned();
        }
        let scales: Vec<String> = self.scales.iter().map(|own| format!("{own}x")).collect();
        format!("{title}, {}", scales.join(" "))
    }

    /// The order for it. `page` is the colour of the page they are on.
    #[must_use]
    pub fn order(&self, to: To, page: Option<Color>) -> Order {
        Order {
            scales: self.scales.iter().map(|own| f32::from(*own)).collect(),
            background: page.filter(|_| self.has(Extra::Page)),
            with_shadows: self.has(Extra::Shadows),
            letters: if self.has(Extra::Words) {
                Letters::Words
            } else {
                Letters::Outlines
            },
            ..Order::new(self.kind(), to)
        }
    }
}

/// What there is to export.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Things {
    /// The layers: what is selected, or else every screen of the page.
    pub layers: Vec<Path>,
    /// What to call them.
    pub title: String,
    /// How many variables the design has.
    pub variables: usize,
}

impl Things {
    /// Looks at what a hand has selected.
    #[must_use]
    pub fn of(hand: &Hand) -> Self {
        let doc = hand.view().doc();
        let picked = hand.picked();
        let layers = if picked.is_empty() {
            layers_of(doc, &[hand.page().into()])
        } else {
            picked.to_vec()
        };
        let title = match &layers[..] {
            [] => "Nothing is on this page".to_owned(),
            [only] => called(hand, only),
            _ if !picked.is_empty() => format!("{} layers", layers.len()),
            _ => {
                let is_screen = |path: &Path| {
                    let own = doc.layer(path.first());
                    own.is_some_and(|own| matches!(own.kind, LayerKind::Frame | LayerKind::Use))
                };
                let what = if layers.iter().all(is_screen) {
                    "screens"
                } else {
                    "layers"
                };
                format!("All {} {what}", layers.len())
            }
        };
        Self {
            layers,
            title,
            variables: doc.vars().len(),
        }
    }

    /// Whether there are any of these.
    #[must_use]
    pub const fn has(&self, of: Of) -> bool {
        match of {
            Of::Layers => !self.layers.is_empty(),
            Of::Variables => self.variables > 0,
        }
    }

    /// What is exported, for people.
    #[must_use]
    pub fn said(&self, of: Of) -> String {
        match (of, self.variables) {
            (Of::Layers, _) => self.title.clone(),
            (Of::Variables, 1) => "One variable".to_owned(),
            (Of::Variables, count) => format!("{count} variables"),
        }
    }
}

/// What a layer is called. A part of a component goes by its own name.
fn called(hand: &Hand, path: &Path) -> String {
    let view = hand.view();
    let doc = view.doc();
    let own = path.as_id().and_then(|id| doc.layer(id));
    if let Some(own) = own {
        return name_of(doc, own);
    }
    let laid = view.holder(path);
    let placed = laid.as_ref().and_then(|laid| laid.find(path));
    placed.map_or_default(|placed| placed.node.name.to_string())
}

/// How a stretch of code is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// It is only a remark.
    Remark,
    /// It is in quotes.
    Quote,
    /// It is a colour.
    Color,
}

/// What is special in a line of code, from left to right.
#[must_use]
pub fn tones(line: &str, kind: Kind) -> Vec<(Range<usize>, Tone)> {
    let has_slashes = matches!(kind, Kind::Dart | Kind::Swift | Kind::Rust);
    let quote = if kind == Kind::Dart { "'" } else { "\"" };
    let mut all = Vec::new();
    let mut at = 0;
    while let Some(letter) = line[at..].chars().next() {
        let rest = &line[at..];
        let closed = |open: &str, close: &str| {
            let inner = rest.strip_prefix(open)?;
            Some(
                inner
                    .find(close)
                    .map_or(rest.len(), |end| open.len() + end + close.len()),
            )
        };
        let own = if has_slashes && rest.starts_with("//") {
            Some((rest.len(), Tone::Remark))
        } else if let Some(end) = closed("/*", "*/").or_else(|| closed("<!--", "-->")) {
            Some((end, Tone::Remark))
        } else if let Some(end) = closed(quote, quote) {
            Some((end, Tone::Quote))
        } else {
            let hex = rest.strip_prefix('#').or_else(|| rest.strip_prefix("0x"));
            hex.and_then(|digits| {
                let is_hex = |letter: char| letter.is_ascii_hexdigit() || letter == '_';
                let count = digits.chars().take_while(|own| is_hex(*own)).count();
                let end = rest.len() - digits.len() + count;
                let is_word = rest[end..].starts_with(|own: char| own.is_alphanumeric());
                (matches!(count, 3 | 4 | 6 | 8 | 9) && !is_word).then_some((end, Tone::Color))
            })
        };
        let end = match own {
            Some((end, tone)) => {
                all.push((at..at + end, tone));
                end
            }
            None => letter.len_utf8(),
        };
        at += end;
    }
    all
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
