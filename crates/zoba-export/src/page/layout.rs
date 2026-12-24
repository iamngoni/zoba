//
//  Zoba
//  layout.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What a frame says about where things in it go.

use zoba_doc::{Column, Fill, FillKind, Node, Shape, Sizing};
use zoba_file::{
    Align, Bind, Justify, Key, LayoutMode, Real, TextAlign, Track, Tracks, VAlign, Value,
};
use zoba_layout::{cells_of, flows};

use super::{
    Writer,
    size::{Extent, LOOSE, SLACK, Side},
    style::{Style, number, sides},
    vars::Said,
};
use crate::vars::uses::Use;

/// What a frame has decided for everything it places.
#[derive(Clone, Debug, Default)]
pub(crate) struct Room {
    /// Whether the frame is as wide as what is in it.
    pub hugs: bool,
    /// How things are lined up across, unless they are stretched.
    pub align: Option<&'static str>,
    /// How things are lined up in the columns of a grid, unless they are
    /// stretched.
    pub justify: Option<&'static str>,
    /// Whether there is so little room that a browser would make things
    /// smaller.
    pub is_tight: bool,
    /// What those that fill have before the rest is shared out.
    pub basis: f64,
    /// How far the first one is from the start, and each of the others from
    /// the one before it, when they overlap.
    pub overlap: Option<(f64, f64)>,
}

/// What the children that a frame places are.
fn flowing(node: &Node) -> Vec<&Node> {
    let children = node.children.iter();
    children.filter(|child| flows(node, child)).collect()
}

/// Whether it shows when a layer that hugs gets more room than it wants. It
/// doesn't for most text.
pub(crate) fn shows_its_size(node: &Node, side: Side) -> bool {
    let Shape::Text(words) = &node.shape else {
        return true;
    };
    let is_solid = |fills: &[Fill]| {
        let mut fills = fills.iter();
        fills.all(|fill| matches!(fill.kind, FillKind::Solid(_)))
    };
    let stays = side.of(
        matches!(words.align, TextAlign::Left | TextAlign::Justify),
        words.v_align == VAlign::Top,
    );
    !(stays && words.runs.iter().all(|run| is_solid(&run.style.fills)))
}

/// The gap between rows and between columns as they were written.
fn gap_of<'p>(part: Said<'p, '_>, side: Side) -> Option<&'p Bind<Real>> {
    match part?.layer.get(Key::Gap) {
        Some(Value::Gap(gap)) => Some(side.of(&gap.column, &gap.row)),
        _ => None,
    }
}

impl<'a> Writer<'a, '_> {
    /// Says how a frame lays out what is in it. `parent` is what the frame is
    /// in itself.
    pub fn lay_out(
        &mut self,
        style: &mut Style,
        node: &Node,
        part: Said<'_, 'a>,
        parent: Option<&Node>,
    ) -> Room {
        let hugs = self.extent(parent, node, Side::Wide) == Extent::Hugs;
        let room = Room {
            hugs,
            ..Room::default()
        };
        if node.shape != Shape::Frame || node.layout.mode == LayoutMode::Free {
            return room;
        }
        self.pad(style, node, part);
        let children = flowing(node);
        if children.is_empty() {
            return room;
        }
        let is_loose = self.extent(parent, node, Side::Tall) != Extent::Hugs;
        if node.layout.mode == LayoutMode::Grid {
            self.grid(style, node, part, &children, is_loose);
            return Room {
                align: self.lined_up(node, &children, Side::Tall),
                justify: self.lined_up(node, &children, Side::Wide),
                ..room
            }
            .said(style, "align-items", "justify-items");
        }
        let side = if node.layout.mode == LayoutMode::Row {
            Side::Wide
        } else {
            Side::Tall
        };
        style.put("display", "flex");
        if side == Side::Tall {
            style.put("flex-direction", "column");
        }
        let is_loose = side.of(!hugs, is_loose);
        let mut room = Room {
            align: self.lined_up(node, &children, side.other()),
            ..room
        }
        .said(style, "align-items", "justify-items");
        self.line(style, (node, part), &children, side, is_loose, &mut room);
        room
    }

    fn pad(&mut self, style: &mut Style, node: &Node, part: Said<'_, 'a>) {
        let padding = &node.layout.padding;
        if padding.most() <= 0.0 {
            return;
        }
        let edges = match part.and_then(|part| part.layer.get(Key::Padding)) {
            Some(Value::Edges(edges)) => Some(&**edges),
            _ => None,
        };
        let all = [
            (edges.map(|edges| &edges.top), padding.top),
            (edges.map(|edges| &edges.right), padding.right),
            (edges.map(|edges| &edges.bottom), padding.bottom),
            (edges.map(|edges| &edges.left), padding.left),
        ];
        let all = all.map(|(bind, is)| {
            self.vars
                .length(part, Key::Padding, bind, Use::Space, is.max(0.0))
        });
        style.put("padding", sides(all));
    }

    /// Says where things in a row or a column go along it. `is_loose` is
    /// whether the frame has a size of its own that way.
    fn line(
        &mut self,
        style: &mut Style,
        (node, part): (&Node, Said<'_, 'a>),
        children: &[&Node],
        side: Side,
        is_loose: bool,
        room: &mut Room,
    ) {
        let layout = &node.layout;
        let wraps = layout.wrap && side == Side::Wide;
        let (mut wants, mut has, mut fills) = (0.0, 0.0, 0_usize);
        let mut least = Vec::new();
        let mut has_words = false;
        for child in children {
            has += side.in_rect(&child.bounds());
            let extent = self.extent(Some(node), child, side);
            has_words |= extent == Extent::Hugs;
            if extent == Extent::Fills {
                fills += 1;
                least.push(side.padding(child));
                wants += side.limits(child).0;
            } else {
                wants += self.takes(node, child, side);
            }
        }
        let gap = side.gap(node);
        #[expect(clippy::cast_precision_loss, reason = "nobody has that many layers")]
        let count = children.len() as f64;
        let gaps = gap * (count - 1.0);
        let free = side.room(node) - wants - gaps;
        if wraps {
            style.put("flex-wrap", "wrap");
            if free < -SLACK && is_loose && is_tall(node) {
                style.put("align-content", "flex-start");
            }
        }
        room.is_tight =
            !wraps && is_loose && (free < -SLACK || (has_words && free < LOOSE && fills == 0));
        // Room is shared out on top of the padding, so with different
        // paddings those that fill would come out different.
        let most = least.iter().copied().fold(0.0, f64::max);
        if least.iter().any(|own| (own - most).abs() > SLACK) {
            room.basis = most;
        }
        let is_spread = matches!(
            layout.justify,
            Justify::Between | Justify::Around | Justify::Evenly
        );
        if !wraps && gap < 0.0 {
            room.overlap = Some((0.0, gap));
        } else if !wraps && !layout.has_gap && is_spread && free < -SLACK && fills == 0 {
            room.overlap = Some(match layout.justify {
                Justify::Between => (0.0, free / (count - 1.0).max(1.0)),
                Justify::Around => (free / count / 2.0, free / count),
                _ => (free / (count + 1.0), free / (count + 1.0)),
            });
            return;
        }
        // Somebody who only wants its styles may have more to put in it.
        if (children.len() > 1 || self.asked.has(node)) && gap >= 0.0 {
            self.space(style, node, part, side, wraps);
        }
        let is_full = (side.room(node) - has - gaps).abs() < SLACK;
        if (is_full && (fills > 0 || !is_loose))
            || (count < 2.0 && layout.justify == Justify::Between)
        {
            return;
        }
        let justify = match layout.justify {
            Justify::Start => return,
            Justify::Center => "center",
            Justify::End => "flex-end",
            Justify::Between => "space-between",
            Justify::Around => "space-around",
            Justify::Evenly => "space-evenly",
        };
        style.put("justify-content", justify);
    }

    /// Says how far apart things are.
    fn space(
        &mut self,
        style: &mut Style,
        node: &Node,
        part: Said<'_, 'a>,
        side: Side,
        has_both: bool,
    ) {
        let mut gap = |side: Side| {
            let is = side.gap(node).max(0.0);
            self.vars
                .length(part, Key::Gap, gap_of(part, side), Use::Space, is)
        };
        let own = if has_both {
            let (rows, columns) = (gap(Side::Tall), gap(Side::Wide));
            if rows == columns {
                rows
            } else {
                format!("{rows} {columns}")
            }
        } else {
            gap(side)
        };
        if own != "0" && own != "0 0" {
            style.put("gap", own);
        }
    }

    /// How a frame lines up what it places one way: across a line, or in the
    /// cells of a grid. `None` is what browsers do by themselves: whatever
    /// hugs is made as big as its line. For most text that makes no
    /// difference.
    fn lined_up(&mut self, node: &Node, children: &[&Node], side: Side) -> Option<&'static str> {
        let is_grid = node.layout.mode == LayoutMode::Grid;
        let (start, end) = if is_grid {
            ("start", "end")
        } else {
            ("flex-start", "flex-end")
        };
        let (mut fill, mut care) = (0, 0);
        for child in children {
            match self.extent(Some(node), child, side) {
                Extent::Fills => fill += 1,
                Extent::Hugs if shows_its_size(child, side) => care += 1,
                Extent::Hugs | Extent::Said => {}
            }
        }
        let is_across_columns = is_grid && side == Side::Wide;
        let word = if is_across_columns {
            match node.layout.justify {
                Justify::Center => Some("center"),
                Justify::End => Some(end),
                _ => None,
            }
        } else {
            match node.layout.align {
                Align::Center => Some("center"),
                Align::End => Some(end),
                Align::Baseline if node.layout.mode == LayoutMode::Row => Some("baseline"),
                Align::Start | Align::Stretch | Align::Baseline => None,
            }
        };
        match word {
            Some(_) if fill == children.len() => None,
            None => (care > 0 && care >= fill).then_some(start),
            word => word,
        }
    }

    /// Says what the columns and rows of a grid are.
    fn grid(
        &mut self,
        style: &mut Style,
        node: &Node,
        part: Said<'_, 'a>,
        children: &[&Node],
        is_loose: bool,
    ) {
        style.put("display", "grid");
        style.put("grid-template-columns", self.columns(node, part));
        self.space(style, node, part, Side::Wide, true);
        if !is_loose {
            return;
        }
        let (cells, count) = cells_of(node);
        let mut rows = vec![None; count];
        for (cell, child) in cells
            .iter()
            .zip(children)
            .filter(|(cell, _)| cell.rows == 1)
        {
            let row: &mut Option<bool> = &mut rows[cell.row];
            *row = Some(row.unwrap_or(true) && child.h == Sizing::Fill);
        }
        // Rows where everything fills share what the others leave. Without
        // one, a browser would make all of them taller.
        if rows.contains(&Some(true)) {
            let row = |is_open: Option<bool>| {
                if is_open == Some(true) {
                    "minmax(0, 1fr)".to_owned()
                } else {
                    "auto".to_owned()
                }
            };
            style.put(
                "grid-template-rows",
                repeated(&rows.into_iter().map(row).collect::<Vec<_>>()),
            );
        } else {
            style.put("align-content", "start");
        }
    }

    fn columns(&mut self, node: &Node, part: Said<'_, 'a>) -> String {
        let tracks = match part.and_then(|part| part.layer.get(Key::Columns)) {
            Some(Value::Tracks(tracks)) => match &**tracks {
                Tracks::List(tracks) => Some(tracks),
                Tracks::Count(_) => None,
            },
            _ => None,
        };
        let columns = node.layout.columns.0.iter().enumerate();
        let all = columns.map(|(at, column)| match column {
            Column::Share(share) => format!("minmax(0, {}fr)", number(*share)),
            Column::Is(width) => {
                let bind = match tracks.and_then(|tracks| tracks.get(at)) {
                    Some(Track::Is(width)) => Some(width),
                    _ => None,
                };
                self.vars
                    .length(part, Key::Columns, bind, Use::Size, *width)
            }
            Column::Hug => "max-content".to_owned(),
        });
        repeated(&all.collect::<Vec<_>>())
    }
}

impl Room {
    /// Says how things are lined up.
    fn said(self, style: &mut Style, align: &'static str, justify: &'static str) -> Self {
        if let Some(word) = self.align {
            style.put(align, word);
        }
        if let Some(word) = self.justify {
            style.put(justify, word);
        }
        self
    }
}

/// Whether a row that wraps can be taller than its lines, so that a browser
/// would spread them out.
fn is_tall(node: &Node) -> bool {
    node.h != Sizing::Hug || Side::Tall.limits(node).0 > 0.0
}

/// Columns or rows, without saying the same thing over and over.
fn repeated(all: &[String]) -> String {
    match all {
        [first, rest @ ..] if !rest.is_empty() && rest.iter().all(|own| own == first) => {
            format!("repeat({}, {first})", all.len())
        }
        _ => all.join(" "),
    }
}

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;
