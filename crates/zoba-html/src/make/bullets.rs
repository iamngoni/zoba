//
//  Zoba
//  bullets.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The signs beside the items of lists. Browsers draw those that aren't
//! numbers themselves, and larger than the letters that stand for them.

use serde_json::json;
use zoba_doc::Rect;

use super::{Lens, Maker, look::layer, paint, pictures::Kept};
use crate::{
    piece::{Piece, number},
    tree::{Element, Kid},
};

/// How large the sign of something that folds is, as a share of its letters.
const FOLDED: f64 = 0.66;

/// What a browser draws beside an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sign {
    Disc,
    Circle,
    Square,
    /// Something that folds, and is open.
    Open,
    Closed,
}

impl Sign {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "disc" => Self::Disc,
            "circle" => Self::Circle,
            "square" => Self::Square,
            "disclosure-open" => Self::Open,
            "disclosure-closed" => Self::Closed,
            _ => return None,
        })
    }

    /// Where it is, in a line whose letters are in this box, `ascent` of it
    /// above where they stand.
    fn place(self, letters: &Rect, ascent: f64, size: f64) -> Rect {
        if matches!(self, Self::Open | Self::Closed) {
            let side = size * FOLDED;
            return Rect::new(letters.x, letters.y + ascent - side, side, side);
        }
        let above = (ascent * 2.0 / 3.0).floor();
        let side = f64::midpoint(above, 1.0).floor();
        let top = (3.0 * (ascent - above) / 2.0).floor();
        Rect::new(letters.x + 1.0, letters.y + top, side, side)
    }
}

impl Maker<'_> {
    /// The sign beside an item, as the shape or the picture that a browser
    /// shows. None for numbers and letters.
    pub(super) fn bullet(&mut self, own: &Element, holder: &Element, lens: Lens) -> Option<Piece> {
        if own.tag != "::marker" || !own.style.is_seen() {
            return None;
        }
        let mut piece = layer(own, "rect", "Bullet", lens.rect(&own.rect));
        piece.is_free = false;
        if let Some(address) = paint::address(own.style.get("list-style-image")) {
            let Kept { id, natural } = self.asset(&address)?;
            let metrics = self.metrics(&own.style);
            // One that doesn't say how large it is gets half as high as letters.
            let side = metrics.ascent.round() / 2.0;
            let (w, h) = if natural.is_loose {
                paint::drawn("auto", Some(&natural), (side, side))
            } else {
                natural.size
            };
            // It stands on the line that the letters stand on.
            let lead = ((self.height(&own.style) - metrics.line) / 2.0).floor();
            let above = lead + metrics.ascent.round();
            let top = own.rect.y + (above - h).max(0.0);
            piece.rect = lens.rect(&Rect::new(own.rect.x, top, w, h));
            piece.set(
                "fill",
                json!({"paint": "image", "asset": id, "fit": "cover"}),
            );
            return Some(piece);
        }
        let sign = Sign::named(own.style.get("list-style-type")).filter(|_| holder.extra.sign)?;
        let ascent = self.metrics(&own.style).ascent;
        let letters = own.kids.iter().find_map(|kid| match kid {
            Kid::Text(own) => own.slices.first().map(|own| own.rect),
            Kid::Element(_) => None,
        })?;
        let size = own.style.number("font-size");
        piece.rect = lens.rect(&sign.place(&letters, ascent.round(), size));
        let color = own.style.color("color").unwrap_or_default().to_string();
        match sign {
            Sign::Disc => piece.set("type", "ellipse"),
            Sign::Square => {}
            Sign::Circle => {
                piece.set("type", "ellipse");
                let width = number(lens.scale);
                piece.set(
                    "stroke",
                    json!({"paint": color, "width": width, "align": "center"}),
                );
                return Some(piece);
            }
            Sign::Open | Sign::Closed => {
                let (path, part) = if sign == Sign::Open {
                    ("M0 7L50 93L100 7Z", [0.0, 0.07, 1.0, 0.86])
                } else {
                    ("M0 0L86 50L0 100Z", [0.0, 0.0, 0.86, 1.0])
                };
                let Rect { x, y, w, h } = piece.rect;
                let [left, top, across, down] = part;
                piece.rect = Rect::new(w.mul_add(left, x), h.mul_add(top, y), w * across, h * down);
                piece.set("type", "path");
                piece.set("d", path);
            }
        }
        piece.set("fill", color);
        Some(piece)
    }
}

#[cfg(test)]
#[path = "bullets_tests.rs"]
mod tests;
