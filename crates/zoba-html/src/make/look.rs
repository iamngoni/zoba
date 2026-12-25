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

use super::{Lens, Maker, paint};
use crate::{
    piece::{Piece, number},
    style::Style,
    tree::Element,
};

/// A radius that no box is large enough for, which makes its ends round
/// whatever becomes of it.
pub(super) const ROUND: f64 = 999.0;

/// The corners of a box, in the order layers have them.
pub(super) fn radius(style: &Style, rect: &Rect, scale: f64) -> Option<Json> {
    let corner = |name: &str| {
        let own = style.get(&format!("border-{name}-radius"));
        let mut sides = css::split(own, ' ').into_iter();
        let across = sides.next().and_then(Along::read).unwrap_or_default();
        let down = sides.next().and_then(Along::read).unwrap_or(across);
        // Layers have round corners only, so an oval one is as round as its
        // shorter side.
        let radius = across.pixels(rect.w).min(down.pixels(rect.h));
        let half = rect.w.min(rect.h) / 2.0;
        if radius >= half - 0.01 && half > 0.0 && radius > 0.0 {
            ROUND
        } else {
            radius * scale
        }
    };
    let corners = ["top-left", "top-right", "bottom-right", "bottom-left"].map(corner);
    if corners.iter().all(|own| *own < 0.05) {
        return None;
    }
    let is_one = corners.iter().all(|own| (own - corners[0]).abs() < 0.05);
    if is_one {
        return Some(number(corners[0]));
    }
    // Corners of their own can't be rounder than there is room for.
    let most = rect.w.min(rect.h) * scale / 2.0;
    Some(json!(corners.map(|own| number(own.min(most)))))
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

impl Maker<'_> {
    /// Gives a piece the look of its element.
    pub(super) fn dress(&mut self, own: &Element, lens: Lens, piece: &mut Piece) -> paint::Ground {
        let style = &own.style;
        let scale = lens.scale;
        let mut ground = self.ground(own, lens);
        let mut borders = paint::border(own, ground.border.take(), lens);
        let mut effects = Vec::new();
        for one in css::shadows(style.get("box-shadow")).unwrap_or_default() {
            let Some(one) = shadow(one, scale) else {
                continue;
            };
            match ring(&one) {
                // The first in CSS lies on top, and here it is the last.
                Some(ring) => borders.push(ring),
                None => effects.push(one),
            }
        }
        if style.is("outline-style", "solid") && style.number("outline-width") > 0.0 {
            let color = style.color("outline-color").filter(|own| own.a > 0);
            let is_beside = style.number("outline-offset").abs() < 1.0;
            if let Some(color) = color.filter(|_| is_beside) {
                let width = number(style.number("outline-width") * scale);
                borders.push(
                    json!({"paint": color.to_string(), "width": width, "align": "outside"}),
                );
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
        for (key, mut all) in [
            ("fill", std::mem::take(&mut ground.fills)),
            ("stroke", borders),
            ("effects", effects),
        ] {
            if all.len() == 1 && key != "effects" {
                piece.set(key, all.remove(0));
            } else if !all.is_empty() {
                piece.set(key, all);
            }
        }
        let has_look = !piece.keys.is_empty();
        if (has_look || style.clips())
            && let Some(radius) = radius(style, &own.rect, scale)
        {
            piece.set("radius", radius);
        }
        piece.clips = style.clips();
        if !has_look && !piece.clips {
            piece.keys.shift_remove("radius");
        }
        self.fade(style, piece);
        ground
    }

    /// How much of something is seen, and how it blends with what is behind.
    pub(super) fn fade(&mut self, style: &Style, piece: &mut Piece) {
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
