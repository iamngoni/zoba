//
//  Zoba
//  look.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! How the box of an element looks: its paints, border, corners and effects.

use serde_json::{Value as Json, json};
use zoba_doc::{
    Rect,
    css::{self, Along},
};
use zoba_file::Color;

use super::{Lens, Maker, corners::Corners, edges::Edges, paint};
use crate::{
    piece::{Hint, Name, Piece, Side, What, number, paints},
    style::Style,
    tree::Element,
};

/// A layer for a part of how an element looks, which stands where it is.
pub(super) fn layer(own: &Element, kind: &str, name: &str, rect: Rect) -> Piece {
    let mut part = Piece {
        what: What::Layer,
        rect,
        name: Name::new(name, 1),
        paint: own.paint,
        is_free: true,
        hint: Hint {
            w: Side::Is,
            h: Side::Is,
            ..Hint::default()
        },
        ..Piece::default()
    };
    part.set("type", kind);
    part
}

/// The functions of a filter, each with what is in its brackets.
pub(super) fn functions(text: &str) -> Vec<(&str, &str)> {
    css::split(text, ' ')
        .into_iter()
        .filter_map(|own| own.strip_suffix(')')?.split_once('('))
        .collect()
}

/// A shadow with its lengths as large as they are seen. None for one that
/// can't be seen.
fn shadow(mut own: Json, scale: f64) -> Option<Json> {
    let color: Color = own["color"].as_str()?.parse().ok()?;
    if color.a == 0 {
        return None;
    }
    own["color"] = json!(color.to_string());
    for key in ["x", "y", "blur", "spread"] {
        let length = own[key].as_f64().unwrap_or(0.0) * scale;
        own[key] = number(length);
    }
    Some(own)
}

/// A shadow that is as sharp as a border, which is what it is there for.
fn ring(own: &Json) -> Option<Json> {
    let is_zero = |key: &str| own[key].as_f64().is_none_or(|own| own.abs() < 0.01);
    let width = own["spread"].as_f64().filter(|own| *own > 0.0)?;
    let is_ring = is_zero("x") && is_zero("y") && is_zero("blur") && width <= 12.0;
    let align = if own["inner"] == true {
        "inside"
    } else {
        "outside"
    };
    is_ring.then(|| json!({"paint": own["color"], "width": number(width), "align": align}))
}

/// The shadows of a text.
pub(super) fn text_shadows(style: &Style, scale: f64) -> Vec<Json> {
    let all = css::shadows(style.get("text-shadow")).unwrap_or_default();
    all.into_iter()
        .filter_map(|own| shadow(own, scale))
        .collect()
}

/// The line around the letters of a text.
pub(super) fn outline(style: &Style, scale: f64) -> Option<Json> {
    let width = style.number("-webkit-text-stroke-width") * scale;
    let color = style.color("-webkit-text-stroke-color")?;
    let is_seen = width > 0.01 && color.a > 0;
    is_seen.then(|| json!({"paint": color.to_string(), "width": number(width), "align": "center"}))
}

/// How much of something is seen, and how it blends with what is behind.
pub(super) fn fade(style: &Style, piece: &mut Piece) {
    let mut opacity = style.get("opacity").parse::<f64>().unwrap_or(1.0);
    for (name, value) in functions(style.get("filter")) {
        if name == "opacity" {
            opacity *= Along::read(value).map_or(1.0, |own| own.share + own.more);
        }
    }
    if opacity < 0.999 {
        piece.set("opacity", number(opacity));
    }
    let blend = style.get("mix-blend-mode");
    match blend {
        "" | "normal" => {}
        "plus-lighter" => piece.set("blend", "linear-dodge"),
        other => piece.set("blend", other),
    }
}

impl Maker<'_> {
    /// Gives a piece the look of its element.
    pub(super) fn dress(&mut self, own: &Element, lens: Lens, piece: &mut Piece) -> paint::Ground {
        let style = &own.style;
        let scale = lens.scale;
        let corners = Corners::of(style, &own.rect);
        let mut ground = self.ground(own, lens);
        let shows = ground.border.take();
        let has_picture = paint::address(style.get("border-image-source")).is_some();
        let picture = has_picture.then(|| self.framed(own)).flatten();
        let mut edges = if let Some((paint, place)) = picture {
            // It shows what is under the border as well.
            (ground.fills, ground.parts) = (Vec::new(), Vec::new());
            if place == own.rect {
                ground.fills.push(paint);
            } else {
                ground.put(own, paint, lens.rect(&place));
            }
            Edges::default()
        } else {
            self.edges(own, shows, &corners, lens)
        };
        let mut effects = Vec::new();
        let mut is_cast = false;
        for one in css::shadows(style.get("box-shadow")).unwrap_or_default() {
            let Some(one) = shadow(one, scale) else {
                continue;
            };
            // The first in CSS lies on top, and here it is the last.
            if let Some(ring) = ring(&one) {
                edges.strokes.push(ring);
            } else {
                is_cast |= one["inner"] != true;
                effects.push(one);
            }
        }
        self.filters(style, scale, &mut effects);
        for (name, value) in functions(style.get("backdrop-filter")) {
            if name == "blur"
                && let Some(radius) = css::length(value, 16.0).filter(|own| *own > 0.0)
            {
                effects.push(json!({"effect": "backdrop-blur", "radius": number(radius * scale)}));
            }
        }
        if is_cast && ground.fills.is_empty() {
            // The box casts it, and not what is in it.
            ground.fills.push(json!(Color::CLEAR.to_string()));
        }
        for (key, all) in [
            ("fill", std::mem::take(&mut ground.fills)),
            ("stroke", edges.strokes),
        ] {
            if !all.is_empty() {
                piece.set(key, paints(all));
            }
        }
        if !effects.is_empty() {
            piece.set("effects", effects);
        }
        piece.clips = style.clips();
        if !piece.keys.is_empty() || piece.clips {
            if corners.is_oval() {
                ground.oval = Some(corners);
            } else if let Some(radius) = corners.json(&own.rect, scale) {
                piece.set("radius", radius);
            }
        }
        ground.parts.extend(edges.parts);
        ground.over = edges.over;
        fade(style, piece);
        ground
    }

    /// The effects that a filter comes to.
    pub(super) fn filters(&mut self, style: &Style, scale: f64, effects: &mut Vec<Json>) {
        for (name, value) in functions(style.get("filter")) {
            match name {
                "blur" => {
                    if let Some(radius) = css::length(value, 16.0).filter(|own| *own > 0.0) {
                        effects.push(json!({"effect": "blur", "radius": number(radius * scale)}));
                    }
                }
                "drop-shadow" => {
                    let all = css::shadows(value).unwrap_or_default();
                    effects.extend(all.into_iter().filter_map(|own| {
                        // Here the radius is what elsewhere is half of it.
                        let mut own = shadow(own, scale)?;
                        own["blur"] = number(own["blur"].as_f64().unwrap_or(0.0) * 2.0);
                        Some(own)
                    }));
                }
                // Others change how solid something is, or its colours.
                "opacity" | "brightness" | "contrast" | "grayscale" | "hue-rotate" | "invert"
                | "saturate" | "sepia" => {}
                other => self.note(&format!("the filter `{other}`")),
            }
        }
    }
}

#[cfg(test)]
#[path = "look_tests.rs"]
mod tests;
