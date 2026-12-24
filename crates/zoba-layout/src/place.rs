//
//  Zoba
//  place.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Settles sizes and places, in four passes over the tree.
//!
//! 1. From the inside out, how wide each layer would like to be.
//! 2. From the outside in, how wide it is.
//! 3. From the inside out, how tall it would like to be at that width.
//! 4. From the outside in, how tall it is, and where everything goes.
//!
//! Until the last pass gives a layer its place, `rect.x` and `rect.y` hold
//! the space it takes in a line: its size, or that of its turned box.

use std::{ops::Range, sync::Arc};

use zoba_doc::{FillKind, Node, Rect, Shape, Sizing, TextStyle, Words};
use zoba_file::{Align, Device, Justify, LayoutMode, PinX, PinY, VAlign};

use crate::{
    Measure, TextSize,
    flow::lines,
    grid::{self, Cell},
    share::{share, spread, within},
};

/// The size of an icon that doesn't give one.
const ICON: f64 = 24.0;
/// The width of a sticky note that doesn't give one.
const NOTE: f64 = 240.0;
/// The space around the words of a sticky note.
pub const NOTE_PADDING: f64 = 16.0;
/// The size of the box that stands for something that can't be shown.
const MISSING: (f64, f64) = (160.0, 48.0);

/// Fills in where a layer and everything in it goes, and how big it all is.
pub fn place(top: &mut Node, measure: &mut dyn Measure) {
    Placer { measure }.settle(top);
    top.rect.x = top.x - top.origin.0;
    top.rect.y = top.y - top.origin.1;
}

/// The words of a sticky note, as text.
#[must_use]
pub fn note_words(text: &Arc<str>) -> Words {
    let style = TextStyle {
        size: 14.0,
        line_height: Some(1.45),
        ..TextStyle::default()
    };
    Words::plain(Arc::clone(text), style)
}

/// The size of the screen a web page is shown on.
#[must_use]
pub const fn screen(device: Device) -> (f64, f64) {
    match device {
        Device::Desktop => (1440.0, 900.0),
        Device::Tablet => (834.0, 1194.0),
        Device::TabletLandscape => (1194.0, 834.0),
        Device::Phone => (402.0, 874.0),
        Device::PhoneLandscape => (874.0, 402.0),
    }
}

struct Placer<'m> {
    measure: &'m mut dyn Measure,
}

const fn is_group(node: &Node) -> bool {
    matches!(node.shape, Shape::Group { .. })
}

fn is_turned(node: &Node) -> bool {
    node.rotate % 180.0 != 0.0
}

/// Whether a frame places this child, rather than the child itself.
#[must_use]
pub const fn flows(parent: &Node, child: &Node) -> bool {
    !child.free && !matches!(parent.layout.mode, LayoutMode::Free)
}

/// The size of the first picture that fills a shape, which one that hugs
/// takes over.
fn picture(node: &Node) -> Option<(f64, f64)> {
    node.fills.iter().find_map(|fill| match &fill.kind {
        FillKind::Image { asset, crop, .. } => {
            let (w, h) = asset.size?;
            let [left, top, right, bottom] = crop.map(f64::from);
            let size = (f64::from(w) * (right - left), f64::from(h) * (bottom - top));
            (size.0 > 0.0 && size.1 > 0.0).then_some(size)
        }
        _ => None,
    })
}

/// How much of a line a child takes, or `None` when it isn't in one. One that
/// fills only counts for the least it can be.
fn advance(parent: &Node, child: &Node, wide: bool) -> Option<f64> {
    flows(parent, child).then_some(match (wide, child.w, child.h) {
        (true, Sizing::Fill, _) => child.w_limits.0,
        (false, _, Sizing::Fill) => child.h_limits.0,
        (true, ..) => child.rect.x,
        (false, ..) => child.rect.y,
    })
}

/// The least space around everything in a row or column.
pub(crate) fn total(sizes: impl Iterator<Item = f64>, gap: f64) -> f64 {
    let (mut sum, mut count) = (0.0, 0_u32);
    for size in sizes {
        sum += size;
        count += 1;
    }
    sum + gap * f64::from(count.saturating_sub(1))
}

/// Gives a layer its place from the edges it is measured from.
fn place_freely(child: &mut Node, (w, h): (f64, f64)) {
    child.rect.x = match child.pin.x {
        PinX::Left => child.x - child.origin.0,
        PinX::Right => w - child.x - child.rect.w,
        PinX::Center => (w - child.rect.w) / 2.0 + child.x,
    };
    child.rect.y = match child.pin.y {
        PinY::Top => child.y - child.origin.1,
        PinY::Bottom => h - child.y - child.rect.h,
        PinY::Middle => (h - child.rect.h) / 2.0 + child.y,
    };
}

/// The room there is for a child that fills a frame it is freely placed in,
/// which leaves the same margin on both sides.
fn between_margins(room: f64, margin: f64) -> f64 {
    margin.mul_add(-2.0, room).max(0.0)
}

impl Placer<'_> {
    /// Sizes a layer as if nothing was around it, and places what is in it.
    fn settle(&mut self, node: &mut Node) {
        self.wish_width(node);
        give_width(node, node.rect.w);
        self.wish_height(node);
        self.give_height(node, node.rect.h);
    }

    /// A group is as big as what is in it, so it is settled at once.
    fn settle_group(&mut self, group: &mut Node) {
        let mut around: Option<Rect> = None;
        for child in &mut group.children {
            self.settle(child);
            child.rect.x = child.x - child.origin.0;
            child.rect.y = child.y - child.origin.1;
            let bounds = child.bounds();
            around = Some(around.map_or(bounds, |around| around.union(&bounds)));
        }
        let around = around.unwrap_or_default();
        group.rect = Rect::new(0.0, 0.0, around.w, around.h);
        group.origin = (-around.x, -around.y);
    }

    fn text(&mut self, words: &Words, width: f64) -> TextSize {
        let whole = self.measure.text(words, None);
        // Only wrap when it has to, so rounding never adds a line.
        if whole.w <= width + 0.01 {
            whole
        } else {
            self.measure.text(words, Some(width))
        }
    }

    // Pass 1

    fn wish_width(&mut self, node: &mut Node) {
        if is_group(node) {
            self.settle_group(node);
        } else {
            for child in &mut node.children {
                self.wish_width(child);
            }
            let w = if let Sizing::Is(w) = node.w {
                w
            } else {
                self.hug_width(node)
            };
            node.rect.w = within(w, node.w_limits);
        }
        node.rect.x = if is_turned(node) {
            self.turned_width(node)
        } else {
            node.rect.w
        };
    }

    /// The width of a turned layer's box, which depends on its height too.
    fn turned_width(&mut self, node: &Node) -> f64 {
        let h = match node.h {
            _ if is_group(node) => node.rect.h,
            Sizing::Is(h) => within(h, node.h_limits),
            _ => {
                let mut alone = node.clone();
                alone.rotate = 0.0;
                self.settle(&mut alone);
                alone.rect.h
            }
        };
        Rect::new(0.0, 0.0, node.rect.w, h).turned(node.rotate).w
    }

    fn hug_width(&mut self, node: &Node) -> f64 {
        match &node.shape {
            Shape::Frame => hug_width_of_frame(node),
            Shape::Text(words) => self.measure.text(words, None).w,
            Shape::Icon(_) => ICON,
            Shape::Path { data, view, .. } => match view {
                Some(view) => f64::from(view[2]),
                None => self.measure.outline(data).map_or(0.0, |outline| outline.w),
            },
            Shape::Rect | Shape::Ellipse { .. } | Shape::Polygon { .. } => {
                match (picture(node), node.h) {
                    (Some((w, h)), Sizing::Is(tall)) => within(tall, node.h_limits) * w / h,
                    (Some((w, _)), _) => w,
                    (None, _) => 0.0,
                }
            }
            Shape::Web { device, .. } => screen(*device).0,
            Shape::Note { .. } => NOTE,
            Shape::Missing(_) => MISSING.0,
            Shape::Script { .. } | Shape::Group { .. } => 0.0,
        }
    }

    // Pass 2 is `give_width`, which needs to ask nobody anything.

    // Pass 3

    fn wish_height(&mut self, node: &mut Node) {
        if is_group(node) {
            node.rect.y = if is_turned(node) {
                Rect::new(0.0, 0.0, node.rect.w, node.rect.h)
                    .turned(node.rotate)
                    .h
            } else {
                node.rect.h
            };
            return;
        }
        for child in &mut node.children {
            self.wish_height(child);
        }
        let h = if let Sizing::Is(h) = node.h {
            h
        } else {
            self.hug_height(node)
        };
        node.rect.h = within(h, node.h_limits);
        take_space(node);
    }

    fn hug_height(&mut self, node: &mut Node) -> f64 {
        match &node.shape {
            Shape::Frame => self.hug_height_of_frame(node),
            Shape::Text(words) => self.text(words, node.rect.w).h,
            Shape::Icon(_) => node.rect.w,
            Shape::Path { data, view, .. } => {
                let (w, h) = match view {
                    Some(view) => (f64::from(view[2]), f64::from(view[3])),
                    None => self
                        .measure
                        .outline(data)
                        .map_or((0.0, 0.0), |outline| (outline.w, outline.h)),
                };
                // An outline keeps its shape when only one side is given.
                if node.w == Sizing::Hug || w <= 0.0 {
                    h
                } else {
                    h * node.rect.w / w
                }
            }
            Shape::Rect | Shape::Ellipse { .. } | Shape::Polygon { .. } => {
                picture(node).map_or(0.0, |(w, h)| node.rect.w * h / w)
            }
            Shape::Web { device, .. } => screen(*device).1,
            Shape::Note { text } => {
                let words = note_words(text);
                self.text(&words, NOTE_PADDING.mul_add(-2.0, node.rect.w).max(0.0))
                    .h
                    + NOTE_PADDING * 2.0
            }
            Shape::Missing(_) => MISSING.1,
            Shape::Script { .. } | Shape::Group { .. } => 0.0,
        }
    }

    fn hug_height_of_frame(&mut self, node: &mut Node) -> f64 {
        let down = node.layout.padding.top + node.layout.padding.bottom;
        let gap = node.layout.row_gap;
        match node.layout.mode {
            LayoutMode::Free => node
                .children
                .iter()
                .filter(|child| child.h != Sizing::Fill)
                .map(|child| {
                    let sticks_out = f64::midpoint(child.rect.h, child.rect.y);
                    match child.pin.y {
                        PinY::Top => child.y - child.origin.1 + sticks_out,
                        PinY::Bottom => child.y + sticks_out,
                        PinY::Middle => child.y.abs().mul_add(2.0, child.rect.y),
                    }
                })
                .fold(0.0, f64::max),
            LayoutMode::Row => {
                let lines = lines_of(node);
                let heights: Vec<f64> = lines
                    .into_iter()
                    .map(|line| self.line_height(node, line))
                    .collect();
                down + total(heights.into_iter(), gap)
            }
            LayoutMode::Column => {
                down + total(
                    node.children
                        .iter()
                        .filter_map(|child| advance(node, child, false)),
                    gap,
                )
            }
            LayoutMode::Grid => {
                let (cells, rows) = cells_of(node);
                let heights = grid::row_heights(rows, &cells, &wished_heights(node), gap, None);
                down + total(heights.into_iter(), gap)
            }
        }
    }

    /// How tall one line of a row is.
    fn line_height(&mut self, node: &Node, line: Range<usize>) -> f64 {
        let tallest = line
            .clone()
            .filter_map(|at| advance(node, &node.children[at], false))
            .fold(0.0, f64::max);
        if node.layout.align != Align::Baseline {
            return tallest;
        }
        let (mut above, mut below) = (0.0_f64, 0.0_f64);
        for at in line {
            if !flows(node, &node.children[at]) || node.children[at].h == Sizing::Fill {
                continue;
            }
            // Where its first line is depends on where things are in it. They
            // only get their places in the end, so this is tried on a copy.
            let mut child = node.children[at].clone();
            let h = child.rect.h;
            self.give_height(&mut child, h);
            let baseline = self.baseline(&child);
            above = above.max(baseline);
            below = below.max(child.rect.h - baseline);
        }
        tallest.max(above + below)
    }

    /// How far down a layer its first line of text sits, or its bottom when
    /// it has none.
    fn baseline(&mut self, node: &Node) -> f64 {
        self.first_line(node).unwrap_or(node.rect.h)
    }

    fn first_line(&mut self, node: &Node) -> Option<f64> {
        if let Shape::Text(words) = &node.shape {
            let size = self.text(words, node.rect.w);
            let slack = node.rect.h - size.h;
            let above = match words.v_align {
                VAlign::Top => 0.0,
                VAlign::Middle => slack / 2.0,
                VAlign::Bottom => slack,
            };
            return Some(above + size.baseline);
        }
        let down = node.origin.1;
        node.children
            .iter()
            .find_map(|child| Some(down + child.rect.y + self.first_line(child)?))
    }

    // Pass 4

    fn give_height(&mut self, node: &mut Node, h: f64) {
        if is_group(node) {
            return;
        }
        node.rect.h = h;
        match &node.shape {
            Shape::Frame => {}
            Shape::Script { .. } => {
                node.children = self.measure.script(node);
                let size = (node.rect.w, h);
                for child in &mut node.children {
                    self.settle_inside(child, size);
                }
                return;
            }
            _ => return,
        }
        let room = h - node.layout.padding.top - node.layout.padding.bottom;
        match node.layout.mode {
            LayoutMode::Free => {}
            LayoutMode::Row => self.finish_row(node, room),
            LayoutMode::Column => self.finish_column(node, room),
            LayoutMode::Grid => self.finish_grid(node, room),
        }
        let size = (node.rect.w, h);
        for at in 0..node.children.len() {
            if flows(node, &node.children[at]) {
                continue;
            }
            let child = &mut node.children[at];
            let h = if child.h == Sizing::Fill {
                within(between_margins(size.1, child.y), child.h_limits)
            } else {
                child.rect.h
            };
            self.give_height(child, h);
            place_freely(child, size);
        }
    }

    /// Settles and places a layer that a script put in a box of this size.
    fn settle_inside(&mut self, child: &mut Node, (w, h): (f64, f64)) {
        self.wish_width(child);
        let wide = if child.w == Sizing::Fill {
            within(between_margins(w, child.x), child.w_limits)
        } else {
            child.rect.w
        };
        give_width(child, wide);
        self.wish_height(child);
        let tall = if child.h == Sizing::Fill {
            within(between_margins(h, child.y), child.h_limits)
        } else {
            child.rect.h
        };
        self.give_height(child, tall);
        place_freely(child, (w, h));
    }

    fn finish_row(&mut self, node: &mut Node, room: f64) {
        let lines = lines_of(node);
        let only = lines.len() == 1;
        let mut top = node.layout.padding.top;
        let across = node.rect.w - node.layout.padding.left - node.layout.padding.right;
        for line in lines {
            let height = if only {
                room
            } else {
                self.line_height(node, line.clone())
            };
            let mut deepest = 0.0_f64;
            let mut baselines = Vec::new();
            for at in line.clone() {
                if !flows(node, &node.children[at]) {
                    continue;
                }
                let child = &node.children[at];
                let h = if child.h == Sizing::Fill || stretches(node, child, child.h) {
                    within(height, child.h_limits)
                } else {
                    child.rect.h
                };
                let child = &mut node.children[at];
                self.give_height(child, h);
                take_space(child);
                // One that fills the line has no say in where its text sits.
                let lines_up =
                    node.layout.align == Align::Baseline && node.children[at].h != Sizing::Fill;
                let baseline = lines_up.then(|| self.baseline(&node.children[at]));
                deepest = deepest.max(baseline.unwrap_or(0.0));
                baselines.push(baseline);
            }
            let mut baselines = baselines.into_iter();
            let align = node.layout.align;
            let cross = |child: &Node| {
                top + match baselines.next().flatten() {
                    Some(baseline) => deepest - baseline,
                    None => aligned(align, height, child.rect.y),
                }
            };
            place_line(node, line, true, across, cross);
            top += height + node.layout.row_gap;
        }
    }

    fn finish_column(&mut self, node: &mut Node, room: f64) {
        let all = 0..node.children.len();
        let mut heights: Vec<f64> = node.children.iter().map(|child| child.rect.h).collect();
        share_line(node, all.clone(), room, false, &mut heights);
        for (at, height) in heights.into_iter().enumerate() {
            if flows(node, &node.children[at]) {
                self.give_height(&mut node.children[at], height);
                take_space(&mut node.children[at]);
            }
        }
        let (left, align) = (node.layout.padding.left, node.layout.align);
        let across = node.rect.w - left - node.layout.padding.right;
        place_line(node, all, false, room, |child| {
            left + aligned(align, across, child.rect.x)
        });
    }

    fn finish_grid(&mut self, node: &mut Node, room: f64) {
        let layout = node.layout.clone();
        let (cells, rows) = cells_of(node);
        let wishes: Vec<f64> = node
            .children
            .iter()
            .filter_map(|child| advance(node, child, true))
            .collect();
        let across = node.rect.w - layout.padding.left - layout.padding.right;
        let widths = grid::column_widths(
            &layout.columns.0,
            &cells,
            &wishes,
            layout.column_gap,
            Some(across),
        );
        let heights = grid::row_heights(
            rows,
            &cells,
            &wished_heights(node),
            layout.row_gap,
            Some(room),
        );
        let mut cells = cells.iter();
        for at in 0..node.children.len() {
            if !flows(node, &node.children[at]) {
                continue;
            }
            let Some(cell) = cells.next() else {
                break;
            };
            let (left, wide) = grid::reach(&widths, cell.column, cell.columns, layout.column_gap);
            let (top, tall) = grid::reach(&heights, cell.row, cell.rows, layout.row_gap);
            let child = &node.children[at];
            let h = if child.h == Sizing::Fill || stretches(node, child, child.h) {
                within(tall, child.h_limits)
            } else {
                child.rect.h
            };
            let child = &mut node.children[at];
            self.give_height(child, h);
            take_space(child);
            // In a cell there is nothing to spread out, so only the ends and
            // the middle mean something.
            let across = match layout.justify {
                Justify::Center => (wide - child.rect.x) / 2.0,
                Justify::End => wide - child.rect.x,
                _ => 0.0,
            };
            let (x, y) = (
                left + across,
                top + aligned(layout.align, tall, child.rect.y),
            );
            put(child, layout.padding.left + x, layout.padding.top + y);
        }
    }
}

/// Gives a frame its width, and everything in it theirs.
fn give_width(node: &mut Node, w: f64) {
    if is_group(node) {
        return;
    }
    node.rect.w = w;
    if node.shape != Shape::Frame {
        return;
    }
    let layout = &node.layout;
    let room = w - layout.padding.left - layout.padding.right;
    let mut widths: Vec<f64> = node.children.iter().map(|child| child.rect.w).collect();
    match layout.mode {
        LayoutMode::Free => {}
        LayoutMode::Row => {
            for line in lines_of(node) {
                share_line(node, line, room, true, &mut widths);
            }
        }
        LayoutMode::Column => {
            for (child, width) in node.children.iter().zip(&mut widths) {
                if child.w == Sizing::Fill || stretches(node, child, child.w) {
                    *width = within(room, child.w_limits);
                }
            }
        }
        LayoutMode::Grid => {
            let (cells, _) = cells_of(node);
            let wishes: Vec<f64> = node
                .children
                .iter()
                .filter_map(|child| advance(node, child, true))
                .collect();
            let columns = grid::column_widths(
                &layout.columns.0,
                &cells,
                &wishes,
                layout.column_gap,
                Some(room),
            );
            let mut cells = cells.iter();
            for (child, width) in node
                .children
                .iter()
                .zip(&mut widths)
                .filter(|(child, _)| flows(node, child))
            {
                if let Some(cell) = cells.next()
                    && child.w == Sizing::Fill
                {
                    *width = within(
                        grid::reach(&columns, cell.column, cell.columns, layout.column_gap).1,
                        child.w_limits,
                    );
                }
            }
        }
    }
    for (child, width) in node.children.iter().zip(&mut widths) {
        if !flows(node, child) && child.w == Sizing::Fill {
            *width = within(between_margins(w, child.x), child.w_limits);
        }
    }
    for (child, width) in node.children.iter_mut().zip(widths) {
        give_width(child, width);
    }
}

/// How wide a frame has to be for what is in it.
fn hug_width_of_frame(node: &Node) -> f64 {
    let layout = &node.layout;
    let across = layout.padding.left + layout.padding.right;
    let advances = node
        .children
        .iter()
        .filter_map(|child| advance(node, child, true));
    match layout.mode {
        LayoutMode::Free => node
            .children
            .iter()
            .filter(|child| child.w != Sizing::Fill)
            .map(|child| {
                let sticks_out = f64::midpoint(child.rect.w, child.rect.x);
                match child.pin.x {
                    PinX::Left => child.x - child.origin.0 + sticks_out,
                    PinX::Right => child.x + sticks_out,
                    PinX::Center => child.x.abs().mul_add(2.0, child.rect.x),
                }
            })
            .fold(0.0, f64::max),
        LayoutMode::Row => across + total(advances, layout.column_gap),
        LayoutMode::Column => across + advances.fold(0.0, f64::max),
        LayoutMode::Grid => {
            let (cells, _) = cells_of(node);
            let wishes: Vec<f64> = advances.collect();
            let widths =
                grid::column_widths(&layout.columns.0, &cells, &wishes, layout.column_gap, None);
            across + total(widths.into_iter(), layout.column_gap)
        }
    }
}

/// The lines of a row. They come out the same in every pass, because
/// children that fill only count for the least they can be.
fn lines_of(node: &Node) -> Vec<Range<usize>> {
    let layout = &node.layout;
    let advances: Vec<Option<f64>> = node
        .children
        .iter()
        .map(|child| advance(node, child, true))
        .collect();
    // A row that hugs only wraps at the most it can be, and by now it
    // has the width that came to.
    let room = node.rect.w - layout.padding.left - layout.padding.right;
    lines(&advances, layout.column_gap, layout.wrap.then_some(room))
}

/// The cell of each child that is in the grid of a frame, and how many rows
/// there are.
#[must_use]
pub fn cells_of(node: &Node) -> (Vec<Cell>, usize) {
    let spans = node
        .children
        .iter()
        .filter(|child| flows(node, child))
        .map(|child| child.span);
    grid::cells(spans, node.layout.columns.0.len())
}

fn wished_heights(node: &Node) -> Vec<Option<f64>> {
    node.children
        .iter()
        .filter(|child| flows(node, child))
        .map(|child| (child.h != Sizing::Fill).then_some(child.rect.y))
        .collect()
}

/// Whether a child that hugs is made as big as the line it is in. A turned
/// one or a group can't be.
#[must_use]
pub fn stretches(parent: &Node, child: &Node, size: Sizing) -> bool {
    parent.layout.align == Align::Stretch
        && size == Sizing::Hug
        && flows(parent, child)
        && !is_turned(child)
        && !is_group(child)
}

/// Where something goes across a line that is `room` wide.
fn aligned(align: Align, room: f64, size: f64) -> f64 {
    match align {
        Align::Start | Align::Stretch | Align::Baseline => 0.0,
        Align::Center => (room - size) / 2.0,
        Align::End => room - size,
    }
}

/// Notes the space a layer takes, until it gets its place.
fn take_space(node: &mut Node) {
    let space = Rect::new(0.0, 0.0, node.rect.w, node.rect.h).turned(if is_turned(node) {
        node.rotate
    } else {
        0.0
    });
    (node.rect.x, node.rect.y) = (space.w, space.h);
}

/// Puts the space a layer takes at a place. A turned layer goes in the middle
/// of its turned box.
fn put(child: &mut Node, x: f64, y: f64) {
    child.rect.x = x + (child.rect.x - child.rect.w) / 2.0;
    child.rect.y = y + (child.rect.y - child.rect.h) / 2.0;
}

/// Gives the children of one line that fill it what the others leave.
fn share_line(node: &Node, line: Range<usize>, room: f64, wide: bool, sizes: &mut [f64]) {
    let gap = if wide {
        node.layout.column_gap
    } else {
        node.layout.row_gap
    };
    let fills =
        |child: &Node| flows(node, child) && if wide { child.w } else { child.h } == Sizing::Fill;
    let limits: Vec<_> = node.children[line.clone()]
        .iter()
        .filter(|child| fills(child))
        .map(|child| if wide { child.w_limits } else { child.h_limits })
        .collect();
    if limits.is_empty() {
        return;
    }
    let others = node.children[line.clone()]
        .iter()
        .filter(|child| flows(node, child))
        .map(|child| match (fills(child), wide) {
            (true, _) => 0.0,
            (false, true) => child.rect.x,
            (false, false) => child.rect.y,
        });
    let mut shares = share(room - total(others, gap), &limits).into_iter();
    for at in line {
        if fills(&node.children[at])
            && let Some(share) = shares.next()
        {
            sizes[at] = share;
        }
    }
}

/// Puts the children of one line one after another. `cross` says where each
/// goes the other way.
fn place_line(
    node: &mut Node,
    line: Range<usize>,
    wide: bool,
    room: f64,
    mut cross: impl FnMut(&Node) -> f64,
) {
    let layout = &node.layout;
    let (start, gap) = if wide {
        (layout.padding.left, layout.column_gap)
    } else {
        (layout.padding.top, layout.row_gap)
    };
    let (justify, gap) = (layout.justify, layout.has_gap.then_some(gap));
    let free = matches!(layout.mode, LayoutMode::Free);
    let taken: Vec<f64> = node.children[line.clone()]
        .iter()
        .filter(|child| !child.free && !free)
        .map(|child| if wide { child.rect.x } else { child.rect.y })
        .collect();
    let spread = spread(justify, room, taken.iter().sum(), taken.len(), gap);
    let mut at = start + spread.start;
    for (child, taken) in node.children[line]
        .iter_mut()
        .filter(|child| !child.free)
        .zip(taken)
    {
        let across = cross(child);
        if wide {
            put(child, at, across);
        } else {
            put(child, across, at);
        }
        at += taken + spread.between;
    }
}

#[cfg(test)]
#[path = "place_tests.rs"]
pub(crate) mod tests;
