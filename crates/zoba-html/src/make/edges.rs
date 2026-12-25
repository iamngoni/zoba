//
//  Zoba
//  edges.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The lines around a box: its border and its outline.
//!
//! One border of a frame has one colour. Where sides of different colours
//! meet, browsers cut both off at a slant, which is how pages make triangles
//! and rings that turn. Then each is an outline of its own.

use std::fmt::Write as _;

use serde_json::{Value as Json, json};
use zoba_doc::{Rect, css};
use zoba_file::Color;

use super::{Lens, Maker, corners::Corners, look::layer, paint::wide};
use crate::{
    order::ROOM,
    piece::{Piece, number},
    style::{SIDES, Style},
    tree::Element,
};

/// From how wide on one can see how two sides of a border meet.
const SEEN: f64 = 2.0;

/// How much darker or lighter the sides of a border get that looks pressed in.
const SHADE: f64 = 0.33;

/// The brightest colour that both sides of such a border are lighter than. It
/// has no room below it.
const DARK: Color = Color::rgb(0x20, 0x20, 0x20);

/// How a line is broken.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Kind {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

/// A line along one side of a box.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Side {
    /// How far inside of the edge it starts.
    start: f64,
    width: f64,
    color: Color,
    kind: Kind,
}

impl Side {
    fn is_like(&self, other: &Self) -> bool {
        (self.color, self.kind) == (other.color, other.kind)
    }

    const fn is_seen(&self) -> bool {
        self.width > 0.0 && self.color.a > 0
    }
}

/// The lines around a box, and the pieces for those that no frame can have.
#[derive(Debug, Default)]
pub(super) struct Edges {
    pub strokes: Vec<Json>,
    pub parts: Vec<Piece>,
    /// What lies over everything in the box.
    pub over: Option<Piece>,
}

/// A colour as it is where light comes from, or where it doesn't.
fn shaded(own: Color, is_light: bool) -> Color {
    let is_dark = own.luminance() <= DARK.luminance();
    let own = if is_dark { brighter(own, SHADE) } else { own };
    match (is_light, is_dark) {
        (true, _) => brighter(own, SHADE),
        (false, true) => own,
        (false, false) => brighter(own, -SHADE),
    }
}

/// A colour whose strongest part is brighter by `by`, and the others with it.
fn brighter(own: Color, by: f64) -> Color {
    let most = f64::from(own.r.max(own.g).max(own.b)) / 255.0;
    if most <= 0.0 {
        return Color::rgb(84, 84, 84).with_alpha(own.a);
    }
    let times = (most + by).clamp(0.0, 1.0) / most;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "from 0 to 255"
    )]
    let part = |own: u8| (f64::from(own) * times).round().min(255.0) as u8;
    Color::rgb(part(own.r), part(own.g), part(own.b)).with_alpha(own.a)
}

/// The lines along a side, from the edge on: one, or two.
fn lines(style: &Style, at: usize) -> [Side; 2] {
    let side = SIDES[at];
    let (width, kind) = (
        style.borders()[at],
        style.get(&format!("border-{side}-style")),
    );
    let color = style.color(&format!("border-{side}-color"));
    let own = Side {
        width,
        color: color.unwrap_or(Color::CLEAR),
        ..Side::default()
    };
    let none = Side {
        start: width,
        ..Side::default()
    };
    // Light falls on them from the top left.
    let is_lit = matches!(at, 0 | 3);
    let shaded = |own: Side, is_in: bool| Side {
        color: shaded(own.color, is_lit != is_in),
        ..own
    };
    let half = width / 2.0;
    let halves = |is_in: bool| {
        let first = Side { width: half, ..own };
        let second = Side {
            start: half,
            ..first
        };
        [shaded(first, is_in), shaded(second, !is_in)]
    };
    match kind {
        "dashed" => [
            Side {
                kind: Kind::Dashed,
                ..own
            },
            none,
        ],
        "dotted" => [
            Side {
                kind: Kind::Dotted,
                ..own
            },
            none,
        ],
        "double" if width >= 3.0 => {
            let third = width / 3.0;
            let first = Side {
                width: third,
                ..own
            };
            let second = Side {
                start: width - third,
                ..first
            };
            [first, second]
        }
        "inset" => [shaded(own, true), none],
        "outset" => [shaded(own, false), none],
        "groove" if width >= 2.0 => halves(true),
        "ridge" if width >= 2.0 => halves(false),
        _ => [own, none],
    }
}

/// The gaps and dashes of a line, as browsers draw them.
fn dash(border: &mut Json, kind: Kind, width: f64) {
    match kind {
        Kind::Solid => {}
        Kind::Dashed => {
            let (dash, gap) = if width < 3.0 { (3.0, 2.0) } else { (2.0, 1.0) };
            border["dash"] = json!([number(width * dash), number(width * gap)]);
        }
        Kind::Dotted => {
            border["dash"] = json!([0.1, number(width * 2.0)]);
            border["cap"] = json!("round");
        }
    }
}

/// The lines around a box as strokes of a frame: one for all the sides that
/// look the same.
fn strokes(ring: &[Side; 4], scale: f64) -> Vec<Json> {
    let mut all: Vec<(Side, [f64; 4])> = Vec::new();
    for (at, side) in ring.iter().enumerate().filter(|(_, own)| own.is_seen()) {
        let width = side.width * scale;
        if let Some((_, widths)) = all.iter_mut().find(|(own, _)| own.is_like(side)) {
            widths[at] = width;
        } else {
            let mut widths = [0.0; 4];
            widths[at] = width;
            all.push((*side, widths));
        }
    }
    let one = |(side, widths): (Side, [f64; 4])| {
        let most = widths.into_iter().fold(0.0, f64::max);
        let mut border = json!({"paint": side.color.to_string(), "width": wide(widths)});
        dash(&mut border, side.kind, most);
        border
    };
    all.into_iter().map(one).collect()
}

/// Whether one can see how two sides that don't look the same meet.
fn is_cut(ring: &[Side; 4]) -> bool {
    let is_solid = ring.iter().all(|own| own.kind == Kind::Solid);
    let meets = |at: usize| {
        let (own, next) = (&ring[at], &ring[(at + 1) % 4]);
        let is_wide = own.width >= SEEN && next.width >= SEEN;
        is_wide && !own.is_like(next) && (own.is_seen() || next.is_seen())
    };
    is_solid && (0..4).any(meets)
}

/// The sides that follow each other and look the same: the first, and how many
/// there are. At least two look different.
fn groups(ring: &[Side; 4]) -> Vec<(usize, usize)> {
    let is_first = |at: &usize| !ring[*at].is_like(&ring[(at + 3) % 4]);
    let first: Vec<usize> = (0..4).filter(is_first).collect();
    let next = first.iter().skip(1).chain(first.first());
    let own = first.iter().zip(next);
    own.map(|(own, next)| (*own, (next + 4 - own - 1) % 4 + 1))
        .filter(|(at, _)| ring[*at].is_seen())
        .collect()
}

/// The outline of some sides of a border with sharp corners.
fn slanted(rect: &Rect, ring: &[Side; 4], first: usize, count: usize) -> String {
    let inset = |at: usize| ring[at].width;
    let corner = |at: usize, is_inside: bool| {
        let by = |at: usize| if is_inside { inset(at) } else { 0.0 };
        let x = if matches!(at, 0 | 3) {
            by(3)
        } else {
            rect.w - by(1)
        };
        let y = if at < 2 { by(0) } else { rect.h - by(2) };
        (x, y)
    };
    let outer = (0..=count).map(|nth| corner((first + nth) % 4, false));
    let inner = (0..=count).rev().map(|nth| corner((first + nth) % 4, true));
    let mut path = String::new();
    for (at, (x, y)) in outer.chain(inner).enumerate() {
        let _ = write!(path, "{}{x} {y}", if at == 0 { 'M' } else { 'L' });
    }
    path.push('Z');
    path
}

impl Maker<'_> {
    /// A layer with an outline whose points count from `from` on the page.
    pub(super) fn drawn(
        &self,
        own: &Element,
        path: &str,
        from: (f64, f64),
        lens: Lens,
    ) -> Option<Piece> {
        let bounds = self.studio.outline(path)?;
        let mut part = layer(
            own,
            "path",
            "Border",
            lens.rect(&bounds.moved(from.0, from.1)),
        );
        part.set("d", path);
        Some(part)
    }

    /// The border and the outline of an element. `shows` is what the border
    /// has instead of a colour.
    pub(super) fn edges(
        &self,
        own: &Element,
        shows: Option<Json>,
        corners: &Corners,
        lens: Lens,
    ) -> Edges {
        let style = &own.style;
        let widths = style.borders().map(|own| own * lens.scale);
        let mut edges = Edges::default();
        if widths.iter().any(|own| *own > 0.0) {
            let image = style.get("border-image-source");
            let shows = shows.or_else(|| css::gradient(image, (own.rect.w, own.rect.h)));
            if let Some(paint) = shows {
                let stroke = json!({"paint": paint, "width": wide(widths)});
                edges.strokes.push(stroke);
            } else {
                let sides: [[Side; 2]; 4] = std::array::from_fn(|at| lines(style, at));
                for nth in 0..2 {
                    self.ring(own, &sides.map(|own| own[nth]), corners, lens, &mut edges);
                }
            }
        }
        self.outline(own, corners, lens, &mut edges);
        for (at, part) in edges.parts.iter_mut().enumerate() {
            part.paint = own.paint + ROOM / 2 + i64::try_from(at).unwrap_or(0);
        }
        edges
    }

    /// One line around a box.
    fn ring(&self, own: &Element, ring: &[Side; 4], corners: &Corners, lens: Lens, to: &mut Edges) {
        if !ring.iter().any(Side::is_seen) {
            return;
        }
        let starts = ring.map(|own| own.start);
        let rect = Rect::new(
            own.rect.x + starts[3],
            own.rect.y + starts[0],
            own.rect.w - starts[1] - starts[3],
            own.rect.h - starts[0] - starts[2],
        );
        let is_outer = starts.iter().all(|own| *own <= 0.0);
        let corners = corners.grown(-starts[0]);
        if is_cut(ring) {
            let width = ring[0].width;
            let is_even = ring.iter().all(|own| (own.width - width).abs() < 0.01);
            let is_round = is_even && !corners.is_oval() && corners.least() > width / 2.0;
            for (first, count) in groups(ring) {
                let color = ring[first].color.to_string();
                let path = if is_round {
                    corners.along((rect.w, rect.h), width, first, count)
                } else {
                    slanted(&rect, ring, first, count)
                };
                let Some(mut part) = self.drawn(own, &path, (rect.x, rect.y), lens) else {
                    continue;
                };
                if is_round {
                    let width = number(width * lens.scale);
                    let stroke = json!({"paint": color, "width": width, "align": "center"});
                    part.set("stroke", stroke);
                } else {
                    part.set("fill", color);
                }
                to.parts.push(part);
            }
            return;
        }
        let mut strokes = strokes(ring, lens.scale);
        if is_outer {
            to.strokes.append(&mut strokes);
            return;
        }
        let mut part = layer(own, "rect", "Border", lens.rect(&rect));
        part.set("stroke", strokes);
        part.keys.extend(
            corners
                .json(&rect, lens.scale)
                .map(|own| ("radius".to_owned(), own)),
        );
        to.parts.push(part);
    }

    /// The line around an element that takes no room.
    fn outline(&self, own: &Element, corners: &Corners, lens: Lens, to: &mut Edges) {
        let style = &own.style;
        let kind = match style.get("outline-style") {
            "dashed" => Kind::Dashed,
            "dotted" => Kind::Dotted,
            "solid" | "double" | "groove" | "ridge" | "inset" | "outset" => Kind::Solid,
            _ => return,
        };
        let width = style.number("outline-width") * lens.scale;
        let color = style.color("outline-color").filter(|own| own.a > 0);
        let Some(color) = color.filter(|_| width > 0.0) else {
            return;
        };
        let paint = color.to_string();
        let mut stroke = json!({"paint": paint, "width": number(width), "align": "outside"});
        dash(&mut stroke, kind, width);
        let away = style.number("outline-offset");
        if away.abs() < 0.5 {
            to.strokes.push(stroke);
            return;
        }
        let rect = own.rect;
        let rect = Rect::new(
            rect.x - away,
            rect.y - away,
            away.mul_add(2.0, rect.w),
            away.mul_add(2.0, rect.h),
        );
        if rect.w < 0.5 || rect.h < 0.5 {
            return;
        }
        let mut part = layer(own, "rect", "Outline", lens.rect(&rect));
        part.set("stroke", stroke);
        part.keys.extend(
            corners
                .grown(away)
                .json(&rect, lens.scale)
                .map(|own| ("radius".to_owned(), own)),
        );
        to.over = Some(part);
    }
}

#[cfg(test)]
#[path = "edges_tests.rs"]
mod tests;
