//
//  Zoba
//  glyphs.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Signs from fonts of icons, which no other font has. They become the shapes
//! that they are drawn with.

use std::fmt::Write as _;

use zoba_doc::Rect;
use zoba_file::Color;
use zoba_image::{Care, Pixels, Traced, trace};

use super::{Lens, Maker, look_of};
use crate::{
    piece::Piece,
    tree::{Element, Kid},
};

/// The most shapes of a sign. One with more is a small picture, such as a flag.
const SHAPES: usize = 12;

/// What tells one sign from another, as it is drawn in its box.
fn key(own: &Element) -> String {
    let mut key = format!("{:.2} {:.2}", own.rect.w, own.rect.h);
    own.walk(&mut |one| {
        for kid in &one.kids {
            let Kid::Text(text) = kid else {
                continue;
            };
            let (look, color) = (look_of(&text.style), text.style.get("color"));
            let _ = write!(key, " {:?} {look:?} {color}", text.shown);
            for slice in &text.slices {
                let (x, y) = (slice.rect.x - own.rect.x, slice.rect.y - own.rect.y);
                let _ = write!(key, " {x:.2} {y:.2}");
            }
        }
    });
    key
}

/// The colours that the letters of an element have, as faint as what they are
/// in lets them be.
fn colors(own: &Element, opacity: f64) -> Vec<[u8; 4]> {
    let names = ["color", "-webkit-text-fill-color"];
    let said = names.iter().filter_map(|name| own.style.color(name));
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "between two bytes"
    )]
    let faint = |own: u8| (f64::from(own) * opacity).round() as u8;
    let mut all: Vec<[u8; 4]> = said
        .map(|own| [own.r, own.g, own.b, faint(own.a)])
        .collect();
    for kid in own.elements() {
        let own = kid.style.get("opacity").parse::<f64>().unwrap_or(1.0);
        all.extend(colors(kid, opacity * own.clamp(0.0, 1.0)));
    }
    all
}

/// The shapes as an SVG that is as large as `size`. In the picture, that is
/// `room`.
fn drawn(traced: &Traced, room: &Rect, size: (f64, f64)) -> Option<String> {
    let first = traced.shapes.first()?;
    if traced.shapes.len() > SHAPES {
        return None;
    }
    let fill = |[r, g, b, a]: [u8; 4]| format!("fill=\"{}\"", Color { r, g, b, a });
    let is_even = traced.shapes.iter().all(|own| own.color == first.color);
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{:.2}\" height=\"{:.2}\" \
         viewBox=\"{:.2} {:.2} {:.2} {:.2}\" {}>",
        size.0,
        size.1,
        room.x,
        room.y,
        room.w,
        room.h,
        fill(first.color)
    );
    for shape in &traced.shapes {
        svg.push_str("<path");
        if !is_even {
            let _ = write!(svg, " {}", fill(shape.color));
        }
        let _ = write!(svg, " d=\"{}\"/>", shape.path(1.0, (0.0, 0.0)));
    }
    svg.push_str("</svg>");
    Some(svg)
}

impl Maker<'_> {
    /// A sign as shapes, or as a picture when it has too many of them.
    pub(super) fn glyph(&mut self, own: &Element, lens: Lens, piece: &mut Piece) -> bool {
        let key = key(own);
        let svg = if let Some(known) = self.glyphs.get(&key) {
            known.clone()
        } else {
            let made = self.outlined(own);
            self.glyphs.insert(key, made.clone());
            made
        };
        match svg {
            Some(svg) => self.svg(own, &svg, lens, piece),
            None => self.pictured(own, lens, piece),
        }
    }

    fn outlined(&mut self, own: &Element) -> Option<String> {
        if !self.may_shoot() {
            return None;
        }
        let (file, seen) = self.reading.letters(own)?;
        let pixels = Pixels::read(&file).ok()?;
        #[expect(clippy::cast_precision_loss, reason = "a small picture")]
        let density = pixels.width as f64 / seen.w;
        let room = own.room();
        let size = (room.w, room.h);
        let (x, y) = (room.x - own.rect.x - seen.x, room.y - own.rect.y - seen.y);
        let room = Rect::new(x * density, y * density, size.0 * density, size.1 * density);
        let traced = trace(&pixels, Care::default()).dyed(&colors(own, 1.0));
        drawn(&traced, &room, size)
    }
}

#[cfg(test)]
#[path = "glyphs_tests.rs"]
mod tests;
