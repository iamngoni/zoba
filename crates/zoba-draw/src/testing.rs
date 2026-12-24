//
//  Zoba
//  testing.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns snippets of JSON into layers that are ready to draw.

#![allow(clippy::unwrap_used, reason = "a helper that breaks fails its test")]

use serde_json::Value as Json;
use skia_safe::{
    AlphaType, ColorSpace, ColorType, Data, Image, ImageInfo, image::CachingHint, images,
};
use zoba_doc::{
    Node, Rect, Resolver,
    testing::{PAGE, design_with, path},
};
use zoba_file::{Asset, Color};

use crate::{Artist, Format, Look, Shot, Stir, Stock, encode};

/// Pixels that can be looked at one by one.
pub(crate) struct Photo {
    pixels: Vec<u8>,
    w: usize,
}

impl Photo {
    /// Pixels of four bytes each: red, green, blue and alpha.
    pub fn new(pixels: Vec<u8>, w: usize) -> Self {
        Self { pixels, w }
    }

    /// Leaves it in the folder `ZOBA_SHOTS` names, if any, to be looked at.
    pub fn leave(&self, name: &str) {
        let Some(folder) = std::env::var_os("ZOBA_SHOTS") else {
            return;
        };
        let side = |length: usize| i32::try_from(length).unwrap();
        let info = ImageInfo::new(
            (side(self.w), side(self.pixels.len() / self.w / 4)),
            ColorType::RGBA8888,
            AlphaType::Unpremul,
            ColorSpace::new_srgb(),
        );
        let pixels = Data::new_copy(&self.pixels);
        let image = images::raster_from_data(&info, pixels, self.w * 4).unwrap();
        let png = encode(&image, Format::Png).unwrap();
        std::fs::write(std::path::Path::new(&folder).join(name), png).unwrap();
    }

    /// Red, green, blue and alpha.
    pub fn at(&self, x: usize, y: usize) -> [u8; 4] {
        let at = (y * self.w + x) * 4;
        self.pixels[at..at + 4].try_into().unwrap()
    }

    /// Whether a pixel is this colour, give or take a little.
    pub fn is(&self, (x, y): (usize, usize), color: &str) -> bool {
        let color: Color = color.parse().unwrap();
        let near = |(a, b): (u8, u8)| a.abs_diff(b) <= 2;
        let wanted = [color.r, color.g, color.b, color.a];
        self.at(x, y).into_iter().zip(wanted).all(near)
    }

    /// How dark a pixel is, from 0 (white) to 255 (black).
    pub fn dark(&self, x: usize, y: usize) -> u8 {
        let [r, g, b, _] = self.at(x, y);
        255 - r.max(g).max(b)
    }

    /// The colours in one line across, without repeats.
    pub fn across(&self, y: usize) -> Vec<[u8; 4]> {
        let mut line: Vec<_> = (0..self.w).map(|x| self.at(x, y)).collect();
        line.dedup();
        line
    }
}

pub(crate) fn develop(image: &Image) -> Photo {
    let info = ImageInfo::new(
        image.dimensions(),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        ColorSpace::new_srgb(),
    );
    let w = usize::try_from(image.width()).unwrap();
    let mut pixels = vec![0; w * usize::try_from(image.height()).unwrap() * 4];
    assert!(image.read_pixels(&info, &mut pixels, w * 4, (0, 0), CachingHint::Allow));
    Photo::new(pixels, w)
}

/// Draws layers on a white square of 100 by 100.
pub(crate) fn photo(layers: &[Json]) -> Photo {
    photo_with(layers, 1.0, &Look::default())
}

/// Draws layers that use some assets.
pub(crate) fn photo_of(assets: &[Asset], layers: &[Json]) -> Photo {
    snap(&stage_with(assets, layers), 1.0, &Look::default())
}

pub(crate) fn photo_with(layers: &[Json], scale: f32, look: &Look<'_>) -> Photo {
    snap(&stage(layers), scale, look)
}

/// Draws layers that use some assets, and says what won't stay the same.
pub(crate) fn photo_and_stir(assets: &[Asset], layers: &[Json], look: &Look<'_>) -> (Photo, Stir) {
    let nodes = stage_with(assets, layers);
    let mut artist = Artist::new(&Stock::default());
    let photo = snap_by(&mut artist, &nodes, 1.0, look);
    (photo, artist.stirred())
}

fn snap(nodes: &[Node], scale: f32, look: &Look<'_>) -> Photo {
    snap_by(&mut Artist::new(&Stock::default()), nodes, scale, look)
}

fn snap_by(artist: &mut Artist, nodes: &[Node], scale: f32, look: &Look<'_>) -> Photo {
    let shot = Shot {
        area: Rect::new(0.0, 0.0, 100.0, 100.0),
        scale,
        background: Some(Color::WHITE),
    };
    let nodes: Vec<_> = nodes.iter().collect();
    develop(&artist.picture(&nodes, &shot, look).unwrap())
}

/// The layers of a design, placed.
pub(crate) fn stage(layers: &[Json]) -> Vec<Node> {
    stage_with(&[], layers)
}

pub(crate) fn stage_with(assets: &[Asset], layers: &[Json]) -> Vec<Node> {
    let doc = design_with(assets, layers);
    let mut artist = Artist::new(&Stock::default());
    let mut resolver = Resolver::new(&doc);
    let tops = doc.children(&path(PAGE)).to_vec();
    tops.iter()
        .map(|top| {
            let mut node = resolver.resolve(*top).unwrap();
            zoba_layout::place(&mut node, &mut artist);
            node
        })
        .collect()
}
