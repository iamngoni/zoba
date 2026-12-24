//
//  Zoba
//  field.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! How far every place in a layer is from its edge.
//!
//! Shaders for glass, bevels and soft shapes start from this. It is a picture:
//! red is the distance to the edge, more than nothing inside, and green and
//! blue point the way it grows. For a box it is worked out for each pixel. Any
//! other shape is drawn once and measured.

use std::{collections::HashMap, sync::Arc};

use skia_safe::{
    AlphaType, ColorType, Data, FilterMode, ImageInfo, Matrix, Paint, Path, RRect, Rect as SkRect,
    RuntimeEffect, SamplingOptions, Shader, TileMode, image::CachingHint, images,
    runtime_effect::RuntimeShaderBuilder, surfaces,
};

use crate::shape::Outline;

/// The longest side of a picture of distances. The edge stays smooth between
/// its pixels, because distances change evenly.
const LONGEST: f32 = 1024.0;

/// How many pixels around the area are measured as well.
const MARGIN: f32 = 2.0;

/// How many pictures are kept. The largest take 16 MB.
const KEPT: usize = 16;

/// The distance from a box whose corners are rounded, each in its own way.
const BOX: &str = "
    uniform float2 size;
    uniform float4 radii;
    float far(float2 at) {
        float2 from = at - size * 0.5;
        float2 side = from.x < 0.0 ? radii.xw : radii.yz;
        float round = from.y < 0.0 ? side.x : side.y;
        float2 out_ = abs(from) - size * 0.5 + round;
        return round - min(max(out_.x, out_.y), 0.0) - length(max(out_, 0.0));
    }
    float4 main(float2 at) {
        // Wide enough that it turns smoothly where two slopes meet.
        float2 step = float2(0.75, 0.0);
        float2 slope = float2(far(at + step.xy) - far(at - step.xy),
                              far(at - step.yx) - far(at + step.yx));
        return float4(far(at), slope / 1.5, 1.0);
    }";

#[derive(PartialEq, Eq, Hash)]
struct Key {
    path: Vec<u8>,
    area: [u32; 4],
}

/// Makes pictures of distances, and keeps them.
#[derive(Default)]
pub(crate) struct Fields {
    boxes: Option<RuntimeEffect>,
    drawn: HashMap<Key, Shader>,
}

impl Fields {
    /// The distances around an outline, over at least `area`.
    pub fn around(&mut self, outline: &Outline, area: SkRect) -> Option<Shader> {
        match outline {
            Outline::Box(shape) if is_even(shape) => self.of_box(shape),
            _ => self.of_path(&outline.path(), area),
        }
    }

    fn of_box(&mut self, shape: &RRect) -> Option<Shader> {
        let effect = match &self.boxes {
            Some(effect) => effect.clone(),
            None => self
                .boxes
                .insert(RuntimeEffect::make_for_shader(BOX, None).ok()?)
                .clone(),
        };
        let mut builder = RuntimeShaderBuilder::new(effect);
        let rect = shape.rect();
        let radii: Vec<_> = shape.radii_ref().iter().map(|radius| radius.x).collect();
        builder
            .set_uniform_float("size", &[rect.width(), rect.height()])
            .ok()?;
        builder.set_uniform_float("radii", &radii).ok()?;
        builder.make_shader(&Matrix::translate((rect.left, rect.top)))
    }

    fn of_path(&mut self, path: &Path, area: SkRect) -> Option<Shader> {
        let key = Key {
            path: path.serialize().as_bytes().to_vec(),
            area: [area.left, area.top, area.right, area.bottom].map(f32::to_bits),
        };
        if let Some(shader) = self.drawn.get(&key) {
            return Some(shader.clone());
        }
        let shader = measured(&area, |canvas| {
            let mut paint = Paint::default();
            paint.set_anti_alias(true);
            canvas.draw_path(path, &paint);
        })?;
        if self.drawn.len() >= KEPT {
            self.drawn.clear();
        }
        self.drawn.insert(key, shader.clone());
        Some(shader)
    }
}

/// Whether each corner is as wide as it is high.
fn is_even(shape: &RRect) -> bool {
    shape
        .radii_ref()
        .iter()
        .all(|radius| (radius.x - radius.y).abs() < 0.01)
}

/// The distances around whatever is drawn.
pub(crate) fn measured(area: &SkRect, draw: impl FnOnce(&skia_safe::Canvas)) -> Option<Shader> {
    if area.is_empty() || !area.is_finite() {
        return None;
    }
    let scale = (LONGEST / area.width().max(area.height())).min(2.0);
    // Something that ends where the area does has its edge there, which can
    // only be seen with some room around it.
    let area = area.with_outset((MARGIN / scale, MARGIN / scale));
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "from 1 to a little over LONGEST"
    )]
    let side = |length: f32| (length * scale).ceil().max(1.0) as usize;
    let (w, h) = (side(area.width()), side(area.height()));
    let size = (i32::try_from(w).ok()?, i32::try_from(h).ok()?);
    let info = ImageInfo::new(size, ColorType::Alpha8, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None)?;
    let canvas = surface.canvas();
    canvas.scale((scale, scale));
    canvas.translate((-area.left, -area.top));
    draw(canvas);
    let mut cover = vec![0; w * h];
    let image = surface.image_snapshot();
    if !image.read_pixels(&info, &mut cover, w, (0, 0), CachingHint::Disallow) {
        return None;
    }
    let cover = Cover {
        pixels: &cover,
        w,
        h,
    };
    let mut field = cover.distances();
    soften(&mut field, w);
    let pixels: Vec<u8> = field
        .into_iter()
        .flat_map(|[far, right, up]| [far / scale, right, up, 1.0])
        .flat_map(f32::to_ne_bytes)
        .collect();
    let info = ImageInfo::new(size, ColorType::RGBAF32, AlphaType::Unpremul, None);
    let data = Data::new_with_owner(Arc::<[u8]>::from(pixels));
    let image = images::raster_from_data(&info, data, info.min_row_bytes())?;
    let mut place = Matrix::translate((area.left, area.top));
    place.pre_scale((1.0 / scale, 1.0 / scale), None);
    image.to_raw_shader(
        (TileMode::Clamp, TileMode::Clamp),
        SamplingOptions::from(FilterMode::Linear),
        &place,
    )
}

/// Takes the jumps out of the directions. Where two slopes meet they turn over
/// a few pixels, and along a curve they don't step from one place to the next.
fn soften(field: &mut [[f32; 3]], w: usize) {
    const PARTS: [f32; 5] = [0.0625, 0.25, 0.375, 0.25, 0.0625];
    let last = (field.len() / w).saturating_sub(1);
    let beside = |at: usize, part: usize, last: usize| (at + part).saturating_sub(2).min(last);
    let mut across = vec![[0.0; 2]; field.len()];
    for (row, sums) in field.chunks_exact(w).zip(across.chunks_exact_mut(w)) {
        for (x, sum) in sums.iter_mut().enumerate() {
            for (n, part) in PARTS.iter().enumerate() {
                let [_, right, up] = row[beside(x, n, w - 1)];
                *sum = [sum[0] + right * part, sum[1] + up * part];
            }
        }
    }
    for (y, row) in field.chunks_exact_mut(w).enumerate() {
        for one in row.iter_mut() {
            *one = [one[0], 0.0, 0.0];
        }
        for (n, part) in PARTS.iter().enumerate() {
            let from = beside(y, n, last) * w;
            for (one, sum) in row.iter_mut().zip(&across[from..from + w]) {
                *one = [one[0], one[1] + sum[0] * part, one[2] + sum[1] * part];
            }
        }
    }
}

/// How much of each pixel a shape covers.
struct Cover<'a> {
    pixels: &'a [u8],
    w: usize,
    h: usize,
}

/// A place on the edge of a shape, and which way is in.
#[derive(Clone, Copy)]
struct Place {
    x: f32,
    y: f32,
    in_x: f32,
    in_y: f32,
}

/// No place at all.
const NOWHERE: u32 = u32::MAX;

#[expect(
    clippy::cast_precision_loss,
    reason = "places in a picture of at most LONGEST"
)]
impl Cover<'_> {
    fn at(&self, x: usize, y: usize) -> f32 {
        f32::from(self.pixels[y.min(self.h - 1) * self.w + x.min(self.w - 1)]) / 255.0
    }

    /// For each pixel, how far it is from the edge, and which way that grows:
    /// right and up.
    fn distances(&self) -> Vec<[f32; 3]> {
        let (places, mut nearest) = self.edge();
        let places = self.steadied(&places, &nearest);
        self.spread(&places, &mut nearest);
        let most = (self.w + self.h) as f32;
        (0..self.w * self.h)
            .map(|at| {
                let is_inside = self.pixels[at] >= 128;
                let side = if is_inside { 1.0 } else { -1.0 };
                let Some(place) = places.get(nearest[at] as usize) else {
                    return [most * side, 0.0, 0.0];
                };
                let (x, y) = (
                    (at % self.w) as f32 - place.x,
                    (at / self.w) as f32 - place.y,
                );
                // The edge goes on a little to both sides of the place, so
                // the way to it turns smoothly from one place to the next.
                let along = (y * place.in_x - x * place.in_y).clamp(-0.7, 0.7);
                let (x, y) = (x + along * place.in_y, y - along * place.in_x);
                let far = x.hypot(y);
                if far < 0.4 {
                    return [far * side, place.in_x, -place.in_y];
                }
                [far * side, x / far * side, -y / far * side]
            })
            .collect()
    }

    /// The places where the edge goes through pixels, and which of them each
    /// pixel is on. How much of a pixel is covered says where in it the edge
    /// is. (Gustavson and Strand, "Anti-aliased Euclidean distance transform".)
    fn edge(&self) -> (Vec<Place>, Vec<u32>) {
        let mut places = Vec::new();
        let mut nearest = vec![NOWHERE; self.w * self.h];
        for y in 0..self.h {
            for x in 0..self.w {
                let (left, up) = (x.saturating_sub(1), y.saturating_sub(1));
                let (right, down) = (x + 1, y + 1);
                let here = self.at(x, y);
                let is_whole = here <= 0.0 || here >= 1.0;
                let sides = [(left, y), (right, y), (x, up), (x, down)];
                let is_edge = sides
                    .iter()
                    .any(|(x, y)| (self.at(*x, *y) - here).abs() >= 0.99);
                if is_whole && !is_edge {
                    continue;
                }
                let grows_x = self.at(right, up) + 2.0 * self.at(right, y) + self.at(right, down)
                    - self.at(left, up)
                    - 2.0 * self.at(left, y)
                    - self.at(left, down);
                let grows_y = self.at(left, down) + 2.0 * self.at(x, down) + self.at(right, down)
                    - self.at(left, up)
                    - 2.0 * self.at(x, up)
                    - self.at(right, up);
                let steep = grows_x.hypot(grows_y);
                if steep < 1e-3 {
                    continue;
                }
                let (in_x, in_y) = (grows_x / steep, grows_y / steep);
                let away = offset(in_x.abs(), in_y.abs(), here);
                nearest[y * self.w + x] = u32::try_from(places.len()).unwrap_or(NOWHERE);
                places.push(Place {
                    x: x as f32 + in_x * away,
                    y: y as f32 + in_y * away,
                    in_x,
                    in_y,
                });
            }
        }
        (places, nearest)
    }

    /// Which way is in, seen over a few pixels of the edge rather than one, as
    /// how much of a pixel is covered only says it roughly. What goes round a
    /// corner doesn't count.
    fn steadied(&self, places: &[Place], nearest: &[u32]) -> Vec<Place> {
        let mut steady = places.to_vec();
        for (at, place) in nearest.iter().enumerate() {
            let Some(own) = places.get(*place as usize) else {
                continue;
            };
            let (x, y) = (at % self.w, at / self.w);
            let mut sum = (0.0, 0.0);
            for y in y.saturating_sub(2)..(y + 3).min(self.h) {
                for x in x.saturating_sub(2)..(x + 3).min(self.w) {
                    let Some(other) = places.get(nearest[y * self.w + x] as usize) else {
                        continue;
                    };
                    if own.in_x * other.in_x + own.in_y * other.in_y > 0.9 {
                        sum = (sum.0 + other.in_x, sum.1 + other.in_y);
                    }
                }
            }
            let long = sum.0.hypot(sum.1);
            let steady = &mut steady[*place as usize];
            (steady.in_x, steady.in_y) = (sum.0 / long, sum.1 / long);
        }
        steady
    }

    /// Finds the nearest place for every pixel, by asking those beside it.
    fn spread(&self, places: &[Place], nearest: &mut [u32]) {
        let (w, h) = (self.w, self.h);
        let far = |place: u32, x: usize, y: usize| match places.get(place as usize) {
            Some(place) => {
                let (x, y) = (x as f32 - place.x, y as f32 - place.y);
                x * x + y * y
            }
            None => f32::INFINITY,
        };
        let mut ask = |x: usize, y: usize, right: isize, down: isize| {
            let (Some(from_x), Some(from_y)) =
                (x.checked_add_signed(right), y.checked_add_signed(down))
            else {
                return;
            };
            if from_x >= w || from_y >= h {
                return;
            }
            let theirs = nearest[from_y * w + from_x];
            if far(theirs, x, y) < far(nearest[y * w + x], x, y) {
                nearest[y * w + x] = theirs;
            }
        };
        for y in 0..h {
            for x in 0..w {
                for (right, down) in [(-1, 0), (-1, -1), (0, -1), (1, -1)] {
                    ask(x, y, right, down);
                }
            }
            for x in (0..w).rev() {
                ask(x, y, 1, 0);
            }
        }
        for y in (0..h).rev() {
            for x in (0..w).rev() {
                for (right, down) in [(1, 0), (1, 1), (0, 1), (-1, 1)] {
                    ask(x, y, right, down);
                }
            }
            for x in 0..w {
                ask(x, y, -1, 0);
            }
        }
    }
}

/// How far the edge is from the middle of a pixel, going in, when it is
/// covered this much. The edge is straight and faces `x`, `y`.
fn offset(x: f32, y: f32, cover: f32) -> f32 {
    let (long, short) = (x.max(y), x.min(y));
    let corner = 0.5 * short / long;
    if cover < corner {
        long.midpoint(short) - (2.0 * long * short * cover).sqrt()
    } else if cover <= 1.0 - corner {
        (0.5 - cover) * long
    } else {
        (2.0 * long * short * (1.0 - cover)).sqrt() - long.midpoint(short)
    }
}

#[cfg(test)]
#[path = "field_tests.rs"]
mod tests;
