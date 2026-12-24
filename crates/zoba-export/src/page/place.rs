//
//  Zoba
//  place.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What a layer says about its own size and place.

use zoba_doc::{Node, Rect, Shape, Sizing};
use zoba_file::{Bind, Flip, Key, LayoutMode, PinX, PinY, Real, Size, Value};
use zoba_layout::{cells_of, flows};

use super::{
    Writer,
    element::Element,
    layout::{Room, shows_its_size},
    size::{Extent, LOOSE, SLACK, Side},
    style::{Style, number, px, sides},
    vars::{Said, number_in},
};
use crate::vars::uses::Use;

/// What is around a layer.
#[derive(Clone, Copy)]
pub(crate) struct Around<'n> {
    /// What it is in, unless it is on the page itself.
    pub parent: Option<&'n Node>,
    /// What that has decided for everything in it.
    pub room: &'n Room,
    /// Whether it is the first one its parent places.
    pub is_first: bool,
    /// Whether it is in something that can be pressed.
    pub is_pressed: bool,
    /// What its parent's class is called.
    pub name: &'n str,
}

/// Whether browsers give something the size of what is in it even when it is
/// held on both sides.
fn has_own_size(tag: &str) -> bool {
    matches!(tag, "img" | "svg" | "iframe" | "button")
}

/// How big a layer is asked to be, as it was written.
fn size_of<'p>(part: Said<'p, '_>, side: Side) -> Option<&'p Bind<Real>> {
    match part?.layer.get(side.key()) {
        Some(Value::Size(Size::Is(size))) => Some(size),
        _ => None,
    }
}

/// From the middle of its parent.
fn from_middle(by: f64) -> String {
    match number(by) {
        zero if zero == "0" => "50%".to_owned(),
        by if by.starts_with('-') => format!("calc(50% - {}px)", &by[1..]),
        by => format!("calc(50% + {by}px)"),
    }
}

impl<'a> Writer<'a, '_> {
    /// Says how big a layer is and where it goes, as far as a browser doesn't
    /// come to the same by itself.
    pub fn put(
        &mut self,
        element: &mut Element,
        node: &Node,
        part: Said<'_, 'a>,
        around: Around<'_>,
    ) {
        for side in [Side::Wide, Side::Tall] {
            self.size(&mut element.style, node, part, around.parent, side);
        }
        match around.parent {
            None => {}
            Some(parent) if !flows(parent, node) => {
                self.put_freely(element, node, part, parent);
            }
            Some(parent) => {
                match parent.layout.mode {
                    LayoutMode::Grid => self.put_in_grid(element, node, parent, around.room),
                    _ => self.put_in_line(&mut element.style, node, parent, around.room),
                }
                self.keep_wide(&mut element.style, node, parent, around.room);
                let along = parent.layout.mode;
                margins(&mut element.style, node, along, around);
            }
        }
        turn(&mut element.style, node);
    }

    /// Says how big a layer is, and how big it can be.
    fn size(
        &mut self,
        style: &mut Style,
        node: &Node,
        part: Said<'_, 'a>,
        parent: Option<&Node>,
        side: Side,
    ) {
        let is = side.in_rect(&node.rect);
        let property = side.of("width", "height");
        if self.extent(parent, node, side) == Extent::Said {
            let asked = side.asked(node);
            // Limits have been seen to by now.
            let is_kept = matches!(asked, Sizing::Is(size) if (size - is).abs() < SLACK);
            let bind = size_of(part, side).filter(|_| is_kept);
            let own = self.vars.length(part, side.key(), bind, Use::Size, is);
            style.put(property, own);
            return;
        }
        if parent.is_none() && side == Side::Wide {
            style.put("width", "max-content");
        }
        let (least, most) = side.limits(node);
        let props = part.map(|part| part.layer.props());
        if least > 0.0 {
            let key = side.of(Key::MinW, Key::MinH);
            let own = number_in(props, key);
            let own = self.vars.length(part, key, own, Use::Size, least);
            style.put(side.of("min-width", "min-height"), own);
        }
        if most.is_finite() {
            let key = side.of(Key::MaxW, Key::MaxH);
            let own = number_in(props, key);
            let own = self.vars.length(part, key, own, Use::Size, most);
            style.put(side.of("max-width", "max-height"), own);
        }
    }

    /// Places a layer in a row or a column.
    fn put_in_line(&mut self, style: &mut Style, node: &Node, parent: &Node, room: &Room) {
        let along = side_along(parent);
        if self.extent(Some(parent), node, along) == Extent::Fills {
            style.put(
                "flex",
                if room.basis > 0.0 {
                    format!("1 1 {}", px(room.basis))
                } else {
                    "1".to_owned()
                },
            );
            let least = along.of("min-width", "min-height");
            if !style.has(least) && self.is_cramped(node, along) {
                style.put(least, "0");
            }
        } else if room.is_tight {
            style.put("flex-shrink", "0");
        }
        let across = along.other();
        match (self.extent(Some(parent), node, across), room.align) {
            (Extent::Fills, Some(_)) => style.put("align-self", "stretch"),
            (Extent::Hugs, None) if shows_its_size(node, across) => {
                style.put("align-self", "flex-start");
            }
            _ => {}
        }
    }

    /// Whether what is in a layer that fills wants more room than there is,
    /// which it would get if nobody said anything.
    fn is_cramped(&mut self, node: &Node, side: Side) -> bool {
        let is = side.in_rect(&node.rect);
        match &node.shape {
            Shape::Text(words) => {
                let size = self.artist.set(words, Some(node.rect.w)).size;
                side.of(size.w, size.h) > is + SLACK
            }
            _ => self.natural(node, side) > is + SLACK,
        }
    }

    fn put_in_grid(&mut self, element: &mut Element, node: &Node, parent: &Node, room: &Room) {
        let style = &mut element.style;
        let (columns, rows) = node.span;
        let columns = columns.min(parent.layout.columns.0.len());
        if columns > 1 {
            style.put("grid-column", format!("span {columns}"));
        }
        if rows > 1 {
            style.put("grid-row", format!("span {rows}"));
        }
        for (side, lined_up, own) in [
            (Side::Wide, room.justify, "justify-self"),
            (Side::Tall, room.align, "align-self"),
        ] {
            match (self.extent(Some(parent), node, side), lined_up) {
                (Extent::Fills, _) if matches!(element.tag, "img" | "svg" | "iframe") => {
                    element.style.put(side.of("width", "height"), "100%");
                }
                (Extent::Fills, Some(_)) => element.style.put(own, "stretch"),
                (Extent::Hugs, None) if shows_its_size(node, side) => {
                    element.style.put(own, "start");
                }
                _ => {}
            }
        }
    }

    /// Browsers make what hugs no wider than its parent. Here it sticks out.
    fn keep_wide(&mut self, style: &mut Style, node: &Node, parent: &Node, room: &Room) {
        if parent.layout.mode == LayoutMode::Row
            || room.hugs
            || self.extent(Some(parent), node, Side::Wide) != Extent::Hugs
        {
            return;
        }
        let mut width = Side::Wide.room(parent);
        if parent.layout.mode == LayoutMode::Grid {
            // The cell is only known when it holds something else that fills
            // it, so this goes by equal columns.
            let (cells, _) = cells_of(parent);
            let mut flowing = parent.children.iter().filter(|child| flows(parent, child));
            let at = flowing.position(|child| std::ptr::eq(child, node));
            let span = at
                .and_then(|at| cells.get(at))
                .map_or(1, |cell| cell.columns);
            let count = parent.layout.columns.0.len().max(1);
            #[expect(clippy::cast_precision_loss, reason = "nobody has that many columns")]
            let share = span as f64 / count as f64;
            width *= share;
        }
        self.keep_whole(style, node, width);
    }

    /// Keeps something that hugs from being squeezed into this much room.
    fn keep_whole(&mut self, style: &mut Style, node: &Node, room: f64) {
        if self.natural(node, Side::Wide) <= room - LOOSE {
            return;
        }
        if matches!(node.shape, Shape::Text(_)) {
            style.put("white-space", "nowrap");
        } else {
            style.put("width", "max-content");
        }
    }

    /// Places a layer from the sides its place is measured from.
    fn put_freely(
        &mut self,
        element: &mut Element,
        node: &Node,
        part: Said<'_, 'a>,
        parent: &Node,
    ) {
        element.style.put("position", "absolute");
        let is_group = matches!(parent.shape, Shape::Group { .. });
        let place = node.rect.moved(parent.origin.0, parent.origin.1);
        let (mut x, mut y) = (None, None);
        let ends = [
            (
                Side::Wide,
                "left",
                "right",
                place.x,
                parent.rect.w - place.right(),
            ),
            (
                Side::Tall,
                "top",
                "bottom",
                place.y,
                parent.rect.h - place.bottom(),
            ),
        ];
        for (side, start, end, before, after) in ends {
            let style = &mut element.style;
            let extent = self.extent(Some(parent), node, side);
            if extent == Extent::Fills {
                style.put(start, px(before));
                if has_own_size(element.tag) {
                    let both = before + after;
                    let own = if both.abs() < SLACK {
                        "100%".to_owned()
                    } else {
                        format!("calc(100% - {})", px(both))
                    };
                    style.put(side.of("width", "height"), own);
                } else {
                    style.put(end, px(after));
                }
                continue;
            }
            let pin = if is_group {
                Pinned::Start
            } else {
                pinned(node, side)
            };
            let room = side.in_rect(&parent.rect);
            let room = match pin {
                Pinned::Start => {
                    let own = self.offset(node, part, side, before);
                    style.put(start, own);
                    room - before
                }
                Pinned::End => {
                    let own = self.offset(node, part, side, after);
                    style.put(end, own);
                    room - after
                }
                Pinned::Middle => {
                    let by = side.of(node.x, node.y);
                    style.put(start, from_middle(by));
                    let by_half = match side {
                        Side::Wide => &mut x,
                        Side::Tall => &mut y,
                    };
                    *by_half = Some("-50%");
                    room / 2.0 - by
                }
            };
            if extent == Extent::Hugs && side == Side::Wide {
                self.keep_whole(&mut element.style, node, room);
            }
        }
        match (x, y) {
            (None, None) => {}
            (Some(x), None) => element.style.put("translate", x),
            (x, Some(y)) => {
                let x = x.unwrap_or("0");
                element.style.put("translate", format!("{x} {y}"));
            }
        }
    }

    /// How far a layer is from the side its place is measured from.
    fn offset(&mut self, node: &Node, part: Said<'_, 'a>, side: Side, is: f64) -> String {
        let asked = side.of(node.x, node.y);
        let key = side.of(Key::X, Key::Y);
        // A group is where its first layer is, not where it says.
        let bind = number_in(part.map(|part| part.layer.props()), key);
        let bind = bind.filter(|_| (asked - is).abs() < SLACK);
        self.vars.length(part, key, bind, Use::Size, is)
    }
}

/// The side a layer's place is measured from.
#[derive(Clone, Copy)]
enum Pinned {
    Start,
    Middle,
    End,
}

const fn pinned(node: &Node, side: Side) -> Pinned {
    match (side, node.pin.x, node.pin.y) {
        (Side::Wide, PinX::Left, _) | (Side::Tall, _, PinY::Top) => Pinned::Start,
        (Side::Wide, PinX::Center, _) | (Side::Tall, _, PinY::Middle) => Pinned::Middle,
        (Side::Wide, PinX::Right, _) | (Side::Tall, _, PinY::Bottom) => Pinned::End,
    }
}

/// The way things follow each other in a row or a column.
pub(crate) const fn side_along(parent: &Node) -> Side {
    match parent.layout.mode {
        LayoutMode::Row => Side::Wide,
        _ => Side::Tall,
    }
}

/// Makes room for a turned layer, which takes that of its turned box, and
/// moves layers over each other.
fn margins(style: &mut Style, node: &Node, mode: LayoutMode, around: Around<'_>) {
    let turned = Rect::new(0.0, 0.0, node.rect.w, node.rect.h).turned(node.rotate);
    let (mut across, mut down) = (0.0, 0.0);
    if node.rotate % 180.0 != 0.0 {
        across = (turned.w - node.rect.w) / 2.0;
        down = (turned.h - node.rect.h) / 2.0;
    }
    let (mut left, mut top) = (across, down);
    if let Some((start, between)) = around.room.overlap {
        let by = if around.is_first { start } else { between };
        match mode {
            LayoutMode::Row => left += by,
            _ => top += by,
        }
    }
    if [top, across, down, left]
        .iter()
        .any(|own| own.abs() >= SLACK)
    {
        style.put("margin", sides([top, across, down, left].map(px)));
    }
}

/// Turns and mirrors a layer about its middle.
fn turn(style: &mut Style, node: &Node) {
    if node.rotate != 0.0 {
        style.put("rotate", format!("{}deg", number(node.rotate)));
    }
    match node.flip {
        Some(Flip::X) => style.put("scale", "-1 1"),
        Some(Flip::Y) => style.put("scale", "1 -1"),
        Some(Flip::Both) => style.put("scale", "-1"),
        Some(Flip::None) | None => {}
    }
}

#[cfg(test)]
#[path = "place_tests.rs"]
mod tests;
