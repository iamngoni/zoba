//
//  Zoba
//  arrange.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Finds the layouts behind the places of things.
//!
//! What counts is where everything is. What the browser was told only decides
//! between ways that look the same. Things that are unevenly far apart become
//! groups of what is close together, which is how a person would do it, and
//! what overlaps is placed freely.

use serde_json::Value as Json;
use zoba_doc::Rect;
use zoba_file::JsonMap;

use crate::piece::{Align, Flow, Hint, Justify, Painted, Piece, Side, Track, What, Words};

/// How far apart two places may be and still be meant to be the same.
const NEAR: f64 = 1.0;

/// Two things that share no more than this don't lie over each other: borders
/// that fall together, or lines of letters with little room.
const SLIM: f64 = 2.0;

/// Two layers that lie over each other, by their marks.
#[derive(Clone, Copy, Debug)]
struct Crossing {
    below: usize,
    above: usize,
    smaller: usize,
}

/// How a layer gets its size along one side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Size {
    Hug,
    Fill,
    /// As large as it is on the page.
    #[default]
    Is,
}

/// How a frame places what is in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Way {
    #[default]
    Free,
    Row,
    Column,
    Grid(Vec<Track>),
}

/// The layout of a frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Plan {
    pub way: Way,
    /// Between rows, and between columns.
    pub gap: (f64, f64),
    pub padding: [f64; 4],
    pub justify: Justify,
    pub align: Align,
    pub wraps: bool,
}

/// A layer on its way into a design.
#[derive(Clone, Debug, Default)]
pub(crate) struct Layer {
    pub keys: JsonMap,
    pub name: String,
    /// How much its name says.
    pub rank: u8,
    pub about: String,
    /// Where it is on the page, as if nothing was turned.
    pub rect: Rect,
    pub w: Size,
    pub h: Size,
    /// The most it may be wide, and the least it may be high.
    pub most: Option<f64>,
    pub least: Option<f64>,
    pub words: Option<Words>,
    /// What a frame does with its layers. Others have none.
    pub plan: Option<Plan>,
    pub kids: Vec<Layer>,
    /// Whether it stands outside of the layout around it.
    pub is_free: bool,
    /// Whether it is held by the right side, or the bottom.
    pub ends: (bool, bool),
    pub span: (usize, usize),
    pub clips: bool,
    /// What the browser was told.
    pub hint: Hint,
    /// Whether its layout was looked for a second time.
    pub is_again: bool,
    paint: Painted,
    /// When it is painted itself, without what is in it.
    at: i64,
    /// Which one it is of those that are being placed, from 1.
    mark: usize,
}

/// One of the two ways things can follow each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Axis {
    Across,
    Down,
}

impl Axis {
    pub const fn other(self) -> Self {
        match self {
            Self::Across => Self::Down,
            Self::Down => Self::Across,
        }
    }

    pub fn start(self, own: &Rect) -> f64 {
        match self {
            Self::Across => own.x,
            Self::Down => own.y,
        }
    }

    pub fn end(self, own: &Rect) -> f64 {
        match self {
            Self::Across => own.right(),
            Self::Down => own.bottom(),
        }
    }

    pub fn size(self, own: &Rect) -> f64 {
        match self {
            Self::Across => own.w,
            Self::Down => own.h,
        }
    }

    /// What belongs to it, of something for each of the two.
    pub const fn of(self, own: (bool, bool)) -> bool {
        match self {
            Self::Across => own.0,
            Self::Down => own.1,
        }
    }

    /// The first and the last of the space on four sides.
    pub const fn sides(self, own: [f64; 4]) -> (f64, f64) {
        match self {
            Self::Across => (own[3], own[1]),
            Self::Down => (own[0], own[2]),
        }
    }

    const fn put(self, own: &mut [f64; 4], (start, end): (f64, f64)) {
        match self {
            Self::Across => (own[3], own[1]) = (start, end),
            Self::Down => (own[0], own[2]) = (start, end),
        }
    }

    pub const fn side(self, own: &Hint) -> Side {
        match self {
            Self::Across => own.w,
            Self::Down => own.h,
        }
    }

    pub const fn given(self, own: &Layer) -> Size {
        match self {
            Self::Across => own.w,
            Self::Down => own.h,
        }
    }

    /// Decides how it gets its size. Limits only count for what may still
    /// become larger or smaller.
    pub const fn give(self, own: &mut Layer, size: Size) {
        match self {
            Self::Across => {
                own.w = size;
                if !matches!(size, Size::Fill) {
                    own.most = None;
                }
            }
            Self::Down => {
                own.h = size;
                if !matches!(size, Size::Hug) {
                    own.least = None;
                }
            }
        }
    }
}

const fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= NEAR
}

/// The box around several.
fn around(all: &[Layer]) -> Rect {
    let rects = all.iter().map(|own| own.rect);
    rects.reduce(|a, b| a.union(&b)).unwrap_or_default()
}

/// When several are painted.
fn painted(all: &[Layer]) -> Painted {
    let paints = all.iter().map(|own| own.paint);
    paints.reduce(Painted::and).unwrap_or_default()
}

/// Turns pieces into layers with layouts.
pub(crate) fn arrange(piece: Piece) -> Layer {
    let (paint, at) = (piece.painted(), piece.paint);
    let Piece {
        what,
        rect,
        keys,
        name,
        about,
        is_free,
        clips,
        hint,
        ..
    } = piece;
    let mut own = Layer {
        keys,
        name: name.words,
        rank: name.rank,
        about,
        rect,
        is_free,
        clips,
        ends: hint.ends,
        span: hint.span,
        paint,
        at,
        ..Layer::default()
    };
    match what {
        What::Text(words) => own.words = Some(words),
        What::Box | What::Layer => {}
        What::Holds(kids) => {
            let kids = kids.into_iter().map(arrange).collect();
            let (plan, kids) = planned(kids, &rect, &hint);
            own.plan = Some(plan);
            own.kids = kids;
        }
    }
    own.hint = hint;
    own
}

/// Looks for another layout of what is in a layer, which only goes by where
/// things are.
pub(crate) fn again(own: &mut Layer) {
    own.is_again = true;
    let hint = Hint {
        flow: Flow::Block,
        ..own.hint.clone()
    };
    let (plan, kids) = planned(std::mem::take(&mut own.kids), &own.rect, &hint);
    own.plan = Some(plan);
    own.kids = kids;
}

/// The layout of what is in a box, with the layers in their order. Those with
/// places of their own stand between the others where they are painted.
fn planned(kids: Vec<Layer>, rect: &Rect, hint: &Hint) -> (Plan, Vec<Layer>) {
    let mut kids = loosened(kids);
    for (at, kid) in kids.iter_mut().enumerate() {
        kid.mark = at + 1;
    }
    let over = crossings(&kids);
    loop {
        let (free, flow): (Vec<_>, Vec<_>) = kids.into_iter().partition(|kid| kid.is_free);
        let boxed = flow.into_iter().map(boxed).collect();
        let (plan, mut all) = plan(boxed, rect, hint);
        for one in in_order(free) {
            let at = place(&one, &all);
            all.insert(at, one);
        }
        // What comes first in a layout lies below the rest. A bar that stays
        // on top of what is under it can't stand in line with that.
        let lifted = lifted(&all, &over);
        if lifted.is_empty() {
            return (plan, all);
        }
        kids = marked(all);
        for kid in &mut kids {
            kid.is_free |= lifted.contains(&kid.mark);
        }
    }
}

/// Layers as they are painted.
fn in_order(mut kids: Vec<Layer>) -> Vec<Layer> {
    kids.sort_by(|a, b| a.paint.mean().total_cmp(&b.paint.mean()));
    kids
}

/// Boxes that nobody sees give way to what is in them, where only their empty
/// room lies over others. A paragraph beside a picture that floats is as wide
/// as if there was none.
fn loosened(kids: Vec<Layer>) -> Vec<Layer> {
    let is_loose = |own: &Layer| {
        let is_bare = own.keys.is_empty() && !own.clips && own.plan.is_some();
        is_bare && !own.is_free && own.kids.len() > 1
    };
    let gives_way = |at: usize| {
        let own = &kids[at];
        let mut others = kids.iter().enumerate();
        let mut over = others
            .by_ref()
            .filter(|(nth, other)| *nth != at && !other.is_free)
            .filter(|(_, other)| common(&own.rect, &other.rect).is_some())
            .peekable();
        let is_clear = |other: &Layer| {
            let mut inner = own.kids.iter().filter_map(reach);
            inner.all(|kid| common(&kid, &other.rect).is_none())
        };
        is_loose(own) && over.peek().is_some() && over.all(|(_, other)| is_clear(other))
    };
    let ways: Vec<bool> = (0..kids.len()).map(gives_way).collect();
    let mut all = Vec::with_capacity(kids.len());
    for (own, gives_way) in kids.into_iter().zip(ways) {
        if gives_way {
            all.extend(own.kids);
        } else {
            all.push(own);
        }
    }
    all
}

/// Where both of two boxes are, if one can see that they lie over each other.
fn common(a: &Rect, b: &Rect) -> Option<Rect> {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    let both = Rect::new(
        x,
        y,
        a.right().min(b.right()) - x,
        a.bottom().min(b.bottom()) - y,
    );
    (both.w > SLIM && both.h > SLIM).then_some(both)
}

/// Whether a layer shows something itself.
fn is_painted(own: &Layer) -> bool {
    if own.keys.contains_key("mask") {
        return false;
    }
    let is_leaf = own.plan.is_none() && !own.keys.is_empty();
    let shows = |key: &str| own.keys.contains_key(key);
    own.words.is_some() || is_leaf || ["fill", "stroke", "effects"].into_iter().any(shows)
}

/// Everything that can be seen of a layer and in it.
fn reach(own: &Layer) -> Option<Rect> {
    if own.clips {
        return Some(own.rect);
    }
    let kids = own.kids.iter().filter_map(reach);
    let rects = is_painted(own).then_some(own.rect).into_iter().chain(kids);
    rects.reduce(|all, own| all.union(&own))
}

/// Something that can be seen: where, when it is painted, and whether it is
/// words.
struct Seen {
    rect: Rect,
    at: i64,
    is_text: bool,
}

/// What can be seen of a layer in an area.
fn seen(own: &Layer, area: &Rect, to: &mut Vec<Seen>) {
    let here = common(&own.rect, area);
    if is_painted(own) {
        to.extend(here.map(|rect| Seen {
            rect,
            at: own.at,
            is_text: own.words.is_some(),
        }));
    }
    let area = if own.clips { here } else { Some(*area) };
    if let Some(area) = area {
        own.kids.iter().for_each(|kid| seen(kid, &area, to));
    }
}

/// Whether the second of two layers lies over the first. None when they don't
/// touch. Of two that are in between each other it is the one whose words are
/// over the other, so that all words can be read, or else the one that mostly
/// comes later.
fn lies_over(a: &Layer, b: &Layer, both: &Rect) -> Option<bool> {
    let (mut first, mut second) = (Vec::new(), Vec::new());
    seen(a, both, &mut first);
    seen(b, both, &mut second);
    let (mut over, mut words) = (0.0, [0.0; 2]);
    for a in &first {
        for b in &second {
            let area = common(&a.rect, &b.rect).map_or(0.0, |own| own.w * own.h);
            if b.at > a.at {
                over += area;
                words[1] += if b.is_text { area } else { 0.0 };
            } else {
                over -= area;
                words[0] += if a.is_text { area } else { 0.0 };
            }
        }
    }
    match words {
        [0.0, own] if own > 0.0 => Some(true),
        [own, 0.0] if own > 0.0 => Some(false),
        _ => (over != 0.0).then_some(over > 0.0),
    }
}

/// Which of some layers lie over each other: the lower one of each two, the
/// upper one, and which of them is smaller.
fn crossings(kids: &[Layer]) -> Vec<Crossing> {
    let reaches: Vec<_> = kids.iter().map(reach).collect();
    let mut all = Vec::new();
    for (a, first) in reaches.iter().enumerate() {
        for (b, second) in reaches.iter().enumerate().skip(a + 1) {
            let both = first.as_ref().zip(second.as_ref());
            let Some(both) = both.and_then(|(first, second)| common(first, second)) else {
                continue;
            };
            let Some(is_over) = lies_over(&kids[a], &kids[b], &both) else {
                continue;
            };
            let size = |at: usize| kids[at].rect.w * kids[at].rect.h;
            let smaller = if size(a) < size(b) { a + 1 } else { b + 1 };
            let (below, above) = if is_over {
                (a + 1, b + 1)
            } else {
                (b + 1, a + 1)
            };
            all.push(Crossing {
                below,
                above,
                smaller,
            });
        }
    }
    all
}

/// The layers that can't be in line with the others, because they would lie
/// under what they are over, or over what they are under.
fn lifted(kids: &[Layer], over: &[Crossing]) -> Vec<usize> {
    /// The marks in their order, each with whether that layer is lifted.
    fn marks(kids: &[Layer], to: &mut Vec<(usize, bool)>) {
        for kid in kids {
            if kid.mark > 0 {
                to.push((kid.mark, kid.is_free));
            } else {
                marks(&kid.kids, to);
            }
        }
    }
    if over.is_empty() {
        return Vec::new();
    }
    let mut order = Vec::new();
    marks(kids, &mut order);
    let place = |mark: usize| order.iter().position(|(own, _)| *own == mark);
    let lift = |own: &Crossing| {
        let (below, above) = (place(own.below)?, place(own.above)?);
        let both = [own.smaller, own.below, own.above];
        let is_down = |mark: &usize| order.contains(&(*mark, false));
        both.into_iter().find(is_down).filter(|_| above < below)
    };
    over.iter().filter_map(lift).collect()
}

/// The layers that were placed, without the boxes that only came from that.
fn marked(kids: Vec<Layer>) -> Vec<Layer> {
    let mut all = Vec::with_capacity(kids.len());
    for kid in kids {
        if kid.mark > 0 {
            all.push(kid);
        } else {
            all.extend(marked(kid.kids));
        }
    }
    all.sort_by_key(|own| own.mark);
    all
}

/// Where something with a place of its own goes among others: over what it
/// covers, and under what covers it.
fn place(one: &Layer, kids: &[Layer]) -> usize {
    let usual = kids.iter().position(|kid| kid.paint.is_after(one.paint));
    let usual = usual.unwrap_or(kids.len());
    let Some(own) = reach(one) else { return usual };
    let (mut least, mut most) = (0, kids.len());
    for (at, kid) in kids.iter().enumerate() {
        let both = reach(kid).and_then(|kid| common(&kid, &own));
        match both.and_then(|both| lies_over(kid, one, &both)) {
            Some(true) => least = at + 1,
            Some(false) => most = most.min(at),
            None => {}
        }
    }
    if least <= most {
        usual.clamp(least, most)
    } else {
        usual
    }
}

/// A turned layer in a box that is as large as if it wasn't turned, because
/// that is the room a browser gives it. Others stay as they are.
fn boxed(own: Layer) -> Layer {
    let angle = own.keys.get("rotate").and_then(Json::as_f64);
    let angle = angle.map_or(0.0, |own| own.rem_euclid(180.0));
    let is_same = angle < 0.01 || ((angle - 90.0).abs() < 0.01 && near(own.rect.w, own.rect.h));
    if is_same || own.is_free {
        return own;
    }
    Layer {
        name: own.name.clone(),
        rank: own.rank,
        rect: own.rect,
        paint: own.paint,
        plan: Some(Plan::default()),
        hint: Hint {
            w: Side::Is,
            h: Side::Is,
            ..Hint::default()
        },
        kids: vec![own],
        ..Layer::default()
    }
}

/// The layout of some layers in a box, and the layers in its order.
fn plan(kids: Vec<Layer>, frame: &Rect, hint: &Hint) -> (Plan, Vec<Layer>) {
    if kids.is_empty() {
        return (Plan::default(), kids);
    }
    if let Flow::Grid { columns, gap } = &hint.flow
        && let Some(plan) = grid(&kids, frame, hint, columns, *gap)
    {
        return (plan, kids);
    }
    if matches!(hint.flow, Flow::Row { wraps: true, .. })
        && let Some(plan) = wrapped(&kids, frame, hint)
    {
        return (plan, kids);
    }
    let first = match hint.flow {
        Flow::Row { .. } => Axis::Across,
        _ => Axis::Down,
    };
    // Where things go across a line is only told for the line that the browser
    // made of them.
    let along = match hint.flow {
        Flow::Row { .. } | Flow::Grid { .. } => Some(Axis::Across),
        Flow::Column { .. } => Some(Axis::Down),
        Flow::Block => None,
    };
    let told = |axis: Axis| Hint {
        align: hint.align.filter(|_| along == Some(axis)),
        ..hint.clone()
    };
    for axis in [first, first.other()] {
        let (order, groups) = cut(&kids, axis, axis == first);
        if groups.len() == kids.len() {
            return line_or_free(sorted(kids, &order), axis, frame, &told(axis));
        }
    }
    // Neither one below the other nor beside each other: lines of columns, or
    // columns of lines.
    for axis in [Axis::Down, Axis::Across] {
        let (order, groups) = cut(&kids, axis, false);
        if groups.len() < 2 {
            continue;
        }
        let mut rest = sorted(kids, &order);
        let mut parts = Vec::with_capacity(groups.len());
        for count in groups {
            let left = rest.split_off(count);
            parts.push(made(rest));
            rest = left;
        }
        return line_or_free(parts, axis, frame, &told(axis));
    }
    (Plan::default(), in_order(kids))
}

/// Layers one after another, or wherever they are when no line is like that.
fn line_or_free(kids: Vec<Layer>, axis: Axis, frame: &Rect, hint: &Hint) -> (Plan, Vec<Layer>) {
    line(kids, axis, frame, hint).unwrap_or_else(|kids| (Plan::default(), in_order(kids)))
}

fn sorted(kids: Vec<Layer>, order: &[usize]) -> Vec<Layer> {
    let mut kids: Vec<Option<Layer>> = kids.into_iter().map(Some).collect();
    order.iter().filter_map(|at| kids[*at].take()).collect()
}

/// Several layers as one, which the page doesn't have.
fn made(mut kids: Vec<Layer>) -> Layer {
    if kids.len() == 1 {
        return kids.remove(0);
    }
    let (rect, paint) = (around(&kids), painted(&kids));
    let (plan, kids) = plan(kids, &rect, &Hint::default());
    Layer {
        rect,
        paint,
        plan: Some(plan),
        kids,
        ..Layer::default()
    }
}

/// The order of layers along an axis, and how many of them there are between
/// two clear lines across it. Those that follow each other `closely` may
/// overlap a little, as the faces of a team do.
fn cut(kids: &[Layer], axis: Axis, closely: bool) -> (Vec<usize>, Vec<usize>) {
    let mut order: Vec<usize> = (0..kids.len()).collect();
    let start = |at: usize| axis.start(&kids[at].rect);
    order.sort_by(|a, b| start(*a).total_cmp(&start(*b)));
    let mut groups: Vec<usize> = Vec::new();
    let mut end = f64::NEG_INFINITY;
    for (nth, at) in order.iter().enumerate() {
        let own = &kids[*at].rect;
        let over = if closely && nth > 0 {
            let before = &kids[order[nth - 1]].rect;
            // Both start and end after the one before, by a good part, and one
            // lies over the other. What is beside it is in no line with it.
            let least = axis.size(own).min(axis.size(before)) * 0.4;
            let across = axis.other();
            let is_over = across.start(own) < across.end(before) - NEAR
                && across.end(own) > across.start(before) + NEAR;
            is_over && axis.end(own) > end + least && axis.start(own) > axis.start(before) + least
        } else {
            false
        };
        let is_clear = axis.start(own) >= end - NEAR || over;
        match groups.last_mut() {
            Some(count) if !is_clear => *count += 1,
            _ => groups.push(1),
        }
        end = end.max(axis.end(own));
    }
    (order, groups)
}

/// Layers one after another, as a row or a column. What stands closer together
/// than the rest becomes a layer of its own. Gives them back when they start
/// where no line could.
fn line(
    mut kids: Vec<Layer>,
    axis: Axis,
    frame: &Rect,
    hint: &Hint,
) -> Result<(Plan, Vec<Layer>), Vec<Layer>> {
    if sticks_out(&kids, axis, frame, hint) {
        return Err(kids);
    }
    let mut gaps = gaps(&kids, axis);
    if !is_even(&gaps) {
        let most = gaps.iter().copied().fold(f64::MIN, f64::max);
        let mut groups: Vec<Vec<Layer>> = Vec::new();
        for (at, kid) in kids.into_iter().enumerate() {
            let is_apart = at
                .checked_sub(1)
                .is_none_or(|before| near(gaps[before], most));
            match groups.last_mut() {
                Some(group) if !is_apart => group.push(kid),
                _ => groups.push(vec![kid]),
            }
        }
        kids = groups
            .into_iter()
            .map(|group| {
                if group.len() == 1 {
                    return made(group);
                }
                let (rect, paint) = (around(&group), painted(&group));
                let align = hint.align;
                let hint = Hint {
                    align,
                    ..Hint::default()
                };
                let is_filled = axis == Axis::Down && group.iter().all(fills);
                let (plan, kids) = line_or_free(group, axis, &rect, &hint);
                Layer {
                    rect,
                    paint,
                    plan: Some(plan),
                    kids,
                    hint: Hint {
                        w: if is_filled { Side::Fill } else { Side::Hug },
                        ..Hint::default()
                    },
                    ..Layer::default()
                }
            })
            .collect();
        gaps = self::gaps(&kids, axis);
    }
    let is_beside = kids.iter().any(|kid| kid.words.is_some());
    let most = if is_beside { BESIDE_WORDS } else { SLIGHT };
    let gap = nice(mean(&gaps), gaps.len(), most);
    let (justify, along) = justified(&kids, axis, frame, hint, &gaps);
    let (align, across, kids) = aligned(kids, axis, frame, hint);
    let mut padding = [0.0; 4];
    axis.put(&mut padding, along);
    axis.other().put(&mut padding, across);
    let is_spread = matches!(
        justify,
        Justify::Between | Justify::Around | Justify::Evenly
    );
    let gap = if is_spread { 0.0 } else { gap };
    let plan = Plan {
        way: match axis {
            Axis::Across => Way::Row,
            Axis::Down => Way::Column,
        },
        gap: (gap, gap),
        padding: padding.map(|own| nice(own, 1, SLIGHT)),
        justify,
        align,
        wraps: false,
    };
    Ok((plan, kids))
}

/// Whether the first of some layers starts before their frame does, and not
/// because all of them stand in its middle or at its end.
fn sticks_out(kids: &[Layer], axis: Axis, frame: &Rect, hint: &Hint) -> bool {
    let (Some(first), Some(last)) = (kids.first(), kids.last()) else {
        return false;
    };
    let told = axis.sides(hint.padding);
    let before = axis.start(&first.rect) - axis.start(frame) - told.0;
    let after = axis.end(frame) - axis.end(&last.rect) - told.1;
    before + told.0 < -NEAR && !near(before, after) && !near(after, 0.0)
}

fn gaps(kids: &[Layer], axis: Axis) -> Vec<f64> {
    kids.windows(2)
        .map(|two| axis.start(&two[1].rect) - axis.end(&two[0].rect))
        .collect()
}

fn is_even(gaps: &[f64]) -> bool {
    let least = gaps.iter().copied().fold(f64::MAX, f64::min);
    let most = gaps.iter().copied().fold(f64::MIN, f64::max);
    gaps.is_empty() || most - least <= NEAR
}

fn mean(all: &[f64]) -> f64 {
    #[expect(clippy::cast_precision_loss, reason = "a number of layers")]
    let count = all.len().max(1) as f64;
    all.iter().sum::<f64>() / count
}

/// How much a length may change to be a whole number. An edge that is half a
/// unit further away looks different.
pub(crate) const SLIGHT: f64 = 0.26;

/// The same for lengths beside letters, which have no clear edges, and which
/// nobody makes exactly as wide as others do.
const BESIDE_WORDS: f64 = 0.6;

/// A length as a person would write it, when nobody can see the difference
/// even after so many of them.
pub(crate) fn nice(own: f64, times: usize, most: f64) -> f64 {
    #[expect(clippy::cast_precision_loss, reason = "a number of layers")]
    let times = times.max(1) as f64;
    let whole = own.round();
    if (own - whole).abs() * times <= most {
        whole
    } else {
        (own * 100.0).round() / 100.0
    }
}

/// Where the room that is left along a line goes, and the space at both ends.
fn justified(
    kids: &[Layer],
    axis: Axis,
    frame: &Rect,
    hint: &Hint,
    gaps: &[f64],
) -> (Justify, (f64, f64)) {
    let (first, last) = (&kids[0].rect, &kids[kids.len() - 1].rect);
    let lead = axis.start(first) - axis.start(frame);
    let trail = axis.end(frame) - axis.end(last);
    let told = axis.sides(hint.padding);
    let (before, after) = (lead - told.0, trail - told.1);
    let asked = match hint.flow {
        Flow::Row { justify, .. } if axis == Axis::Across => Some(justify),
        Flow::Column { justify } if axis == Axis::Down => Some(justify),
        _ => None,
    };
    let is_held = axis == Axis::Down && hint.least.is_some();
    let is_given = axis.side(hint) != Side::Hug || is_held;
    let grows = kids.iter().any(|kid| kid.hint.grows > 0.0);
    let gap = mean(gaps);
    if kids.len() > 1 && is_given && !grows {
        // Two that are further from each other than from the sides stand at
        // both ends, however much space there is.
        let is_apart =
            asked == Some(Justify::Between) || (kids.len() == 2 && gap > before.max(48.0));
        if is_apart && before > -NEAR && near(before, after) {
            let is_told = near(before, 0.0);
            let sides = if is_told { told } else { (lead, trail) };
            return (Justify::Between, sides);
        }
        if asked == Some(Justify::Around) && near(before, gap / 2.0) && near(after, gap / 2.0) {
            return (Justify::Around, told);
        }
        if asked == Some(Justify::Evenly) && near(before, gap) && near(after, gap) {
            return (Justify::Evenly, told);
        }
    }
    if near(before, 0.0) && near(after, 0.0) {
        return (Justify::Start, told);
    }
    // What is larger than its frame sticks out on both sides, or at the start.
    let is_large = before < -NEAR;
    let is_middle = near(before, after) && !near(before, 0.0);
    if is_middle && (is_given || is_large || asked == Some(Justify::Center)) {
        return (Justify::Center, told);
    }
    let is_last = near(after, 0.0) && !near(before, 0.0);
    let is_long = axis == Axis::Down && kids.iter().map(lines).sum::<usize>() > LONG;
    let is_held = (is_given && !is_long) || is_large;
    if is_last && (is_held || asked == Some(Justify::End)) {
        return (Justify::End, told);
    }
    // What is left at the end of something as large as its content is space
    // around that. In something larger it is only what is left.
    let after = if is_given && trail > told.1 {
        told.1
    } else {
        trail
    };
    (Justify::Start, (lead.max(0.0), after.max(0.0)))
}

/// Where layers are across their line.
fn aligned(
    kids: Vec<Layer>,
    axis: Axis,
    frame: &Rect,
    hint: &Hint,
) -> (Align, (f64, f64), Vec<Layer>) {
    let other = axis.other();
    let (start, end) = (other.start(frame), other.end(frame));
    let all = around(&kids);
    let (first, last) = (other.start(&all) - start, end - other.end(&all));
    let told = other.sides(hint.padding);
    // Space that nothing reaches into counts, unless something does. So does
    // what is left beside things that fill all the room they are given, or in
    // something that is only as large as what is in it. There, a hair more can
    // be because of how the letters of a line stand.
    let is_filled = axis == Axis::Down && kids.iter().any(fills);
    let is_tight = other.side(hint) == Side::Hug && hint.least.is_none();
    let is_long = kids.iter().any(|kid| lines(kid) > LONG);
    let side = |own: f64, told: f64| {
        let is_more = is_tight && own > told + if is_long { 0.0 } else { NEAR * 2.0 };
        if is_filled || is_more || own < told - NEAR {
            own.max(0.0)
        } else {
            told
        }
    };
    let space = (side(first, told.0), side(last, told.1));
    let (from, to) = (start + space.0, end - space.1);
    let place = |kid: &Layer| (other.start(&kid.rect) - from, to - other.end(&kid.rect));
    let kids: Vec<Layer> = kids
        .into_iter()
        .map(|kid| {
            let (before, after) = place(&kid);
            let is_inside = before > -NEAR && after > -NEAR && before.max(after) > NEAR;
            if axis == Axis::Down && fills(&kid) && is_inside {
                return inset(kid, (from, to));
            }
            // What starts lower than the rest and goes on to the end, or on
            // from there, has space above it.
            let is_low = before > NEAR && after < NEAR && hint.align.is_none();
            let is_high = kid.hint.h == Side::Fill || lines(&kid) > LONG;
            if axis == Axis::Across && is_low && is_high {
                lowered(kid, before)
            } else {
                kid
            }
        })
        .collect();
    let place = |kid: &Layer| (other.start(&kid.rect) - from, to - other.end(&kid.rect));
    let fits = |kid: &Layer, align: Align| {
        let (before, after) = place(kid);
        let is_all = near(before, 0.0) && near(after, 0.0);
        is_all
            || match align {
                Align::Start => near(before, 0.0),
                Align::End => near(after, 0.0),
                Align::Center => (before - after).abs() <= NEAR * 2.0,
                Align::Stretch | Align::Baseline => false,
            }
    };
    let count = |align: Align| kids.iter().filter(|kid| fits(kid, align)).count();
    // How far from their places all of them would be together.
    let away = |align: Align| -> f64 {
        let own = kids.iter().map(|kid| {
            let (before, after) = place(kid);
            match align {
                Align::Start => before.abs(),
                Align::End => after.abs(),
                _ => (before - after).abs() / 2.0,
            }
        });
        own.sum()
    };
    let mut order = [Align::Start, Align::Center, Align::End];
    if let Some(at) = order.iter().position(|own| Some(*own) == hint.align) {
        order[..=at].rotate_right(1);
    } else if axis == Axis::Across && hint.align.is_none() && kids.len() > 1 && !is_long {
        // Things in a row that are as high as each other stand in its middle,
        // unless they are there to be read from the top.
        order = [Align::Center, Align::Start, Align::End];
    }
    let mut best = order[0];
    for align in order {
        let is_as_good = count(align) == count(best) && !is_long;
        let is_closer = is_as_good && away(align) + NEAR / 2.0 < away(best);
        if count(align) > count(best) || is_closer {
            best = align;
        }
    }
    if count(best) == kids.len() {
        return (best, space, kids);
    }
    // Words of different sizes stand on one line.
    let lines: Option<Vec<f64>> = kids.iter().map(baseline).collect();
    let is_even = |own: &Vec<f64>| own.iter().all(|line| (line - own[0]).abs() <= NEAR * 2.5);
    let is_told = hint.align == Some(Align::Baseline) && kids.iter().any(|kid| kid.words.is_some());
    if axis == Axis::Across && (is_told || lines.as_ref().is_some_and(is_even)) {
        return (Align::Baseline, space, kids);
    }
    // One that stands elsewhere gets a box with all of the room, and has its
    // place in that.
    let kids = kids
        .into_iter()
        .map(|kid| {
            if fits(&kid, best) {
                return kid;
            }
            held(kid, axis, (from, to))
        })
        .collect();
    (best, space, kids)
}

/// From how many lines of text on things go by where they start. Lines are a
/// little higher or lower than on the page, and that adds up.
const LONG: usize = 4;

/// How many lines of text there are below each other.
fn lines(own: &Layer) -> usize {
    if let Some(words) = &own.words {
        let texts = words
            .runs
            .iter()
            .filter_map(|run| run.get("text")?.as_str());
        let ends = texts.map(|own| own.matches('\n').count());
        return 1 + words.breaks.len() + ends.sum::<usize>();
    }
    let Some(plan) = &own.plan else { return 0 };
    let flow = own.kids.iter().filter(|kid| !kid.is_free);
    let each: Vec<usize> = flow.map(lines).collect();
    let most = |own: &[usize]| own.iter().copied().max().unwrap_or(0);
    match &plan.way {
        Way::Row if plan.wraps => each.iter().sum(),
        Way::Row => most(&each),
        Way::Column => each.iter().sum(),
        Way::Grid(columns) => each.chunks(columns.len().max(1)).map(most).sum(),
        Way::Free => 0,
    }
}

/// About where the first line of a text stands. Letters reach as far above the
/// middle of their line in almost any font.
fn baseline(own: &Layer) -> Option<f64> {
    let words = own.words.as_ref()?;
    let number = |key: &str| words.runs.first()?.get(key)?.as_f64();
    let size = number("size").unwrap_or(16.0);
    let line = number("lineHeight").unwrap_or(1.2) * size;
    Some(size.mul_add(0.35, line / 2.0) + own.rect.y)
}

/// Something in a row with space above it. A box that nobody sees has that
/// inside.
fn lowered(mut kid: Layer, by: f64) -> Layer {
    let top = Rect::new(kid.rect.x, kid.rect.y - by, kid.rect.w, kid.rect.h + by);
    let is_bare = kid.keys.is_empty() && !kid.clips;
    if let Some(plan) = &mut kid.plan
        && is_bare
        && plan.way != Way::Free
    {
        for own in [&mut plan.padding[0], &mut kid.hint.padding[0]] {
            *own = nice(*own + by, 1, SLIGHT);
        }
        kid.rect = top;
        return kid;
    }
    let padding = [nice(by, 1, SLIGHT), 0.0, 0.0, 0.0];
    Layer {
        rect: top,
        paint: kid.paint,
        plan: Some(Plan {
            way: Way::Column,
            padding,
            ..Plan::default()
        }),
        hint: Hint {
            w: kid.hint.w,
            h: Side::Fill,
            grows: kid.hint.grows,
            most: kid.hint.most,
            padding,
            ..Hint::default()
        },
        kids: vec![kid],
        ..Layer::default()
    }
}

/// Whether something takes all the width that it is given.
fn fills(own: &Layer) -> bool {
    own.hint.w == Side::Fill && own.hint.most.is_none() && !own.is_free
}

/// Something that fills its room, but further inside than the others in its
/// column: in a box with that much space at its sides.
fn inset(kid: Layer, (from, to): (f64, f64)) -> Layer {
    let own = kid.rect;
    let padding = [0.0, to - own.right(), 0.0, own.x - from];
    let padding = padding.map(|own| nice(own.max(0.0), 1, SLIGHT));
    Layer {
        rect: Rect::new(from, own.y, to - from, own.h),
        paint: kid.paint,
        plan: Some(Plan {
            way: Way::Column,
            padding,
            ..Plan::default()
        }),
        hint: Hint {
            w: Side::Fill,
            padding,
            ..Hint::default()
        },
        kids: vec![kid],
        ..Layer::default()
    }
}

/// A layer in a box from one side of a line to the other.
fn held(kid: Layer, axis: Axis, (from, to): (f64, f64)) -> Layer {
    let own = kid.rect;
    let rect = match axis {
        Axis::Across => Rect::new(own.x, from, own.w, to - from),
        Axis::Down => Rect::new(from, own.y, to - from, own.h),
    };
    let other = axis.other();
    let paint = kid.paint;
    let mut hint = Hint {
        w: Side::Fill,
        h: Side::Fill,
        ..Hint::default()
    };
    if axis == Axis::Down {
        hint.h = Side::Hug;
        hint.flow = Flow::Row {
            wraps: false,
            justify: Justify::Start,
        };
    } else {
        hint.w = Side::Hug;
    }
    hint.grows = kid.hint.grows;
    let (plan, kids) = line_or_free(vec![kid], other, &rect, &hint);
    Layer {
        rect,
        paint,
        plan: Some(plan),
        kids,
        hint,
        ..Layer::default()
    }
}

/// Lines of things that go on in the next when there is no room left.
fn wrapped(kids: &[Layer], frame: &Rect, hint: &Hint) -> Option<Plan> {
    let mut lines: Vec<Vec<&Layer>> = Vec::new();
    for kid in kids {
        let is_next = lines
            .last()
            .and_then(|line| line.last())
            .is_some_and(|before| {
                kid.rect.x >= before.rect.right() - NEAR && kid.rect.y < before.rect.bottom()
            });
        match lines.last_mut() {
            Some(line) if is_next => line.push(kid),
            _ => lines.push(vec![kid]),
        }
    }
    if lines.len() < 2 {
        return None;
    }
    let mut across = Vec::new();
    let mut tops = Vec::new();
    for line in &lines {
        across.extend(
            line.windows(2)
                .map(|two| two[1].rect.x - two[0].rect.right()),
        );
        let top = line.iter().map(|own| own.rect.y).fold(f64::MAX, f64::min);
        let bottom = line
            .iter()
            .map(|own| own.rect.bottom())
            .fold(f64::MIN, f64::max);
        tops.push((top, bottom));
    }
    let down: Vec<f64> = tops.windows(2).map(|two| two[1].0 - two[0].1).collect();
    if !is_even(&across) || !is_even(&down) || down[0] < -NEAR {
        return None;
    }
    let left = kids.iter().map(|own| own.rect.x).fold(f64::MAX, f64::min);
    let starts = |line: &Vec<&Layer>| near(line[0].rect.x, left);
    let told = hint.padding;
    let room = frame.right() - told[1];
    let justify = if lines.iter().all(starts) {
        Justify::Start
    } else {
        let is_middle = |line: &Vec<&Layer>| {
            let (first, last) = (line[0].rect.x, line[line.len() - 1].rect.right());
            (first - (frame.x + told[3]) - (room - last)).abs() <= NEAR * 2.0
        };
        lines.iter().all(is_middle).then_some(Justify::Center)?
    };
    let first = tops[0].0 - frame.y;
    let last = frame.bottom() - tops[tops.len() - 1].1;
    let in_middle = lines.iter().all(|line| {
        let middle = |own: &&Layer| own.rect.y + own.rect.h / 2.0;
        line.iter().all(|own| near(middle(own), middle(&line[0])))
    });
    Some(Plan {
        way: Way::Row,
        gap: (
            nice(mean(&down), down.len(), SLIGHT),
            nice(mean(&across), 1, SLIGHT),
        ),
        padding: [first, told[1], last, told[3]].map(|own| nice(own.max(0.0), 1, SLIGHT)),
        justify,
        align: if in_middle {
            Align::Center
        } else {
            Align::Start
        },
        wraps: true,
    })
}

/// A grid, when everything is in it the way Zoba's grids place things: row
/// after row, each in the next columns that are free.
fn grid(
    kids: &[Layer],
    frame: &Rect,
    hint: &Hint,
    columns: &[(Track, f64)],
    gap: f64,
) -> Option<Plan> {
    if columns.len() < 2 || kids.len() < 2 {
        return None;
    }
    // One line with a column for what is left is a row: what is beside the
    // words of a page, or at both ends of a bar.
    let shares = columns
        .iter()
        .filter(|own| matches!(own.0, Track::Share(_)));
    if kids.len() <= columns.len() && shares.count() < 2 {
        return None;
    }
    let left = frame.x + hint.padding[3];
    let mut starts = Vec::with_capacity(columns.len());
    let mut at = left;
    for (_, width) in columns {
        starts.push((at, at + width));
        at += width + gap;
    }
    // Which cells are taken, a row after another.
    let mut taken: Vec<Vec<bool>> = Vec::new();
    let mut tops: Vec<f64> = Vec::new();
    let mut bottoms: Vec<f64> = Vec::new();
    let mut cursor = (0, 0);
    for kid in kids {
        let (across, down) = kid.span;
        let across = across.clamp(1, columns.len());
        let down = down.clamp(1, 50);
        let (row, column) = loop {
            let (row, column) = cursor;
            if column + across > columns.len() {
                cursor = (row + 1, 0);
                continue;
            }
            while taken.len() < row + down {
                taken.push(vec![false; columns.len()]);
            }
            let is_free = |own: &Vec<bool>| own[column..column + across].iter().all(|own| !own);
            if taken[row..row + down].iter().all(is_free) {
                break (row, column);
            }
            cursor = (row, column + 1);
        };
        for line in &mut taken[row..row + down] {
            line[column..column + across].fill(true);
        }
        let (from, to) = (starts[column].0, starts[column + across - 1].1);
        let own = &kid.rect;
        let is_in = own.x >= from - NEAR && own.right() <= to + NEAR;
        if !is_in {
            return None;
        }
        while tops.len() < row + down {
            tops.push(f64::MAX);
            bottoms.push(f64::MIN);
        }
        tops[row] = tops[row].min(own.y);
        bottoms[row + down - 1] = bottoms[row + down - 1].max(own.bottom());
    }
    let mut rows = Vec::new();
    for (at, top) in tops.iter().enumerate().skip(1) {
        let before = bottoms[at - 1];
        if *top < f64::MAX && before > f64::MIN {
            rows.push(top - before);
        }
    }
    if !is_even(&rows) || rows.iter().any(|own| *own < -NEAR) {
        return None;
    }
    // Between rows there is as much as between columns, unless one sees that
    // it isn't so.
    let row_gap = if rows.is_empty() { gap } else { mean(&rows) };
    let row_gap = nice(row_gap, rows.len(), SLIGHT);
    let first = tops.first().copied().filter(|own| *own < f64::MAX)? - frame.y;
    let last = frame.bottom() - bottoms.iter().copied().fold(f64::MIN, f64::max);
    let last = if hint.h == Side::Hug && hint.least.is_none() {
        last
    } else {
        hint.padding[2].min(last)
    };
    let mut padding = hint.padding;
    (padding[0], padding[2]) = (first.max(0.0), last.max(0.0));
    let centered = |kid: &Layer| {
        let middle = kid.rect.x + kid.rect.w / 2.0;
        starts
            .iter()
            .any(|(from, to)| near(middle, f64::midpoint(*from, *to)))
    };
    let fills = |kid: &Layer| {
        starts.iter().any(|own| near(own.0, kid.rect.x))
            && starts.iter().any(|own| near(own.1, kid.rect.right()))
    };
    let is_middle = !kids.iter().all(fills) && kids.iter().all(centered);
    Some(Plan {
        way: Way::Grid(columns.iter().map(|(track, _)| *track).collect()),
        gap: (row_gap, nice(gap, columns.len(), SLIGHT)),
        padding: padding.map(|own| nice(own, 1, SLIGHT)),
        justify: if is_middle {
            Justify::Center
        } else {
            Justify::Start
        },
        align: hint.align.unwrap_or_default(),
        wraps: false,
    })
}

/// The parts of a page get what a person would have called them.
pub(crate) fn named(own: &mut Layer) {
    if own.name.is_empty() {
        let fallback = match own.plan.as_ref().map(|plan| &plan.way) {
            Some(Way::Row) => "Row",
            Some(Way::Column) => "Stack",
            Some(Way::Grid(_)) => "Grid",
            Some(Way::Free) => "Group",
            None => "",
        };
        // Words are called what they say.
        if own.words.is_none() {
            let word = if fallback.is_empty() { "Box" } else { fallback };
            word.clone_into(&mut own.name);
        }
    }
    own.kids.iter_mut().for_each(named);
}

#[cfg(test)]
#[path = "arrange_tests.rs"]
mod tests;
