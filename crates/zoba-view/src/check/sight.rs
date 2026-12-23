//
//  Zoba
//  sight.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Goes through a screen the way it is drawn, and keeps track of what can
//! still be seen of its words.
//!
//! What is drawn later covers what came before. So for every line of text the
//! walk knows where it is on the page, what cuts it off, what is drawn over
//! it, and how solid it is.

use zoba_doc::{Fill, FillKind, Fx, Node, Rect, Shape, Sides, Words};
use zoba_draw::{Artist, Setting};
use zoba_file::{Blend, Color, Combine};

use super::{Edge, Finding, contrast::faded, fit};
use crate::{
    Affine, Laid,
    laid::{Placed, children},
};

/// Less than this can't be seen.
const FAINT: f32 = 0.05;

/// How tall capitals are, for a letter size of one.
const CAPITALS: f64 = 0.72;

/// How far something may go past an edge before anybody sees it.
const SLACK: f64 = 1.0;

/// Some words in one line that share a style, and what can be seen of them.
#[derive(Clone, Debug)]
pub(super) struct Sight<'a> {
    pub node: &'a Node,
    /// What to name when something is wrong with it. That is the script when
    /// one drew it, because its layers can't be changed by themselves.
    pub owner: &'a Node,
    pub words: &'a Words,
    /// Which of the words' runs they are from.
    pub run: usize,
    /// The way from the layer's own space to the page's.
    pub way: Affine,
    /// Where the letters are in the layer's own space, without the space that
    /// lines leave above and below them.
    pub letters: Rect,
    /// What is left of where the letters are on the page, once everything is
    /// drawn.
    pub seen: Rect,
    /// What is drawn over parts of them, and whether it hides them.
    pub over: Vec<(Rect, bool)>,
    /// How solid the layers they are in are.
    pub opacity: f32,
    /// Whether something changes their colour: a see-through layer over them,
    /// a blur or a blend mode.
    pub is_changed: bool,
    /// The layer they are directly in.
    parent: Option<&'a Node>,
    /// What covers the last of them.
    pub covered_by: Option<Covering<'a>>,
    /// Where they go past the edge of a frame.
    pub out: Option<Out<'a>>,
    /// The frame they run out of, when there is one.
    room: Option<Rect>,
}

impl Sight<'_> {
    /// What can be seen of them where they are meant to be. Words that run out
    /// of a card are wrong for that, and not for their colour.
    pub fn in_place(&self) -> Rect {
        let room = self.room.as_ref();
        room.map_or(self.seen, |room| shared(&self.seen, room))
    }
}

/// A layer that covers words.
#[derive(Clone, Copy, Debug)]
pub(super) struct Covering<'a> {
    pub node: &'a Node,
    /// Whether there is nothing in it.
    pub is_plain: bool,
    /// Whether it is directly beside the words.
    pub is_beside: bool,
}

/// Words that go past the edge of a frame.
#[derive(Clone, Copy, Debug)]
pub(super) struct Out<'a> {
    pub of: &'a Node,
    pub edge: Edge,
    pub by: f64,
    pub is_cut: bool,
}

/// A text layer and how its words are set.
#[derive(Debug)]
pub(super) struct Text<'a> {
    pub node: &'a Node,
    pub owner: &'a Node,
    pub words: &'a Words,
    pub setting: Setting,
}

/// What a walk through a screen saw.
#[derive(Debug, Default)]
pub(super) struct Walk<'a> {
    pub sights: Vec<Sight<'a>>,
    pub texts: Vec<Text<'a>>,
    /// The frames around the layer it is at, the outermost first.
    fences: Vec<Fence<'a>>,
}

/// A frame around the layer the walk is at.
#[derive(Clone, Copy, Debug)]
struct Fence<'a> {
    of: &'a Node,
    area: Rect,
    kind: FenceKind,
    /// Its colour, when that is all there is to it.
    color: Option<Color>,
}

/// What the edge of a frame means for what goes past it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FenceKind {
    /// It is cut off.
    Cuts,
    /// It is outside the screen, though it can be seen.
    Ends,
    /// It sticks out, and everybody can see that it does.
    Shows,
}

/// What the layers around a layer mean for it.
#[derive(Clone, Copy, Debug)]
struct Around<'a> {
    opacity: f32,
    is_changed: bool,
    /// The script it was drawn by.
    script: Option<&'a Node>,
    /// Whether a layer it is in is too full, across and down. What sticks out
    /// then has been said already.
    is_full: [bool; 2],
    /// The frame that is too full, when what sticks out of it can be seen.
    room: Option<Rect>,
    /// Whether a layer it is in has no size.
    is_lost: bool,
}

/// What a layer does to what is behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Cover {
    Nothing,
    /// It shows through, but not as it was.
    Changes,
    Hides,
}

impl<'a> Walk<'a> {
    pub fn through(laid: &'a Laid, artist: &mut Artist, found: &mut Vec<Finding>) -> Self {
        let mut walk = Self::default();
        let around = Around {
            opacity: 1.0,
            is_changed: false,
            script: None,
            is_full: [false; 2],
            room: None,
            is_lost: false,
        };
        walk.enter(laid.placed(), around, artist, found);
        walk
    }

    fn enter(
        &mut self,
        placed: Placed<'a>,
        around: Around<'a>,
        artist: &mut Artist,
        found: &mut Vec<Finding>,
    ) {
        let node = placed.node;
        let mut around = Around {
            opacity: around.opacity * node.opacity,
            is_changed: around.is_changed
                || node.blend != Blend::Normal
                || node
                    .effects
                    .iter()
                    .any(|fx| matches!(fx, Fx::Blur(_) | Fx::Shader { .. })),
            ..around
        };
        if around.opacity < FAINT {
            return;
        }
        let owner = around.script.unwrap_or(node);
        let area = placed.bounds();
        if !around.is_lost
            && let Some(problem) = fit::no_size(placed)
        {
            found.push(Finding::new(owner, problem));
            around.is_lost = true;
        }
        self.cover(placed, &area, &around);
        if let Shape::Text(words) = &node.shape {
            self.text(placed, words, &around, artist);
            return;
        }
        if matches!(node.shape, Shape::Script { .. }) {
            around.script = around.script.or(Some(node));
        }
        // Shapes joined into one aren't there by themselves.
        if matches!(node.shape, Shape::Group { combine: Some(how) } if how != Combine::Union) {
            return;
        }
        let known = self.fences.len();
        self.fences.extend(self.fence(placed, area));
        for full in fit::too_full(node) {
            around.is_full[usize::from(!full.side.is_across())] = true;
            let all = placed.way.around(&full.all);
            let is_cut = self.is_cut(&all, full.side);
            if !is_cut {
                around.room = Some(around.room.map_or(area, |room| shared(&room, &area)));
            }
            if around.script.is_none() && !around.is_lost {
                found.push(Finding::new(node, full.problem(is_cut)));
            }
        }
        for child in children(placed) {
            if node.clip
                && around.script.is_none()
                && let Some(problem) = fit::out_of_sight(node, child.node)
            {
                found.push(Finding::new(child.node, problem));
                continue;
            }
            self.enter(child, around, artist, found);
            if child.node.mask {
                self.fences.push(Fence {
                    of: child.node,
                    area: child.bounds(),
                    kind: FenceKind::Cuts,
                    color: None,
                });
            }
        }
        self.fences.truncate(known);
    }

    /// What the edge of a layer means for what is in it, if anything.
    fn fence(&self, placed: Placed<'a>, area: Rect) -> Option<Fence<'a>> {
        let node = placed.node;
        let color = plain(node);
        // A section in the colour of the screen has no edge to be seen.
        let around = self.fences.iter().rev().find(|fence| is_painted(fence.of));
        let is_same = color.is_some() && color == around.and_then(|around| around.color);
        let kind = if node.clip {
            FenceKind::Cuts
        } else if placed.parent.is_none() && matches!(node.shape, Shape::Frame) {
            // It doesn't have to cut anything off to be a screen.
            FenceKind::Ends
        } else if is_painted(node) && !is_same {
            FenceKind::Shows
        } else {
            return None;
        };
        Some(Fence {
            of: node,
            area,
            kind,
            color,
        })
    }

    /// The frames that nothing gets out of.
    fn cuts(&self) -> impl Iterator<Item = &Rect> {
        let cuts = self.fences.iter().filter(|f| f.kind == FenceKind::Cuts);
        cuts.map(|fence| &fence.area)
    }

    /// Notes what a layer does to the words drawn before it.
    fn cover(&mut self, placed: Placed<'a>, area: &Rect, around: &Around<'_>) {
        let node = placed.node;
        let mut cover = cover(node);
        if cover == Cover::Nothing {
            return;
        }
        if around.opacity < 0.999 || around.is_changed {
            cover = Cover::Changes;
        }
        let area = self.cuts().fold(*area, |area, cut| shared(&area, cut));
        let is_same = |a: Option<&Node>, b: Option<&Node>| match (a, b) {
            (Some(a), Some(b)) => std::ptr::eq(a, b),
            _ => false,
        };
        for sight in &mut self.sights {
            if !sight.seen.overlaps(&area) {
                continue;
            }
            sight.over.push((area, cover == Cover::Hides));
            if cover == Cover::Hides {
                sight.seen = without(&sight.seen, &area);
                if is_gone(&sight.seen) {
                    sight.covered_by = Some(Covering {
                        node,
                        is_plain: node.children.is_empty(),
                        is_beside: is_same(sight.parent, placed.parent),
                    });
                }
            } else if shared(&sight.seen, &area).w > sight.seen.w * 0.3 {
                sight.is_changed = true;
            }
        }
    }

    fn text(
        &mut self,
        placed: Placed<'a>,
        words: &'a Words,
        around: &Around<'a>,
        artist: &mut Artist,
    ) {
        let node = placed.node;
        let owner = around.script.unwrap_or(node);
        let setting = artist.setting(node);
        for stretch in &setting.stretches {
            let size = words
                .runs
                .get(stretch.run)
                .map_or(0.0, |run| f64::from(run.style.size));
            let (top, height) = (stretch.baseline - size * CAPITALS, size * CAPITALS);
            let letters = Rect::new(stretch.place.x, top, stretch.place.w, height);
            let area = placed.way.around(&letters);
            let out = self.out(&area, around.is_full);
            let seen = self.cuts().fold(area, |seen, cut| shared(&seen, cut));
            self.sights.push(Sight {
                node,
                owner,
                words,
                run: stretch.run,
                way: placed.way,
                letters,
                over: Vec::new(),
                seen,
                opacity: around.opacity,
                is_changed: around.is_changed,
                parent: placed.parent,
                covered_by: None,
                out,
                room: around.room,
            });
        }
        self.texts.push(Text {
            node,
            owner,
            words,
            setting,
        });
    }

    /// Whether what goes past one side of a frame is cut off before anybody
    /// sees that it doesn't fit. A row that is wider than the screen may well
    /// scroll, but when it sticks out of a card first, that looks wrong.
    fn is_cut(&self, all: &Rect, side: Edge) -> bool {
        // How far in the innermost edge is that it is seen to go past.
        let mut most: Option<f64> = None;
        for fence in self.fences.iter().rev() {
            let past = past(all, &fence.area, side);
            if past <= SLACK {
                continue;
            }
            match fence.kind {
                FenceKind::Cuts => return most.is_none_or(|most| most <= past + SLACK),
                FenceKind::Shows if has_edge(fence.of, side) => {
                    most = Some(most.map_or(past, |most| most.max(past)));
                }
                FenceKind::Shows | FenceKind::Ends => {}
            }
        }
        false
    }

    /// The edge these words go furthest past, unless it has been said already
    /// that what they are in is too full.
    fn out(&self, area: &Rect, is_full: [bool; 2]) -> Option<Out<'a>> {
        let mut out: Option<Out<'a>> = None;
        let fences = self.fences.iter();
        for fence in fences.filter(|fence| fence.kind != FenceKind::Shows) {
            for edge in [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom] {
                let by = past(area, &fence.area, edge);
                let is_said = is_full[usize::from(!edge.is_across())];
                if by > SLACK && !is_said && out.is_none_or(|out| by > out.by) {
                    out = Some(Out {
                        of: fence.of,
                        edge,
                        by,
                        is_cut: fence.kind == FenceKind::Cuts,
                    });
                }
            }
        }
        out
    }
}

/// How far a box goes past one side of another.
fn past(inner: &Rect, outer: &Rect, side: Edge) -> f64 {
    match side {
        Edge::Left => outer.x - inner.x,
        Edge::Right => inner.right() - outer.right(),
        Edge::Top => outer.y - inner.y,
        Edge::Bottom => inner.bottom() - outer.bottom(),
    }
}

/// Whether a layer has paint of its own, which shows where its edges are.
fn is_painted(node: &Node) -> bool {
    has_paint(&node.fills) || has_line(node, |width| width.most() > 0.0)
}

/// Whether one edge of a painted layer can be seen.
fn has_edge(node: &Node, side: Edge) -> bool {
    has_paint(&node.fills)
        || has_line(node, |width| {
            let width = match side {
                Edge::Left => width.left,
                Edge::Right => width.right,
                Edge::Top => width.top,
                Edge::Bottom => width.bottom,
            };
            width > 0.0
        })
}

fn has_paint(fills: &[Fill]) -> bool {
    fills.iter().any(|fill| paint(fill) != Cover::Nothing)
}

fn has_line(node: &Node, is_there: impl Fn(&Sides) -> bool) -> bool {
    let mut borders = node.borders.iter();
    borders.any(|border| is_there(&border.width) && has_paint(&border.fills))
}

/// The colour of a layer that is nothing but one colour.
fn plain(node: &Node) -> Option<Color> {
    match &node.fills[..] {
        [fill] if node.borders.is_empty() && node.effects.is_empty() => match fill.kind {
            FillKind::Solid(color) => Some(faded(color, fill.opacity)),
            _ => None,
        },
        _ => None,
    }
}

fn is_gone(rect: &Rect) -> bool {
    rect.w <= 0.5 || rect.h <= 0.5
}

/// The part that two boxes share. It has no size when there is none.
pub(super) fn shared(a: &Rect, b: &Rect) -> Rect {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    let (right, bottom) = (a.right().min(b.right()), a.bottom().min(b.bottom()));
    Rect::new(x, y, (right - x).max(0.0), (bottom - y).max(0.0))
}

/// What is left of a box once another is laid over it. Only whole sides are
/// taken off, so a hole in the middle leaves it as it was.
fn without(rect: &Rect, over: &Rect) -> Rect {
    if !rect.overlaps(over) {
        return *rect;
    }
    let is_as_tall = over.y <= rect.y + 0.5 && over.bottom() >= rect.bottom() - 0.5;
    let is_as_wide = over.x <= rect.x + 0.5 && over.right() >= rect.right() - 0.5;
    let (mut x, mut y, mut right, mut bottom) = (rect.x, rect.y, rect.right(), rect.bottom());
    if is_as_tall && is_as_wide {
        return Rect::new(rect.x, rect.y, 0.0, 0.0);
    }
    if is_as_tall {
        if over.x <= rect.x + 0.5 {
            x = over.right();
        } else if over.right() >= rect.right() - 0.5 {
            right = over.x;
        }
    }
    if is_as_wide {
        if over.y <= rect.y + 0.5 {
            y = over.bottom();
        } else if over.bottom() >= rect.bottom() - 0.5 {
            bottom = over.y;
        }
    }
    Rect::new(x, y, right - x, bottom - y)
}

/// What a layer by itself does to what is behind it.
fn cover(node: &Node) -> Cover {
    let glass = |fx: &Fx| matches!(fx, Fx::BackdropBlur(_) | Fx::Glass { .. });
    let least = if node.effects.iter().any(glass) {
        Cover::Changes
    } else {
        Cover::Nothing
    };
    let fills = node.fills.iter().map(paint).max();
    let fills = fills.unwrap_or(Cover::Nothing).max(least);
    match &node.shape {
        Shape::Frame | Shape::Rect => fills,
        Shape::Web { .. } | Shape::Note { .. } => Cover::Hides,
        // Their boxes say less about where they are.
        Shape::Ellipse { .. }
        | Shape::Polygon { .. }
        | Shape::Path { .. }
        | Shape::Group { combine: Some(_) } => fills.min(Cover::Changes),
        Shape::Group { combine: None }
        | Shape::Text(_)
        | Shape::Icon(_)
        | Shape::Script { .. }
        | Shape::Missing(_) => least,
    }
}

fn paint(fill: &Fill) -> Cover {
    let all = |mut colors: Box<dyn Iterator<Item = Color> + '_>| {
        let (least, most) = colors.try_fold((1.0_f32, 0.0_f32), |(least, most), color| {
            Some((least.min(color.alpha()), most.max(color.alpha())))
        })?;
        Some((least, most))
    };
    let solid = match &fill.kind {
        FillKind::Solid(color) => Some((color.alpha(), color.alpha())),
        FillKind::Linear { stops, .. }
        | FillKind::Radial { stops, .. }
        | FillKind::Angular { stops, .. } => all(Box::new(stops.iter().map(|stop| stop.color))),
        FillKind::Mesh { colors, .. } => all(Box::new(colors.iter().copied())),
        // Only a photo is sure to have no holes.
        FillKind::Image { asset, .. } if &*asset.mime == "image/jpeg" => Some((1.0, 1.0)),
        FillKind::Image { .. } | FillKind::Shader { .. } => Some((0.0, 1.0)),
        FillKind::Missing(_) => None,
    };
    let Some((least, most)) = solid else {
        return Cover::Nothing;
    };
    if least * fill.opacity >= 0.999 && fill.blend == Blend::Normal {
        Cover::Hides
    } else if most * fill.opacity > FAINT {
        Cover::Changes
    } else {
        Cover::Nothing
    }
}

#[cfg(test)]
#[path = "sight_tests.rs"]
mod tests;
