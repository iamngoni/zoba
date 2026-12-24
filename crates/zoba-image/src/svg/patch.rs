//
//  Zoba
//  patch.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Pictures in SVGs, and pictures of what Zoba has no equal for.

use resvg::{
    tiny_skia::{Pixmap, Rect, Transform},
    usvg::{BlendMode, Group, Image, ImageKind, Node, Pattern},
};
use serde_json::{Value as Json, json};
use zoba_draw::Format;
use zoba_file::Asset;

use super::{
    Reader, holds, name, number,
    paint::{blend, light, share},
    reach,
    shape::{self, Way},
};
use crate::{pixels::Pixels, take::take_in};

/// How many pixels a picture of something has for every unit.
const FINE: f32 = 2.0;

/// How many pixels its longer side has at least, and at most.
const SIDES: (f32, f32) = (1024.0, 2048.0);

impl Reader<'_> {
    /// A picture. The group it is in has made room for it.
    pub(super) fn image(&mut self, image: &Image) -> Option<Vec<Json>> {
        if !image.is_visible() {
            return Some(Vec::new());
        }
        let own = image.bounding_box();
        if let ImageKind::SVG(tree) = image.kind() {
            let is_inside = reach(tree.root()).is_none_or(|drawn| holds(own, drawn));
            return is_inside.then(|| self.children(tree.root()));
        }
        if self.is_light {
            return None;
        }
        let way = Way::of(self.at, own)?;
        let name = name(image.id());
        let asset = self.kept(image, name.as_deref())?;
        let paint = json!({"paint": "image", "asset": asset, "fit": "stretch"});
        let mut layer = shown(own.transform(way.level)?, &paint, name);
        if way.turn != 0.0 {
            layer["rotate"] = number(way.turn);
        }
        if let Some(side) = way.flips {
            layer["flip"] = json!(side);
        }
        Some(vec![layer])
    }

    /// The fill of a shape that is one picture, as Figma writes it.
    pub(super) fn tile(&mut self, pattern: &Pattern, to: Transform, bounds: Rect) -> Option<Json> {
        let to = to.pre_concat(pattern.transform());
        let tile = pattern.rect().to_rect();
        let (image, inside) = only(pattern.root(), to.pre_translate(tile.x(), tile.y()), bounds)?;
        let is_level = |to: Transform| {
            let is_straight = to.kx.abs() < 1e-6 && to.ky.abs() < 1e-6;
            is_straight && to.sx > 0.0 && to.sy > 0.0
        };
        if self.is_light || !is_level(to) || !is_level(inside) {
            return None;
        }
        let place = image.bounding_box().transform(inside)?;
        // The picture and its tile have to reach everywhere.
        if !reaches(tile.transform(to)?, bounds) || !reaches(place, bounds) {
            return None;
        }
        let crop = [
            (bounds.left() - place.left()) / place.width(),
            (bounds.top() - place.top()) / place.height(),
            (bounds.right() - place.left()) / place.width(),
            (bounds.bottom() - place.top()) / place.height(),
        ];
        let asset = self.kept(image, None)?;
        let mut paint = json!({"paint": "image", "asset": asset, "fit": "stretch"});
        let is_cut = |(side, whole): (f32, f32)| (side - whole).abs() > 0.001;
        if crop.into_iter().zip([0.0, 0.0, 1.0, 1.0]).any(is_cut) {
            let part = |side: f32| share(f64::from(side.clamp(0.0, 1.0)));
            paint["crop"] = json!(crop.map(part));
        }
        Some(paint)
    }

    /// Keeps the file of a picture for the design, and says what it is called
    /// there.
    fn kept(&mut self, image: &Image, name: Option<&str>) -> Option<String> {
        let (ending, bytes) = match image.kind() {
            ImageKind::JPEG(bytes) => ("jpg", bytes),
            ImageKind::PNG(bytes) => ("png", bytes),
            ImageKind::GIF(bytes) => ("gif", bytes),
            ImageKind::WEBP(bytes) => ("webp", bytes),
            ImageKind::SVG(_) => return None,
        };
        let bytes = take_in(bytes.to_vec()).ok()?;
        let name = format!("{}.{ending}", name.unwrap_or("picture"));
        Some(self.keep(Asset::from_picture(&name, bytes).ok()?))
    }

    fn keep(&mut self, asset: Asset) -> String {
        let id = asset.id.to_string();
        if self.assets.iter().all(|other| other.id != asset.id) {
            self.assets.push(asset);
        }
        id
    }

    /// A picture of what Zoba has no equal for, or of the part of it that is
    /// in some `room`.
    pub(super) fn patch(&mut self, node: &Node, room: Option<Rect>) -> Option<Json> {
        let (own, at) = match node {
            Node::Group(group) => {
                let own = group.layer_bounding_box().to_rect();
                (own, self.at.pre_concat(group.transform()))
            }
            node => (node.stroke_bounding_box(), self.at),
        };
        let mut place = own.transform(at)?.intersect(&self.sheet)?;
        if let Some(room) = room {
            place = place.intersect(&room.transform(at)?)?;
        }
        let longest = place.width().max(place.height()).max(1.0);
        let scale = FINE.max(SIDES.0 / longest).min(SIDES.1 / longest);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "from 1 to the most"
        )]
        let side = |length: f32| (length * scale).ceil().clamp(1.0, SIDES.1) as u32;
        let (wide, high) = (side(place.width()), side(place.height()));
        let mut drawn = Pixmap::new(wide, high)?;
        // It is drawn as if it started where it is on a page of its own.
        let start = node.abs_layer_bounding_box()?;
        let to = Transform::from_scale(scale, scale)
            .pre_translate(-place.x(), -place.y())
            .pre_concat(self.at)
            .pre_translate(start.x(), start.y());
        resvg::render_node(node, to, &mut drawn.as_mut())?;
        let mut pixels = Pixels {
            width: usize::try_from(wide).ok()?,
            height: usize::try_from(high).ok()?,
            data: drawn.take_demultiplied(),
        };
        if self.is_light {
            for pixel in pixels.data.as_chunks_mut::<4>().0 {
                let [red, green, blue, solid] = *pixel;
                let light = light([red, green, blue]) * f32::from(solid);
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "at most 255"
                )]
                let light = light.round() as u8;
                *pixel = [255, 255, 255, light];
            }
        }
        if pixels
            .data
            .iter()
            .skip(3)
            .step_by(4)
            .all(|solid| *solid == 0)
        {
            return None;
        }
        let name = name(node.id());
        let file = format!("{}.png", name.as_deref().unwrap_or("effect"));
        let file = Asset::from_picture(&file, pixels.file(Format::Png).ok()?);
        let asset = self.keep(file.ok()?);
        let paint = json!({"paint": "image", "asset": asset, "fit": "stretch"});
        #[expect(clippy::cast_precision_loss, reason = "at most the most")]
        let length = |side: u32| side as f32 / scale;
        let place = Rect::from_xywh(place.x(), place.y(), length(wide), length(high))?;
        let mut layer = shown(place, &paint, name);
        if let Node::Group(group) = node
            && group.blend_mode() != BlendMode::Normal
        {
            layer["blend"] = json!(blend(group.blend_mode()));
        }
        Some(layer)
    }
}

/// The one picture in a group that has nothing else, and how it gets onto the
/// page. What cuts it may not cut anything off a box.
fn only(group: &Group, to: Transform, bounds: Rect) -> Option<(&Image, Transform)> {
    let mut cuts = Vec::new();
    if let Some(clip) = group.clip_path() {
        shape::all(clip.root(), to.pre_concat(clip.transform()), &mut cuts)?;
    }
    let is_whole = |cut: &Json| shape::plain_box(cut).is_some_and(|cut| reaches(cut, bounds));
    let is_plain = cuts.iter().all(is_whole)
        && cuts.len() < 2
        && group.opacity().get() >= 1.0
        && group.mask().is_none()
        && group.filters().is_empty()
        && group.blend_mode() == BlendMode::Normal;
    match group.children() {
        [Node::Group(inner)] if is_plain => only(inner, to.pre_concat(inner.transform()), bounds),
        [Node::Image(image)] if is_plain && image.is_visible() => Some((image, to)),
        _ => None,
    }
}

/// Whether something is under all of a box, but for a hundredth of it.
fn reaches(under: Rect, bounds: Rect) -> bool {
    let off = 0.01 * bounds.width().min(bounds.height());
    under.left() <= bounds.left() + off
        && under.top() <= bounds.top() + off
        && under.right() >= bounds.right() - off
        && under.bottom() >= bounds.bottom() - off
}

/// A rectangle that shows a picture.
fn shown(place: Rect, paint: &Json, name: Option<String>) -> Json {
    let mut layer = json!({
        "type": "rect",
        "x": number(place.x()),
        "y": number(place.y()),
        "w": number(place.width()),
        "h": number(place.height()),
        "fill": paint,
    });
    if let Some(name) = name {
        layer["name"] = json!(name);
    }
    layer
}
