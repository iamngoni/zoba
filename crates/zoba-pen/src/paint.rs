//
//  Zoba
//  paint.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Fills, borders and effects.

use serde_json::{Value as Json, json};
use zoba_file::{Blend, Fit, JsonMap, Key, is_amount};

use crate::{
    assets::Use,
    convert::Making,
    vars::{Turn, colour},
};

/// The most points a mesh has across or down.
const MOST_POINTS: u64 = 16;

impl Making<'_, '_> {
    /// Coats of paint, the last on top.
    pub fn paints(&mut self, json: &Json) -> Json {
        let mut paints = match json {
            Json::Array(all) => all.iter().filter_map(|json| self.paint(json)).collect(),
            json => Vec::from_iter(self.paint(json)),
        };
        match paints.len() {
            1 => paints.remove(0),
            _ => Json::Array(paints),
        }
    }

    pub fn color(&mut self, json: &Json) -> Option<Json> {
        if json.as_str().is_some_and(|color| color.starts_with('$')) {
            return Some(json.clone());
        }
        let color = colour(json).map(Json::from);
        if color.is_none() {
            self.note("A colour isn't one Zoba can read, so it was left out");
        }
        color
    }

    fn paint(&mut self, json: &Json) -> Option<Json> {
        let Some(paint) = json.as_object() else {
            return self.color(json);
        };
        let mut made = match paint.get("type").and_then(Json::as_str) {
            Some("color") => {
                json!({"paint": "solid", "color": self.color(paint.get("color")?)?})
            }
            Some("gradient") => self.gradient(paint)?,
            Some("mesh_gradient") => self.mesh(paint)?,
            Some("image") => self.image(paint)?,
            Some("shader") => self.shader(paint, "paint")?,
            _ => {
                self.note("A fill is of a kind Zoba doesn't know, so it was left out");
                return None;
            }
        };
        if let Some(opacity) = paint.get("opacity")
            && let Some(opacity) = self.fraction(opacity)
        {
            made["opacity"] = opacity;
        }
        if let Some(blend) = self.blend(paint) {
            made["blend"] = blend;
        }
        if let Some(hidden) = self.hidden(paint) {
            made["hidden"] = hidden;
        }
        Some(made)
    }

    fn hidden(&mut self, map: &JsonMap) -> Option<Json> {
        let hidden = self.turned(map.get("enabled")?, Turn::Not)?;
        (hidden != json!(false)).then_some(hidden)
    }

    fn blend(&mut self, map: &JsonMap) -> Option<Json> {
        let word = map.get("blendMode")?.as_str()?;
        let Some(blend) = Blend::from_word(word) else {
            self.note(format!("Zoba has no way of blending called `{word}`"));
            return None;
        };
        (blend != Blend::Normal).then(|| json!(blend.word()))
    }

    /// A number under a key, where it can't follow a variable.
    fn number(&mut self, map: &JsonMap, key: &str, otherwise: f64) -> f64 {
        self.fixed(map.get(key)).unwrap_or(otherwise)
    }

    fn gradient(&mut self, paint: &JsonMap) -> Option<Json> {
        let kind = paint.get("gradientType")?.as_str()?;
        let none = JsonMap::new();
        let map = |key: &str| paint.get(key).and_then(Json::as_object).unwrap_or(&none);
        let (center, size) = (map("center"), map("size"));
        let at = [self.number(center, "x", 0.5), self.number(center, "y", 0.5)];
        let (w, h) = (
            self.number(size, "width", 1.0),
            self.number(size, "height", 1.0),
        );
        // Pen turns the other way, and starts from the top. It works the
        // gradient out on a square and stretches it over the layer, which only
        // shows when it is turned.
        let angle = (-self.number(paint, "rotation", 0.0)).rem_euclid(360.0);
        let mut stops = Vec::new();
        for stop in paint.get("colors")?.as_array()? {
            if let Some(color) = stop.get("color").and_then(|color| self.color(color)) {
                stops.push(json!([color, stop.get("position").unwrap_or(&json!(0))]));
            }
        }
        if stops.is_empty() {
            return None;
        }
        let (mut made, shows_after) = match kind {
            "linear" => {
                let (from, to) = zoba_doc::css::stretched_line(angle, at, h);
                (json!({"paint": "linear", "from": from, "to": to}), 90.0)
            }
            "radial" | "angular" => (
                json!({"paint": kind, "at": at, "size": [w, h], "angle": angle}),
                180.0,
            ),
            _ => return None,
        };
        if angle % shows_after != 0.0 {
            made["stretch"] = json!(true);
        }
        made["stops"] = json!(stops);
        Some(made)
    }

    fn mesh(&mut self, paint: &JsonMap) -> Option<Json> {
        let count = |key: &str| paint.get(key).and_then(Json::as_u64).unwrap_or(2);
        let (columns, rows) = (count("columns"), count("rows"));
        let fits = |count: u64| (2..=MOST_POINTS).contains(&count);
        let empty = Vec::new();
        let list = |key: &str| paint.get(key).and_then(Json::as_array).unwrap_or(&empty);
        let (colors, points) = (list("colors"), list("points"));
        let wanted = usize::try_from(columns * rows).ok()?;
        if !fits(columns) || !fits(rows) || colors.len() < wanted {
            self.note("A mesh gradient has no colour for some of its points, so it was left out");
            return None;
        }
        let colors: Vec<Json> = colors[..wanted]
            .iter()
            .map(|color| self.color(color).unwrap_or_else(|| json!("#00000000")))
            .collect();
        let mut made = json!({"paint": "mesh", "columns": columns, "rows": rows, "colors": colors});
        if points.len() == wanted {
            made["points"] = points.iter().map(point).collect();
        }
        Some(made)
    }

    fn image(&mut self, paint: &JsonMap) -> Option<Json> {
        let from = paint.get("url")?.as_str()?;
        let asset = self.assets.bring(from, Use::Picture, self.report);
        let mut made = json!({"paint": "image", "asset": asset.as_str()});
        if let Some(fit) = paint
            .get("mode")
            .and_then(Json::as_str)
            .and_then(Fit::from_word)
        {
            made["fit"] = json!(fit.word());
        }
        if let Some(Json::Array(matrix)) = paint.get("transform") {
            let matrix: Vec<f64> = matrix.iter().filter_map(Json::as_f64).collect();
            match crop(&matrix) {
                Some(crop) => made["crop"] = json!(crop),
                None => self.note("A picture is cropped at an angle, which Zoba can't do"),
            }
        }
        Some(made)
    }

    /// A shader, as a paint or as an effect.
    fn shader(&mut self, map: &JsonMap, what: &str) -> Option<Json> {
        let from = map.get("url")?.as_str()?;
        let asset = self.assets.bring(from, Use::Shader, self.report);
        let mut made = json!({what: "shader", "asset": asset.as_str()});
        if let Some(Json::Object(inputs)) = map.get("uniforms") {
            made["inputs"] = self.inputs(inputs, true);
        }
        Some(made)
    }

    /// What a script or a shader is given. Other text a shader is given names
    /// a picture.
    pub fn inputs(&mut self, inputs: &JsonMap, for_shader: bool) -> Json {
        let mut made = JsonMap::new();
        for (name, json) in inputs {
            let json = match json.as_str() {
                Some(text) if self.world.variable(self.raw.file, json).is_some() => {
                    if is_amount(text) {
                        json!({"var": text.trim_start_matches('$')})
                    } else {
                        json.clone()
                    }
                }
                Some(text)
                    if for_shader
                        && !text.starts_with(['#', '$'])
                        && !text.starts_with("pencil:") =>
                {
                    json!(self.assets.bring(text, Use::Picture, self.report).as_str())
                }
                Some(text) if text.starts_with('$') => json!({"text": text}),
                _ => json.clone(),
            };
            made.insert(name.clone(), json);
        }
        Json::Object(made)
    }

    /// The border. Only some shapes can have a different one on each side.
    pub fn border(&mut self, is_sided: bool) {
        const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];
        let (paint, width) = (self.get("stroke"), self.get("strokeWidth"));
        let (align, cap) = (self.get("strokeAlignment"), self.get("strokeLinecap"));
        let (join, dash) = (self.get("strokeLinejoin"), self.get("strokeDash"));
        // Without a colour or a width there is nothing to draw.
        let (Some(paint), Some(width)) = (paint, width) else {
            return;
        };
        let is_nothing = |json: &Json| json.as_f64().is_some_and(|width| width <= 0.0);
        let width = match width {
            Json::Object(sides) => {
                let sides = SIDES.map(|side| sides.get(side).cloned().unwrap_or(json!(0)));
                if sides.iter().all(is_nothing) {
                    return;
                }
                if is_sided {
                    json!(sides)
                } else {
                    let widest = sides
                        .iter()
                        .filter_map(|side| self.world.number(self.raw.file, Some(side)))
                        .fold(0.0, f64::max);
                    json!(widest)
                }
            }
            width if is_nothing(width) => return,
            width => width.clone(),
        };
        let paint = self.paints(paint);
        if paint == json!([]) {
            return;
        }
        let mut made = json!({"paint": paint, "width": width});
        made["align"] = match align.and_then(Json::as_str) {
            Some("inner") => json!("inside"),
            Some("outer") => json!("outside"),
            _ => json!("center"),
        };
        for (key, word, known) in [
            ("cap", cap, ["butt", "round", "square"]),
            ("join", join, ["miter", "round", "bevel"]),
        ] {
            if let Some(word) = word
                .and_then(Json::as_str)
                .filter(|word| known.contains(word))
            {
                made[key] = json!(word);
            }
        }
        if let Some(dash @ Json::Array(_)) = dash {
            made["dash"] = dash.clone();
        }
        self.put(Key::Stroke, &made);
    }

    /// Shadows, blurs, glass and shaders.
    pub fn effects(&mut self, json: &Json) -> Json {
        match json {
            Json::Array(all) => all.iter().filter_map(|json| self.effect(json)).collect(),
            json => self.effect(json).into_iter().collect(),
        }
    }

    fn effect(&mut self, json: &Json) -> Option<Json> {
        let effect = json.as_object()?;
        let zero = json!(0);
        let get = |key: &str| effect.get(key).unwrap_or(&zero);
        let mut made = match effect.get("type")?.as_str()? {
            // Pen's blurs go half as far as CSS's do for the same number.
            "blur" => {
                json!({"effect": "blur", "radius": self.turned(get("radius"), Turn::Half)?})
            }
            "background_blur" => {
                json!({"effect": "backdrop-blur", "radius": self.turned(get("radius"), Turn::Half)?})
            }
            "glass" => {
                let blur = self.turned(get("blur"), Turn::Half)?;
                let tint = effect.get("tint").and_then(|tint| self.color(tint));
                json!({
                    "effect": "glass",
                    "refraction": get("refraction"),
                    "depth": get("depth"),
                    "blur": blur,
                    "tint": tint.unwrap_or_else(|| json!("#00000000")),
                })
            }
            "shadow" => {
                let offset = |side: &str| get("offset").get(side).unwrap_or(&zero);
                let color = effect.get("color").and_then(|color| self.color(color));
                let mut made = json!({
                    "effect": "shadow",
                    "x": offset("x"),
                    "y": offset("y"),
                    "blur": get("blur"),
                    "spread": get("spread"),
                    "color": color.unwrap_or_else(|| json!("#000000")),
                    "inner": effect.get("shadowType").and_then(Json::as_str) == Some("inner"),
                });
                if let Some(blend) = self.blend(effect) {
                    made["blend"] = blend;
                }
                made
            }
            "shader" => self.shader(effect, "effect")?,
            _ => {
                self.note("An effect is of a kind Zoba doesn't know, so it was left out");
                return None;
            }
        };
        if let Some(hidden) = self.hidden(effect) {
            made["hidden"] = hidden;
        }
        Some(made)
    }
}

/// A point of a mesh, with the bends that were set by hand.
fn point(json: &Json) -> Json {
    let Some(at) = json.get("position") else {
        return json.clone();
    };
    let mut made = json!({"at": at});
    for side in ["left", "right", "top", "bottom"] {
        if let Some(handle) = json.get(format!("{side}Handle")) {
            made[side] = handle.clone();
        }
    }
    made
}

/// The part of a picture that a matrix leaves: left, top, right and bottom.
/// `None` when it is turned or slanted.
fn crop(matrix: &[f64]) -> Option<[f64; 4]> {
    let [a, b, c, d, x, y] = *matrix else {
        return None;
    };
    if b.abs() > 1e-6 || c.abs() > 1e-6 || a <= 0.0 || d <= 0.0 {
        return None;
    }
    let sides = [-x / a, -y / d, (1.0 - x) / a, (1.0 - y) / d].map(|side| side.clamp(0.0, 1.0));
    (sides[0] < sides[2] && sides[1] < sides[3]).then_some(sides)
}

#[cfg(test)]
#[path = "paint_tests.rs"]
mod tests;
