//
//  Zoba
//  settle.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Lays layers out the way Zoba does, and puts right what doesn't come out as
//! on the page.
//!
//! Everything is compared with what is next to it: a section that is lower
//! because a text above it is half a unit higher is where it should be. So
//! all faults can be seen at once, and each is put right where it arises.
//! What a layout can't do is given a size or a place in numbers.

use std::{collections::BTreeMap, sync::Arc, time::Duration};

use serde_json::Value as Json;
use zoba_doc::{At, Document, Draft, Node, Shape};
use zoba_draw::{Artist, SetText};
use zoba_file::{Id, IdMaker};
use zoba_layout::flows;
use zoba_view::{Studio, Views};

use crate::{
    arrange::{self, Axis, Layer, Plan, Size, Way},
    piece::{Align, Justify, Words},
    size, write,
};

/// How often layers are laid out at most.
const ROUNDS: usize = 16;

/// From which round on nothing but numbers will do.
const STRICT: usize = 11;

/// How long to wait for the fonts of a page.
const PATIENCE: Duration = Duration::from_secs(12);

/// How far off something may be. Half of it comes from the browser, which
/// puts letters on whole pixels, and half from lines that Zoba makes a whole
/// number of units high.
const NEAR: f64 = 1.25;

/// How much wider or narrower a text may be made for its lines to break where
/// they do on the page.
const BENDS: [f64; 10] = [0.5, -0.5, 1.0, -1.0, 1.5, 2.0, -2.0, 3.0, -3.0, 4.0];

const AXES: [Axis; 2] = [Axis::Across, Axis::Down];

/// What a text needs to break where it does on the page.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fit {
    /// Nothing.
    Same,
    /// As much room as it wants.
    Loose,
    /// A box this wide.
    Wide(f64),
    /// Lines that end where they are told to.
    Told,
}

/// Goes over layers until they come out as they are on the page. Says whether
/// they do.
pub(crate) fn settle(top: &mut Layer, studio: &Studio) -> bool {
    let views = Views::new(studio);
    for round in 0..ROUNDS {
        let patience = if round == 0 { PATIENCE } else { Duration::ZERO };
        let Some(laid) = laid(&write::json(top, None, true), &views, patience) else {
            return false;
        };
        let mut texts = Vec::new();
        gather(top, &laid.node, &mut texts);
        let fits = studio.each(&texts, |artist, text| fit(artist, text));
        let mut check = Check {
            is_strict: round >= STRICT,
            faults: fits.iter().filter(|own| **own != Fit::Same).count(),
        };
        bend(top, &mut fits.into_iter());
        check.frame(top, &laid.node, (true, true), (false, false));
        if check.faults == 0 {
            return true;
        }
    }
    false
}

/// Lays out a layer alone, once the fonts of its words are there.
pub(crate) fn laid(own: &Json, views: &Views, patience: Duration) -> Option<Arc<zoba_view::Laid>> {
    let page = Id::from_hash("page");
    let doc = Document::new("Page", Id::from_hash("design"), page);
    let mut draft = Draft::with_ids(&doc, IdMaker::seeded(1));
    let id = draft.insert_json(&page.into(), At::End, own).ok()?;
    let (doc, _) = draft.finish();
    views.settled(&doc, &[id], patience).top(id)
}

/// A text on the page, and as Zoba has it.
struct Set<'a> {
    own: &'a Words,
    words: &'a zoba_doc::Words,
    width: f64,
    /// How wide it should be.
    wanted: f64,
    /// Whether it is as wide as its words want to be.
    is_loose: bool,
}

fn gather<'a>(own: &'a Layer, node: &'a Node, to: &mut Vec<Set<'a>>) {
    if let (Some(words), Shape::Text(set)) = (&own.words, &node.shape) {
        to.push(Set {
            own: words,
            words: set,
            width: node.rect.w,
            wanted: own.rect.w,
            is_loose: own.w == Size::Hug,
        });
        return;
    }
    if own.kids.len() == node.children.len() {
        for (own, node) in own.kids.iter().zip(&node.children) {
            gather(own, node, to);
        }
    }
}

/// Where lines end for want of room, in bytes.
fn breaks(text: &str, set: &SetText) -> Vec<usize> {
    let starts = set.lines.iter().skip(1).map(|line| line.bytes.start);
    let is_soft = |at: &usize| text.get(..*at).is_some_and(|own| !own.ends_with('\n'));
    starts.filter(is_soft).collect()
}

fn fit(artist: &mut Artist, text: &Set<'_>) -> Fit {
    let own = text.own;
    if own.is_open {
        return Fit::Same;
    }
    if text.is_loose {
        // Lines that broke for want of room need that again.
        let is_broken = !own.breaks.is_empty() || own.most.is_some();
        return if is_broken {
            Fit::Wide(text.wanted)
        } else {
            Fit::Same
        };
    }
    // Its width comes from what is around it, and is put right there.
    if (text.width - text.wanted).abs() > NEAR {
        return Fit::Same;
    }
    let mut wanted = own.breaks.clone();
    if let Some(most) = own.most {
        wanted.truncate(most.saturating_sub(1));
    }
    let all: String = text.words.runs.iter().map(|run| &*run.text).collect();
    let mut breaks_at = |width: f64| breaks(&all, &artist.set(text.words, Some(width)));
    if breaks_at(text.width) == wanted || own.most == Some(1) {
        return Fit::Same;
    }
    if wanted.is_empty() {
        return Fit::Loose;
    }
    // Browsers balance the lines of headings, as if there was less room: just
    // as much as the longest of them needs.
    let longest = longest(artist, text.words, &wanted);
    let mut breaks_at = |width: f64| breaks(&all, &artist.set(text.words, Some(width)));
    let widths: Vec<f64> = BENDS
        .iter()
        .map(|by| text.width + by)
        .chain(
            [longest + 0.5, longest + 2.0]
                .into_iter()
                .filter(|own| *own < text.width),
        )
        .collect();
    if let Some(width) = widths.iter().find(|width| breaks_at(**width) == wanted) {
        return Fit::Wide(*width);
    }
    if own.is_same {
        return Fit::Told;
    }
    // In another font lines break elsewhere, and there is nothing right about
    // breaking them as this one did. But there should be as many.
    let is_as_high = |width: &&f64| breaks_at(**width).len() == wanted.len();
    let width = [text.width].iter().chain(&widths).find(is_as_high).copied();
    match width {
        Some(width) if (width - text.width).abs() > 0.01 => Fit::Wide(width),
        _ => Fit::Same,
    }
}

/// How wide the longest line of a text is when its lines end at `breaks`.
fn longest(artist: &mut Artist, words: &zoba_doc::Words, breaks: &[usize]) -> f64 {
    let mut broken = words.clone();
    let mut from = 0;
    for run in &mut broken.runs {
        let upto = from + run.text.len();
        let mut text = run.text.to_string();
        let inside = breaks
            .iter()
            .rev()
            .filter(|at| (from + 1..=upto).contains(*at));
        for at in inside {
            text.insert(at - from, '\n');
        }
        run.text = text.into();
        from = upto;
    }
    let set = artist.set(&broken, None);
    let widths = set.lines.iter().map(|line| f64::from(line.width));
    widths.fold(0.0, f64::max).ceil()
}

/// Gives texts what they need, in the order they were looked at.
fn bend(own: &mut Layer, fits: &mut impl Iterator<Item = Fit>) {
    let Some(words) = &mut own.words else {
        own.kids.iter_mut().for_each(|kid| bend(kid, fits));
        return;
    };
    // Drawn layers have no words, so there is one for each that has.
    let Some(fit) = fits.next() else { return };
    let (size, to) = match fit {
        Fit::Same => return,
        Fit::Told => return words.end_lines(),
        // It is a hair wider than its box, so its box gets as wide.
        Fit::Loose => (Size::Hug, words.width.max(1.0)),
        Fit::Wide(to) => (Size::Is, to),
    };
    let by = to - own.rect.w;
    own.rect.x -= match words.align {
        Align::Center => by / 2.0,
        Align::End => by,
        _ => 0.0,
    };
    own.rect.w = to;
    Axis::Across.give(own, size);
}

impl Words {
    /// Ends the lines where the browser does, whatever room there is.
    fn end_lines(&mut self) {
        // From the last to the first, so that the places of the others stay
        // right.
        let mut breaks = std::mem::take(&mut self.breaks);
        let mut start: usize = self.runs.iter().map(|run| text_of(run).len()).sum();
        for run in self.runs.iter_mut().rev() {
            let mut text = text_of(run).to_owned();
            start -= text.len();
            while let Some(at) = breaks.pop_if(|at| *at >= start) {
                let place = at - start;
                if text.get(..place).is_some_and(|own| own.ends_with(' ')) {
                    text.replace_range(place - 1..place, "\n");
                } else if text.is_char_boundary(place) {
                    text.insert(place, '\n');
                }
            }
            run.insert("text".to_owned(), text.into());
        }
    }
}

fn text_of(run: &zoba_file::JsonMap) -> &str {
    run.get("text").and_then(|own| own.as_str()).unwrap_or("")
}

/// Looks for what isn't as on the page, and puts it right.
struct Check {
    is_strict: bool,
    faults: usize,
}

/// How much larger something came out than it is on the page.
fn off(own: &Layer, node: &Node, axis: Axis) -> f64 {
    axis.size(&node.rect) - axis.size(&own.rect)
}

/// How much larger something may be because of the texts in it, if it is as
/// large as what is in it.
fn drift(own: &Layer, node: &Node, axis: Axis) -> (f64, f64) {
    let with_none = |own: f64| (own.min(0.0), own.max(0.0));
    if let Some(words) = &own.words {
        return match axis {
            Axis::Down => with_none(off(own, node, axis)),
            // What counts is how wide its letters are, and not how much room
            // they have on the page.
            Axis::Across if own.w == Size::Hug => with_none(node.rect.w - words.width),
            Axis::Across => (0.0, 0.0),
        };
    }
    let Some(plan) = &own.plan else {
        return (0.0, 0.0);
    };
    if axis.given(own) == Size::Is || own.kids.len() != node.children.len() {
        return (0.0, 0.0);
    }
    let all = own.kids.iter().zip(&node.children);
    let flow: Vec<(&Layer, &Node)> = all.filter(|(kid, _)| !kid.is_free).collect();
    let each = flow.iter().map(|(kid, node)| {
        let is_filled = axis.given(kid) == Size::Fill || plan.align == Align::Stretch;
        let is_line = kid.words.is_some() && axis == Axis::Across;
        if is_filled || is_line {
            drift(kid, node, axis)
        } else {
            let own = off(kid, node, axis);
            (own, own)
        }
    });
    let is_along = plan.line() == Some(axis) && !plan.wraps;
    if is_along {
        return each.fold((0.0, 0.0), |all, own| (all.0 + own.0, all.1 + own.1));
    }
    if plan.line().is_some() && !plan.wraps {
        return each.fold((0.0, 0.0), |all, own| (all.0.min(own.0), all.1.max(own.1)));
    }
    // Each line and each row can be off by the one in it that is most.
    let mut rows: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
    for (band, own) in bands(&flow, axis).iter().zip(each) {
        let row = rows.entry(band.nth).or_default();
        *row = (row.0.min(own.0), row.1.max(own.1));
    }
    rows.into_values()
        .fold((0.0, 0.0), |all, own| (all.0 + own.0, all.1 + own.1))
}

impl Plan {
    /// The way things follow each other.
    pub const fn line(&self) -> Option<Axis> {
        match self.way {
            Way::Row => Some(Axis::Across),
            Way::Column => Some(Axis::Down),
            Way::Free | Way::Grid(_) => None,
        }
    }
}

/// Whether everything in a frame is where it should be, given how large
/// it all came out.
fn has_places(own: &Layer, node: &Node) -> bool {
    let Some(plan) = &own.plan else { return true };
    let all = own.kids.iter().zip(&node.children);
    let flow: Vec<(&Layer, &Node)> = all.filter(|(kid, _)| !kid.is_free).collect();
    if plan.way == Way::Free || flow.is_empty() {
        return true;
    }
    debug_assert!(node.children.iter().all(|kid| kid.free || flows(node, kid)));
    let wanted = |kid: &Layer, axis: Axis| axis.start(&kid.rect) - axis.start(&own.rect);
    let offs = |axis: Axis| flow.iter().map(move |(kid, node)| off(kid, node, axis));
    let Some(axis) = plan.line().filter(|_| !plan.wraps) else {
        return has_cells(plan, &flow, own, node);
    };
    let rest = off(own, node, axis) - offs(axis).sum::<f64>();
    #[expect(clippy::cast_precision_loss, reason = "a number of layers")]
    let count = flow.len() as f64;
    let (lead, between) = match plan.justify {
        Justify::Start => (0.0, 0.0),
        Justify::Center => (rest / 2.0, 0.0),
        Justify::End => (rest, 0.0),
        Justify::Between if flow.len() < 2 => (0.0, 0.0),
        Justify::Between => (0.0, rest / (count - 1.0)),
        Justify::Around => (rest / count / 2.0, rest / count),
        Justify::Evenly => (rest / (count + 1.0), rest / (count + 1.0)),
    };
    let mut before: Option<(f64, f64)> = None;
    for (kid, laid) in &flow {
        let (start, is) = (wanted(kid, axis), axis.start(&laid.rect));
        let should = match before {
            None => start + lead,
            Some((end, is_end)) => is_end + (start - end) + between,
        };
        if (is - should).abs() > NEAR {
            return false;
        }
        before = Some((start + axis.size(&kid.rect), is + axis.size(&laid.rect)));
        let across = axis.other();
        let rest = off(own, node, across) - off(kid, laid, across);
        let (shift, near) = match plan.align {
            Align::Start | Align::Stretch => (0.0, NEAR),
            Align::Center => (rest / 2.0, NEAR + 0.5),
            Align::End => (rest, NEAR),
            Align::Baseline => (0.0, NEAR + 1.0),
        };
        let should = wanted(kid, across) + shift;
        if (across.start(&laid.rect) - should).abs() > near {
            return false;
        }
    }
    true
}

/// The same for things in the rows of a grid, or in several lines.
fn has_cells(plan: &Plan, flow: &[(&Layer, &Node)], own: &Layer, node: &Node) -> bool {
    let rows = bands(flow, Axis::Down);
    let columns = bands(flow, Axis::Across);
    let wanted = |kid: &Layer, axis: Axis| axis.start(&kid.rect) - axis.start(&own.rect);
    let beside = off(own, node, Axis::Across).abs();
    flow.iter().enumerate().all(|(at, (kid, laid))| {
        let is_at = |axis: Axis, by: f64, near: f64| {
            (axis.start(&laid.rect) - wanted(kid, axis) - by).abs() <= NEAR + near
        };
        let row = &rows[at];
        let is_level = match plan.align {
            Align::Start | Align::Stretch => 0.0,
            _ => row.grew.abs() + off(kid, laid, Axis::Down).abs(),
        };
        // In a line that is one of several, all before it move it along.
        let line = flow.iter().zip(&rows).filter(|(_, own)| own.nth == row.nth);
        let along: f64 = line
            .map(|((kid, laid), _)| off(kid, laid, Axis::Across).abs())
            .sum();
        let (by, near) = if plan.wraps {
            (0.0, along)
        } else {
            (columns[at].by, columns[at].grew.abs())
        };
        is_at(Axis::Down, row.by, is_level + row.loose)
            && is_at(Axis::Across, by, near + beside + columns[at].loose)
    })
}

/// The row or the column that something is in.
#[derive(Clone, Copy, Debug, Default)]
struct Band {
    nth: usize,
    /// How far those before it move it, because they came out larger.
    by: f64,
    /// How much larger it came out itself.
    grew: f64,
    /// How much of that isn't sure, because of what reaches over several.
    loose: f64,
}

/// Which rows things are in, or which columns.
fn bands(flow: &[(&Layer, &Node)], axis: Axis) -> Vec<Band> {
    let spans = |own: &Layer| match axis {
        Axis::Across => own.span.0 > 1,
        Axis::Down => own.span.1 > 1,
    };
    let mut order: Vec<usize> = (0..flow.len()).collect();
    let start = |at: usize| axis.start(&flow[at].0.rect);
    order.sort_by(|a, b| start(*a).total_cmp(&start(*b)));
    let mut all = vec![Band::default(); flow.len()];
    let mut now = Band::default();
    // Where it ends on the page, and how large it is there and here.
    let (mut end, mut sizes) = (f64::INFINITY, (0.0_f64, 0.0_f64));
    let mut inside: Vec<usize> = Vec::new();
    let mut close = |now: &mut Band, inside: &mut Vec<usize>, sizes: &mut (f64, f64)| {
        now.grew = sizes.1 - sizes.0;
        for at in inside.drain(..) {
            all[at] = *now;
        }
        *sizes = (0.0, 0.0);
        *now = Band {
            nth: now.nth + 1,
            by: now.by + now.grew,
            grew: 0.0,
            loose: now.loose,
        };
    };
    for at in order {
        let (own, node) = flow[at];
        if start(at) >= end - NEAR {
            close(&mut now, &mut inside, &mut sizes);
            end = f64::INFINITY;
        }
        inside.push(at);
        if spans(own) {
            now.loose += off(own, node, axis).abs();
        } else {
            let here = axis.end(&own.rect);
            end = if end.is_finite() { end.max(here) } else { here };
            sizes.0 = sizes.0.max(axis.size(&own.rect));
            sizes.1 = sizes.1.max(axis.size(&node.rect));
        }
    }
    close(&mut now, &mut inside, &mut sizes);
    all
}

impl Check {
    /// Compares a frame and everything in it. `is_given` says whether its
    /// width and height are known without what is in it, and `is_stretched`
    /// whether they come from what is around it.
    fn frame(
        &mut self,
        own: &mut Layer,
        node: &Node,
        is_given: (bool, bool),
        is_stretched: (bool, bool),
    ) {
        if own.plan.is_none() || own.kids.len() != node.children.len() {
            return;
        }
        for axis in AXES {
            if axis.given(own) != Size::Hug || axis.of(is_stretched) {
                continue;
            }
            let (least, most) = drift(own, node, axis);
            let own_off = off(own, node, axis);
            // One that is as large as it should be is right in any case: some
            // have a least height.
            if own_off < least.min(0.0) - NEAR || own_off > most.max(0.0) + NEAR {
                axis.give(own, Size::Is);
                self.faults += 1;
            }
        }
        self.sizes(own, node);
        if !has_places(own, node) {
            self.faults += 1;
            let is_new = self.other_plan(own, node, is_given);
            if is_new {
                // What is in it is somewhere else now.
                return;
            }
        }
        let Some(plan) = own.plan.clone() else { return };
        for (kid, node) in own.kids.iter_mut().zip(&node.children) {
            let given = |axis: Axis| match axis.given(kid) {
                Size::Is => true,
                Size::Fill => axis.of(is_given),
                Size::Hug => false,
            };
            let is_given = (given(Axis::Across), given(Axis::Down));
            let stretched = |axis: Axis| {
                let is_across = plan.line() != Some(axis);
                let is_grid = matches!(plan.way, Way::Grid(_));
                plan.align == Align::Stretch
                    && !kid.is_free
                    && is_across
                    && (!is_grid || axis == Axis::Down)
            };
            let is_stretched = (stretched(Axis::Across), stretched(Axis::Down));
            self.frame(kid, node, is_given, is_stretched);
        }
    }

    /// Looks at the layers whose size comes from the frame around them.
    fn sizes(&mut self, own: &mut Layer, node: &Node) {
        let Some(plan) = own.plan.clone() else { return };
        for axis in AXES {
            let own_off = off(own, node, axis);
            let offs: Vec<f64> = own
                .kids
                .iter()
                .zip(&node.children)
                .map(|(kid, node)| off(kid, node, axis))
                .collect();
            let is_along = plan.line() == Some(axis) && !plan.wraps;
            let is_flowing = |kid: &Layer| !kid.is_free && plan.way != Way::Free;
            let is_filled = |kid: &Layer| axis.given(kid) == Size::Fill;
            if is_along {
                let others: f64 = own
                    .kids
                    .iter()
                    .zip(&offs)
                    .filter(|(kid, _)| is_flowing(kid) && !is_filled(kid))
                    .map(|(_, off)| off)
                    .sum();
                let fills: Vec<usize> = (0..own.kids.len())
                    .filter(|at| is_flowing(&own.kids[*at]) && is_filled(&own.kids[*at]))
                    .collect();
                #[expect(clippy::cast_precision_loss, reason = "a number of layers")]
                let share = (own_off - others) / fills.len().max(1) as f64;
                if fills.iter().any(|at| (offs[*at] - share).abs() > NEAR) {
                    // One can go on taking what the others leave.
                    let size = |at: &&usize| axis.size(&own.kids[**at].rect);
                    let widest = fills.iter().max_by(|a, b| size(a).total_cmp(&size(b)));
                    let stays = widest
                        .copied()
                        .filter(|_| fills.len() > 1 && !self.is_strict);
                    for at in fills {
                        if Some(at) != stays {
                            axis.give(&mut own.kids[at], Size::Is);
                        }
                    }
                    self.faults += 1;
                }
            }
            // A row of a grid can be off by the texts in it.
            let (least, most) = own
                .kids
                .iter()
                .zip(&node.children)
                .filter(|(kid, _)| is_flowing(kid))
                .map(|(kid, node)| drift(kid, node, axis))
                .fold((0.0_f64, 0.0_f64), |all, own| {
                    (all.0.min(own.0), all.1.max(own.1))
                });
            for (kid, off) in own.kids.iter_mut().zip(offs) {
                if is_along && !kid.is_free {
                    continue;
                }
                let is_stretched = !kid.is_free
                    && plan.align == Align::Stretch
                    && axis.given(kid) == Size::Hug
                    && (plan.line().is_some() || axis == Axis::Down);
                if !is_filled(kid) && !is_stretched {
                    continue;
                }
                let is_grid = plan.line().is_none() || plan.wraps;
                let is_in_row = is_grid && axis == Axis::Down && is_flowing(kid);
                let is_near = off.abs() <= NEAR
                    || (off - own_off).abs() <= NEAR
                    || (is_in_row && off >= least - NEAR && off <= most + NEAR);
                if !is_near {
                    axis.give(kid, Size::Is);
                    self.faults += 1;
                }
            }
        }
    }

    /// Gives a frame another layout when its own puts things elsewhere: first
    /// one that only goes by places, and then none. Says whether what is in it
    /// has changed.
    fn other_plan(&self, own: &mut Layer, node: &Node, is_given: (bool, bool)) -> bool {
        let plan = own.plan.as_ref();
        let is_loose = plan.is_some_and(|own| own.wraps || own.line().is_none());
        if is_loose && !own.is_again && !self.is_strict {
            arrange::again(own);
            let given = |axis: Axis| match axis.given(own) {
                Size::Is => true,
                Size::Fill => axis.of(is_given),
                Size::Hug => false,
            };
            let is_given = (given(Axis::Across), given(Axis::Down));
            size::inside(own, is_given);
            return true;
        }
        let was_stretched = plan.is_some_and(|own| own.align == Align::Stretch);
        for axis in AXES {
            if axis.given(own) == Size::Hug {
                axis.give(own, Size::Is);
            }
            for (kid, node) in own.kids.iter_mut().zip(&node.children) {
                let is_right = off(kid, node, axis).abs() <= NEAR;
                let is_text = kid.words.is_some();
                let is_line = kid.words.as_ref().is_some_and(|own| own.breaks.is_empty());
                match axis.given(kid) {
                    Size::Fill if is_line && kid.words.as_ref().is_some_and(Words::is_plain) => {
                        axis.give(kid, Size::Hug);
                    }
                    Size::Fill => axis.give(kid, Size::Is),
                    Size::Hug if was_stretched && !is_right && !is_text => {
                        axis.give(kid, Size::Is);
                    }
                    _ => {}
                }
            }
        }
        own.plan = Some(Plan::default());
        false
    }
}

impl Words {
    /// Whether they start where their box does, so that nobody sees how wide
    /// that is.
    const fn is_plain(&self) -> bool {
        matches!(self.align, Align::Start)
    }
}

#[cfg(test)]
#[path = "settle_tests.rs"]
mod tests;
