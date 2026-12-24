//
//  Zoba
//  size.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Which sizes a page has to say, and which a browser works out by itself.
//!
//! Most layers that hug come out the same in both. In Zoba a layer that fills
//! doesn't count towards a parent that hugs, and in a browser it does. So
//! where that makes a difference the size is written down.

use zoba_doc::{Column, FillKind, Node, Rect, Shape, Sizing};
use zoba_file::{Key, LayoutMode};
use zoba_layout::{flows, stretches};

use super::{Writer, text::is_plain};

/// Sums of fractions can be a hair apart.
pub(crate) const SLACK: f64 = 0.01;
/// How much wider letters may be in a browser than in Zoba, where text takes a
/// whole number of units.
pub(crate) const LOOSE: f64 = 1.0;
/// Bigger than anything in a design. It stands for the size a photo has by
/// itself, which has nothing to do with the design.
const HUGE: f64 = 1e6;

/// One of the two ways something has a size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Side {
    Wide,
    Tall,
}

impl Side {
    pub const fn other(self) -> Self {
        match self {
            Self::Wide => Self::Tall,
            Self::Tall => Self::Wide,
        }
    }

    /// The width or the height.
    pub const fn of<T: Copy>(self, wide: T, tall: T) -> T {
        match self {
            Self::Wide => wide,
            Self::Tall => tall,
        }
    }

    pub const fn asked(self, node: &Node) -> Sizing {
        self.of(node.w, node.h)
    }

    pub const fn limits(self, node: &Node) -> (f64, f64) {
        self.of(node.w_limits, node.h_limits)
    }

    pub const fn in_rect(self, rect: &Rect) -> f64 {
        self.of(rect.w, rect.h)
    }

    /// The padding at both ends together, where it counts.
    pub fn padding(self, node: &Node) -> f64 {
        if node.layout.mode == LayoutMode::Free {
            return 0.0;
        }
        let padding = &node.layout.padding;
        self.of(padding.left + padding.right, padding.top + padding.bottom)
    }

    pub const fn gap(self, node: &Node) -> f64 {
        self.of(node.layout.column_gap, node.layout.row_gap)
    }

    /// The room inside the padding.
    pub fn room(self, node: &Node) -> f64 {
        self.in_rect(&node.rect) - self.padding(node)
    }

    pub const fn key(self) -> Key {
        self.of(Key::W, Key::H)
    }

    /// Whether the things in a frame follow each other this way.
    pub const fn is_along(self, node: &Node) -> bool {
        matches!(
            (self, node.layout.mode),
            (Self::Wide, LayoutMode::Row) | (Self::Tall, LayoutMode::Column)
        )
    }
}

/// How a layer gets its size one way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Extent {
    /// The page has to say it.
    Said,
    /// It is as big as what is in it, which a browser works out by itself.
    Hugs,
    /// It takes the room its parent has for it.
    Fills,
}

/// Whether a parent makes a child that hugs as big as the line it is in.
fn is_stretched(parent: &Node, child: &Node, side: Side) -> bool {
    let is_across = match parent.layout.mode {
        LayoutMode::Row | LayoutMode::Grid => side == Side::Tall,
        LayoutMode::Column => side == Side::Wide,
        LayoutMode::Free => false,
    };
    is_across && stretches(parent, child, side.asked(child))
}

/// The size a layer takes in its parent, for one that may be turned.
fn turned(node: &Node, side: Side, own: f64) -> f64 {
    if node.rotate % 180.0 == 0.0 {
        own
    } else {
        side.in_rect(&node.bounds())
    }
}

impl Writer<'_, '_> {
    /// How a layer gets its size one way. `parent` is what it is in, unless
    /// it is on the page itself.
    pub fn extent(&mut self, parent: Option<&Node>, node: &Node, side: Side) -> Extent {
        match (side.asked(node), parent) {
            (Sizing::Is(_), _) => Extent::Said,
            (Sizing::Fill, Some(_)) => Extent::Fills,
            (_, Some(parent)) if is_stretched(parent, node, side) => Extent::Fills,
            _ if self.is_known(node, side) => Extent::Hugs,
            _ => Extent::Said,
        }
    }

    /// Whether a browser gives a layer that hugs the size it has here.
    fn is_known(&mut self, node: &Node, side: Side) -> bool {
        match &node.shape {
            Shape::Text(words) => is_plain(node, words),
            Shape::Frame if node.layout.mode != LayoutMode::Free => {
                let (least, most) = side.limits(node);
                let natural = self.natural(node, side).min(most).max(least);
                natural <= side.in_rect(&node.rect) + SLACK
            }
            _ => false,
        }
    }

    /// How big a browser makes a layer when nobody says anything about it.
    pub fn natural(&mut self, node: &Node, side: Side) -> f64 {
        let key = (std::ptr::from_ref(node).addr(), side);
        if let Some(known) = self.naturals.get(&key) {
            return *known;
        }
        let natural = match &node.shape {
            Shape::Text(words) => {
                let width = (side == Side::Tall).then_some(node.rect.w);
                let size = self.artist.set(words, width).size;
                side.of(size.w, size.h)
            }
            Shape::Frame => self.natural_frame(node, side),
            _ => 0.0,
        };
        let natural = if is_photo(node) { HUGE } else { natural };
        self.naturals.insert(key, natural);
        natural
    }

    fn natural_frame(&mut self, node: &Node, side: Side) -> f64 {
        let own = side.in_rect(&node.rect);
        let is_filled = |child: &Node| side.asked(child) == Sizing::Fill;
        let flowing = || node.children.iter().filter(|child| flows(node, child));
        match node.layout.mode {
            LayoutMode::Free => return 0.0,
            LayoutMode::Grid => {
                let shares = |column: &Column| matches!(column, Column::Share(_));
                let is_open = match side {
                    Side::Wide => node.layout.columns.0.iter().any(shares),
                    Side::Tall => false,
                };
                return if is_open || flowing().any(is_filled) {
                    HUGE
                } else {
                    own
                };
            }
            LayoutMode::Row if node.layout.wrap && side == Side::Tall => {
                return if flowing().any(is_filled) { HUGE } else { own };
            }
            LayoutMode::Row | LayoutMode::Column => {}
        }
        let sizes: Vec<f64> = flowing()
            .map(|child| self.takes(node, child, side))
            .collect();
        let inside = if side.is_along(node) {
            let gaps = sizes.len().saturating_sub(1);
            #[expect(clippy::cast_precision_loss, reason = "nobody has that many layers")]
            let gaps = gaps as f64 * side.gap(node);
            sizes.iter().sum::<f64>() + gaps
        } else {
            sizes.into_iter().fold(0.0, f64::max)
        };
        inside + side.padding(node)
    }

    /// How much room a browser thinks a child wants, before it gives out any.
    pub fn takes(&mut self, parent: &Node, child: &Node, side: Side) -> f64 {
        let own = match self.extent(Some(parent), child, side) {
            Extent::Said => side.in_rect(&child.rect),
            Extent::Hugs | Extent::Fills => {
                let (least, most) = side.limits(child);
                self.natural(child, side).min(most).max(least)
            }
        };
        turned(child, side, own)
    }
}

/// Whether a layer is a photo and nothing else, which a page shows as one.
pub(crate) fn is_photo(node: &Node) -> bool {
    let is_box = matches!(
        node.shape,
        Shape::Frame | Shape::Rect | Shape::Ellipse { .. }
    );
    let is_plain = |kind: &FillKind| matches!(kind, FillKind::Solid(_));
    is_box
        && is_whole(node)
        && node.children.is_empty()
        && node.fills.last().is_some_and(|last| {
            matches!(&last.kind, FillKind::Image { fit, .. } if *fit != zoba_file::Fit::Tile)
                && last.opacity >= 1.0
        })
        && node
            .fills
            .iter()
            .rev()
            .skip(1)
            .all(|fill| is_plain(&fill.kind))
        && node
            .fills
            .iter()
            .all(|fill| fill.blend == zoba_file::Blend::Normal)
}

/// Whether nothing is missing from a layer's box, apart from its corners.
pub(crate) fn is_whole(node: &Node) -> bool {
    match node.shape {
        Shape::Ellipse { sweep, hole, .. } => sweep.abs() >= 360.0 && hole <= 0.0,
        _ => true,
    }
}

#[cfg(test)]
#[path = "size_tests.rs"]
mod tests;
