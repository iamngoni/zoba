//
//  Zoba
//  tone.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Filters that change colours, such as `grayscale(1)` or `invert(1)`.
//!
//! Layers have no such filters. But all that these do is to give each colour
//! another one, whatever is around it. So the layers get those colours from
//! the start, and only pictures are made anew.

use std::fmt::Write as _;

use serde_json::Value as Json;
use zoba_doc::css::{self, Along};
use zoba_draw::Format;
use zoba_file::{Aspect, Asset, AssetData, Color, JsonMap, has_size, sized_svg};
use zoba_image::{Pixels, lighten};

use super::{Maker, look::functions};
use crate::piece::{Piece, What};

/// How much of red, green and blue there is in one of them, and what is added.
type Sum = [f32; 4];

/// What filters do to colours, one after the other.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Tone(Vec<[Sum; 3]>);

/// Between nothing (0) and all (1) of something, from red, green and blue as
/// they are to those of `whole`.
fn between(share: f32, whole: [[f32; 3]; 3]) -> [Sum; 3] {
    let mut own = [[0.0; 4]; 3];
    for (row, sum) in own.iter_mut().enumerate() {
        for (at, part) in sum.iter_mut().take(3).enumerate() {
            let plain = if row == at { 1.0 } else { 0.0 };
            *part = (whole[row][at] - plain).mul_add(share, plain);
        }
    }
    own
}

/// Each of the three for itself: so many times as much, and some more.
const fn each(times: f32, more: f32) -> [Sum; 3] {
    [
        [times, 0.0, 0.0, more],
        [0.0, times, 0.0, more],
        [0.0, 0.0, times, more],
    ]
}

/// Colours with another hue, `angle` further round.
fn hue(angle: f32) -> [Sum; 3] {
    let (sin, cos) = angle.to_radians().sin_cos();
    let light: [f32; 3] = [0.213, 0.715, 0.072];
    let to: [[f32; 3]; 3] = [
        [0.787, -0.715, -0.072],
        [-0.213, 0.285, -0.072],
        [-0.213, -0.715, 0.928],
    ];
    let by: [[f32; 3]; 3] = [
        [-0.213, -0.715, 0.928],
        [0.143, 0.140, -0.283],
        [-0.787, 0.715, 0.072],
    ];
    let mut own = [[0.0; 4]; 3];
    for (row, sum) in own.iter_mut().enumerate() {
        for (at, part) in sum.iter_mut().take(3).enumerate() {
            *part = to[row][at].mul_add(cos, by[row][at].mul_add(sin, light[at]));
        }
    }
    own
}

/// One function of a filter. None for those that do something else.
fn step(name: &str, value: &str) -> Option<[Sum; 3]> {
    const GREY: [[f32; 3]; 3] = [[0.2126, 0.7152, 0.0722]; 3];
    const PALE: [[f32; 3]; 3] = [[0.213, 0.715, 0.072]; 3];
    const BROWN: [[f32; 3]; 3] = [
        [0.393, 0.769, 0.189],
        [0.349, 0.686, 0.168],
        [0.272, 0.534, 0.131],
    ];
    if name == "hue-rotate" {
        #[expect(clippy::cast_possible_truncation, reason = "an angle")]
        return css::angle(value).map(|own| hue(own as f32));
    }
    #[expect(clippy::cast_possible_truncation, reason = "a small number")]
    let amount = Along::read(value).map_or(1.0, |own| (own.share + own.more) as f32);
    let part = amount.clamp(0.0, 1.0);
    Some(match name {
        "grayscale" => between(part, GREY),
        "sepia" => between(part, BROWN),
        "saturate" => between(1.0 - amount.max(0.0), PALE),
        "invert" => each(part.mul_add(-2.0, 1.0), part),
        "brightness" => each(amount.max(0.0), 0.0),
        "contrast" => each(amount.max(0.0), amount.max(0.0).mul_add(-0.5, 0.5)),
        _ => return None,
    })
}

impl Tone {
    /// What a filter does to colours. None when it leaves them as they are.
    pub fn read(filter: &str) -> Option<Self> {
        let steps = functions(filter)
            .into_iter()
            .filter_map(|(name, value)| step(name, value));
        let own: Vec<_> = steps.filter(|own| !is_nothing(own)).collect();
        (!own.is_empty()).then_some(Self(own))
    }

    fn mixed(&self, own: [f32; 3]) -> [f32; 3] {
        self.0.iter().fold(own, |[r, g, b], step| {
            step.map(|[red, green, blue, more]| {
                red.mul_add(r, green.mul_add(g, blue.mul_add(b, more)))
                    .clamp(0.0, 1.0)
            })
        })
    }

    /// What becomes of a colour.
    pub fn color(&self, own: Color) -> Color {
        let [r, g, b] = self.bytes([own.r, own.g, own.b]);
        Color { r, g, b, a: own.a }
    }

    fn bytes(&self, own: [u8; 3]) -> [u8; 3] {
        let mixed = self.mixed(own.map(|own| f32::from(own) / 255.0));
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "from 0 to 255"
        )]
        mixed.map(|own| (own * 255.0).round() as u8)
    }

    /// Changes a picture, and gives it as a file.
    fn picture(&self, file: &[u8]) -> Option<Vec<u8>> {
        let mut own = Pixels::read(file).ok()?;
        let (pixels, _) = own.data.as_chunks_mut::<4>();
        let mut last = ([0; 3], self.bytes([0; 3]));
        for pixel in pixels {
            let [r, g, b, _] = *pixel;
            // Most are as the one before.
            if last.0 != [r, g, b] {
                last = ([r, g, b], self.bytes([r, g, b]));
            }
            pixel[..3].copy_from_slice(&last.1);
        }
        let side = own.width.max(own.height);
        Some(lighten(own.file(Format::Png).ok()?, side))
    }

    /// An SVG that shows another through this.
    fn drawing(&self, svg: &str, (w, h): (u32, u32)) -> Option<String> {
        let natural = (f64::from(w), f64::from(h));
        let own = sized_svg(svg, natural, natural)?;
        let mut steps = String::new();
        for step in &self.0 {
            steps.push_str("<feColorMatrix type=\"matrix\" values=\"");
            for [red, green, blue, more] in step {
                let _ = write!(steps, "{red} {green} {blue} 0 {more} ");
            }
            steps.push_str("0 0 0 1 0\"/>");
        }
        let size = if has_size(svg) {
            format!(" width=\"{w}\" height=\"{h}\"")
        } else {
            String::new()
        };
        let aspect = Aspect::of(svg);
        Some(format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\"\
             {size} viewBox=\"0 0 {w} {h}\" preserveAspectRatio=\"{aspect}\"><defs>\
             <filter id=\"zoba-tone\" filterUnits=\"userSpaceOnUse\" x=\"0\" y=\"0\" \
             width=\"{w}\" height=\"{h}\" color-interpolation-filters=\"sRGB\">{steps}</filter>\
             </defs><g filter=\"url(#zoba-tone)\">{own}</g></svg>"
        ))
    }
}

/// Whether a step gives every colour back as it was.
fn is_nothing(own: &[Sum; 3]) -> bool {
    let plain = each(1.0, 0.0);
    let all = own.iter().flatten().zip(plain.iter().flatten());
    all.into_iter().all(|(a, b)| (a - b).abs() < 0.004)
}

/// Goes over the colours and pictures of a layer and of those in it, as its
/// keys have them.
pub(super) fn recolor(
    keys: &mut JsonMap,
    color: &mut impl FnMut(Color) -> Color,
    asset: &mut impl FnMut(&str) -> Option<String>,
) {
    for (key, own) in keys.iter_mut() {
        match key.as_str() {
            "fill" => paint(own, color, asset),
            "stroke" => match own {
                Json::Array(all) => all.iter_mut().for_each(|own| border(own, color, asset)),
                own => border(own, color, asset),
            },
            "effects" => {
                for own in own.as_array_mut().into_iter().flatten() {
                    if let Some(own) = own.get_mut("color") {
                        dyed(own, color);
                    }
                }
            }
            "runs" | "children" => {
                for own in own.as_array_mut().into_iter().flatten() {
                    if let Json::Object(keys) = own {
                        recolor(keys, color, asset);
                    }
                }
            }
            _ => {}
        }
    }
}

fn border(
    own: &mut Json,
    color: &mut impl FnMut(Color) -> Color,
    asset: &mut impl FnMut(&str) -> Option<String>,
) {
    if own.get("width").is_none() {
        paint(own, color, asset);
    } else if let Some(own) = own.get_mut("paint") {
        paint(own, color, asset);
    }
}

fn dyed(own: &mut Json, color: &mut impl FnMut(Color) -> Color) {
    let before = own.as_str().and_then(|own| own.parse::<Color>().ok());
    if let Some(before) = before {
        *own = color(before).to_string().into();
    }
}

fn paint(
    own: &mut Json,
    color: &mut impl FnMut(Color) -> Color,
    asset: &mut impl FnMut(&str) -> Option<String>,
) {
    match own {
        Json::Array(all) => all.iter_mut().for_each(|own| paint(own, color, asset)),
        Json::Object(keys) => {
            if let Some(own) = keys.get_mut("color") {
                dyed(own, color);
            }
            for stop in keys
                .get_mut("stops")
                .and_then(Json::as_array_mut)
                .into_iter()
                .flatten()
            {
                if let Some(own) = stop.get_mut(0) {
                    dyed(own, color);
                }
            }
            if let Some(own) = keys.get_mut("asset")
                && let Some(new) = own.as_str().and_then(asset)
            {
                *own = new.into();
            }
        }
        own => dyed(own, color),
    }
}

impl Maker<'_> {
    /// Shows a piece and everything in it through a filter.
    pub(super) fn tone(&mut self, piece: &mut Piece, filter: &str) {
        let Some(tone) = Tone::read(filter) else {
            return;
        };
        self.toned(piece, &tone, filter);
    }

    fn toned(&mut self, piece: &mut Piece, tone: &Tone, filter: &str) {
        let mut color = |own: Color| tone.color(own);
        let mut asset = |id: &str| self.another(id, tone, filter);
        recolor(&mut piece.keys, &mut color, &mut asset);
        match &mut piece.what {
            What::Text(words) => {
                for run in &mut words.runs {
                    recolor(run, &mut color, &mut asset);
                }
            }
            What::Holds(kids) => kids
                .iter_mut()
                .for_each(|kid| self.toned(kid, tone, filter)),
            What::Box | What::Layer => {}
        }
    }

    /// A picture as it is seen through a filter.
    fn another(&mut self, id: &str, tone: &Tone, filter: &str) -> Option<String> {
        let key = format!("{id} {filter}");
        if let Some(known) = self.toned.get(&key) {
            return known.clone();
        }
        let made = self
            .assets
            .iter()
            .find(|own| own.id.as_str() == id)
            .and_then(|own| {
                let name = own.id.name();
                let mut asset = match &own.data {
                    AssetData::Text(text) => {
                        let text = tone.drawing(text, own.natural()?)?;
                        Asset::text(&format!("{name}.svg"), "image/svg+xml", &text)
                    }
                    AssetData::Bytes(bytes) => {
                        Asset::from_picture(name, tone.picture(bytes)?).ok()?
                    }
                    _ => return None,
                };
                asset.size = asset.size.or(own.size);
                asset.extra.clone_from(&own.extra);
                Some(asset)
            });
        let made = made.map(|own| self.keep(own));
        if made.is_none() {
            self.note("a filter on a picture");
        }
        self.toned.insert(key, made.clone());
        made
    }
}

#[cfg(test)]
#[path = "tone_tests.rs"]
mod tests;
