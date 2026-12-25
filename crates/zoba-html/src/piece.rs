//
//  Zoba
//  piece.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The parts of a page on their way to being layers: each with its look and
//! its place, before anybody has thought about layouts.

use serde_json::{Value as Json, json};
use zoba_doc::Rect;
use zoba_file::JsonMap;

/// How far apart two sides may be and still be the same.
pub(crate) const NEAR: f64 = 0.75;

/// When something is painted, on the whole: when each thing in it is, added up,
/// and how many those are.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Painted {
    sum: f64,
    count: f64,
}

impl Painted {
    #[expect(clippy::cast_precision_loss, reason = "a place in a list")]
    pub const fn at(own: i64) -> Self {
        Self {
            sum: own as f64,
            count: 1.0,
        }
    }

    /// Both together.
    pub fn and(self, other: Self) -> Self {
        Self {
            sum: self.sum + other.sum,
            count: self.count + other.count,
        }
    }

    pub fn mean(self) -> f64 {
        self.sum / self.count.max(1.0)
    }

    /// What is painted later lies on top. Of two that are in between each other
    /// it is the one that mostly comes later.
    pub fn is_after(self, other: Self) -> bool {
        self.mean() > other.mean()
    }
}

/// Something that can be seen, or that holds such things.
#[derive(Clone, Debug, Default)]
pub(crate) struct Piece {
    pub what: What,
    /// Where it is on the page, as if nothing was turned.
    pub rect: Rect,
    /// How it looks, as layers have it.
    pub keys: JsonMap,
    pub name: Name,
    /// What it was on the page, for whoever writes its code.
    pub about: String,
    /// When it is painted. What comes later lies on top.
    pub paint: i64,
    /// Whether its place is given, whatever stands around it.
    pub is_free: bool,
    /// Whether it hides what sticks out of it.
    pub clips: bool,
    pub hint: Hint,
}

/// What a piece is.
#[derive(Clone, Debug, Default)]
pub(crate) enum What {
    /// A box with others in it.
    #[default]
    Box,
    /// The same with what it holds.
    Holds(Vec<Piece>),
    Text(Words),
    /// A layer of its own, which its keys tell.
    Layer,
}

/// The words of a piece.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Words {
    /// The parts that look the same, as layers have them.
    pub runs: Vec<JsonMap>,
    /// Where the browser breaks lines by itself, in bytes.
    pub breaks: Vec<usize>,
    /// How wide the widest of them is.
    pub width: f64,
    /// Whether they break when they reach the end of their box.
    pub wraps: bool,
    /// The most lines that are shown, where it is cut off.
    pub most: Option<usize>,
    pub align: Align,
    /// Whether Zoba has the fonts.
    pub is_same: bool,
    /// Whether nothing tells where their lines break, as in a large field.
    pub is_open: bool,
}

/// Where something is across a line, or words in their box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Align {
    #[default]
    Start,
    Center,
    End,
    /// From one side to the other.
    Stretch,
    Baseline,
}

/// What to call a layer, and how good a name it is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Name {
    pub words: String,
    /// The higher, the more it says.
    pub rank: u8,
}

impl Name {
    pub fn new(words: impl Into<String>, rank: u8) -> Self {
        Self {
            words: words.into(),
            rank,
        }
    }

    /// The one that says more. When both say as much, this one.
    pub fn or(self, other: Self) -> Self {
        if other.rank > self.rank { other } else { self }
    }
}

/// How a browser came to the size of something along one side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Side {
    /// As large as what is in it.
    #[default]
    Hug,
    /// As large as it is given room for.
    Fill,
    /// As its styles say.
    Is,
}

/// What a browser was told about where to put things.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Hint {
    pub flow: Flow,
    pub w: Side,
    pub h: Side,
    /// The most it may be wide, when it is.
    pub most: Option<f64>,
    /// The least it may be high, when it is no higher.
    pub least: Option<f64>,
    /// How much it wants of the room that is left, along a line.
    pub grows: f64,
    /// The space inside its edges, with its border.
    pub padding: [f64; 4],
    /// Whether it is held by the right side, or the bottom.
    pub ends: (bool, bool),
    /// Where the others go across a line, if it says so.
    pub align: Option<Align>,
    /// The columns and rows of a grid that it takes.
    pub span: (usize, usize),
}

/// How things in a box follow each other.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Flow {
    /// One below the other, or lines of text.
    #[default]
    Block,
    /// Beside each other, and in lines when they wrap.
    Row {
        wraps: bool,
        justify: Justify,
    },
    Column {
        justify: Justify,
    },
    /// The columns with how wide each came out, and the space between two.
    Grid {
        columns: Vec<(Track, f64)>,
        gap: f64,
    },
}

/// Where the room that is left goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Justify {
    #[default]
    Start,
    Center,
    End,
    Between,
    Around,
    Evenly,
}

/// How wide a column of a grid is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Track {
    Share(f64),
    Is(f64),
    Hug,
}

impl Piece {
    /// What is in it.
    pub fn kids(&self) -> &[Self] {
        match &self.what {
            What::Holds(kids) => kids,
            _ => &[],
        }
    }

    /// Whether it only holds others, and can't be seen itself.
    pub fn is_bare(&self) -> bool {
        matches!(self.what, What::Box | What::Holds(_)) && self.keys.is_empty() && !self.clips
    }

    pub fn set(&mut self, key: &str, value: impl Into<Json>) {
        self.keys.insert(key.to_owned(), value.into());
    }

    /// Everything that can be seen of it and in it.
    pub fn reach(&self) -> Rect {
        if self.clips {
            return self.rect;
        }
        let kids = self.kids().iter().map(Self::reach);
        kids.fold(self.rect, |all, own| all.union(&own))
    }

    /// When it is painted, with everything in it.
    pub fn painted(&self) -> Painted {
        let own = Painted::at(self.paint);
        // What only hides others isn't painted.
        let kids = self
            .kids()
            .iter()
            .filter(|kid| !kid.keys.contains_key("mask"));
        let all = kids.map(Self::painted).reduce(Painted::and);
        match all {
            None => own,
            Some(all) if self.is_bare() => all,
            Some(all) => all.and(own),
        }
    }
}

/// Whether two boxes are the same, as far as anybody can see.
pub(crate) fn same(a: &Rect, b: &Rect) -> bool {
    let near = |a: f64, b: f64| (a - b).abs() <= NEAR;
    near(a.x, b.x) && near(a.y, b.y) && near(a.right(), b.right()) && near(a.bottom(), b.bottom())
}

/// Leaves out what is there for the browser alone: boxes that nobody sees and
/// that hold nothing, or only one thing. `around` is how things follow each
/// other where it stands.
pub(crate) fn tidy(mut own: Piece, around: &Flow) -> Option<Piece> {
    let kids = match std::mem::take(&mut own.what) {
        What::Box => Vec::new(),
        What::Holds(kids) => kids,
        other => {
            own.what = other;
            return Some(own);
        }
    };
    let flow = own.hint.flow.clone();
    let kids = kids.into_iter().filter_map(|kid| tidy(kid, &flow));
    let mut kids: Vec<Piece> = kids.collect();
    if own.clips && !cuts(&own, &kids) {
        own.clips = false;
        // Corners alone can't be seen.
        if own.keys.keys().all(|key| key == "radius") {
            own.keys.clear();
        }
    }
    if kids.is_empty() {
        return (!own.is_bare()).then_some(own);
    }
    if kids.len() == 1 {
        let kid = kids.remove(0);
        return Some(joined(own, kid, around));
    }
    own.what = What::Holds(kids);
    Some(own)
}

/// A page without the boxes between it and its parts: header, sections and
/// footer stand right in it.
pub(crate) fn flat(mut page: Piece) -> Piece {
    let What::Holds(kids) = std::mem::take(&mut page.what) else {
        return page;
    };
    let mut parts = Vec::with_capacity(kids.len());
    let is_wide = |own: &Piece| !own.is_free && (own.rect.w - page.rect.w).abs() <= NEAR;
    for kid in kids {
        let is_between = kid.is_bare()
            && is_wide(&kid)
            && matches!(kid.hint.flow, Flow::Block | Flow::Column { .. })
            && kid.kids().iter().all(is_wide);
        if is_between && let What::Holds(own) = flat(kid.clone()).what {
            parts.extend(own);
        } else {
            parts.push(kid);
        }
    }
    page.what = What::Holds(parts);
    page
}

/// Whether a box hides anything of what is in it, or rounds its corners.
fn cuts(own: &Piece, kids: &[Piece]) -> bool {
    let rect = own.rect;
    let reaches = |over: f64| {
        kids.iter().any(|kid| {
            let kid = kid.reach();
            kid.x < rect.x - over
                || kid.y < rect.y - over
                || kid.right() > rect.right() + over
                || kid.bottom() > rect.bottom() + over
        })
    };
    if reaches(NEAR) {
        return true;
    }
    // What touches a round corner loses its own.
    let largest = |own: &Json| match own {
        Json::Array(all) => all.iter().filter_map(Json::as_f64).fold(0.0, f64::max),
        own => own.as_f64().unwrap_or(0.0),
    };
    let radius = own.keys.get("radius").map_or(0.0, largest);
    let is_filled = |kid: &Piece| !kid.keys.is_empty() || !kid.kids().is_empty();
    let near_corner = |kid: &Piece| {
        let kid = kid.reach();
        let (left, right) = (kid.x - rect.x, rect.right() - kid.right());
        let (top, bottom) = (kid.y - rect.y, rect.bottom() - kid.bottom());
        // A round corner takes away three tenths of its radius at most.
        left.min(right) + top.min(bottom) < radius * 0.6
    };
    radius > 1.0
        && kids
            .iter()
            .any(|kid| !matches!(kid.what, What::Text(_)) && is_filled(kid) && near_corner(kid))
}

/// A box and the only thing in it, as one where that looks the same.
fn joined(mut own: Piece, mut kid: Piece, around: &Flow) -> Piece {
    let is_same = same(&own.rect, &kid.rect);
    // In a column nobody needs a box that only makes room: what stands in it
    // is as far from the others as it was.
    let is_stacked = matches!(around, Flow::Block | Flow::Column { .. }) && !own.is_free;
    // How large something is that stands anywhere matters to nothing.
    let is_nothing = own.is_free && kid.is_free;
    if own.is_bare() && (is_same || is_nothing || (is_stacked && !kid.is_free)) {
        kid.name = std::mem::take(&mut own.name).or(kid.name);
        kid.is_free = own.is_free;
        kid.paint = kid.paint.max(own.paint);
        if is_same {
            let (flow, padding) = (kid.hint.flow, kid.hint.padding);
            kid.hint = Hint {
                flow,
                padding,
                ..own.hint
            };
        }
        if kid.about.is_empty() {
            kid.about = own.about;
        }
        return kid;
    }
    if kid.is_bare() && !kid.is_free {
        // What is in it goes on the way it did, only in the box around it.
        own.name = own.name.or(kid.name);
        if own.about.is_empty() {
            own.about = kid.about;
        }
        let around = [
            kid.rect.y - own.rect.y,
            own.rect.right() - kid.rect.right(),
            own.rect.bottom() - kid.rect.bottom(),
            kid.rect.x - own.rect.x,
        ];
        // What is left below it in a box that isn't as high because of what is
        // in it is no space that anybody asked for.
        let told = own.hint.padding;
        let is_at_top = (around[0] - told[0]).abs() <= NEAR;
        let is_left = own.hint.h != Side::Hug && is_at_top && around[2] > told[2] + NEAR;
        for (side, room) in around.into_iter().enumerate() {
            let room = if side == 2 && is_left { told[2] } else { room };
            own.hint.padding[side] = (room + kid.hint.padding[side]).max(0.0);
        }
        own.hint.flow = kid.hint.flow;
        own.what = kid.what;
        return own;
    }
    own.what = What::Holds(vec![kid]);
    own
}

/// Several paints as layers have them: one alone, or all of them.
pub(crate) fn paints(mut all: Vec<Json>) -> Json {
    if all.len() == 1 {
        all.remove(0)
    } else {
        Json::Array(all)
    }
}

/// A number without more places than anybody can see.
pub(crate) fn number(value: f64) -> Json {
    let value = (value * 100.0).round() / 100.0;
    if value.fract() == 0.0 && value.abs() < 1e15 {
        #[expect(clippy::cast_possible_truncation, reason = "a whole number")]
        return json!(value as i64);
    }
    json!(value)
}

#[cfg(test)]
#[path = "piece_tests.rs"]
mod tests;
