//
//  Zoba
//  trace.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns pictures into shapes.
//!
//! Flat drawings come out as a person would draw them: a few colours, edges
//! where the picture has them to a fraction of a pixel, sharp corners,
//! straight lines and round circles, and each shape whole under the ones that
//! cover it. Photos come out as posters.

mod curves;
mod fit;
mod palette;
mod plain;
mod regions;
mod rings;
mod stack;
mod tone;

use std::fmt::Write as _;

use curves::{Outline, Piece, Point};
use palette::palette;
pub(crate) use plain::Plain;
use rayon::prelude::*;
use regions::{Regions, still};
use rings::rings;
use stack::Stack;
use tone::Tone;

use crate::pixels::Pixels;

/// How finely a picture is traced.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Care {
    /// The most colours, or as many as it takes.
    pub colors: Option<usize>,
    /// Leaves out what the picture stands on, so that one can see through.
    pub without_ground: bool,
}

/// A picture as shapes, from the bottom to the top.
#[derive(Clone, Debug, PartialEq)]
pub struct Traced {
    /// How wide the picture was, in pixels.
    pub width: usize,
    /// How high it was.
    pub height: usize,
    /// The shapes, each in one colour.
    pub shapes: Vec<Shape>,
    /// The colour the picture stands on, if it has one.
    pub ground: Option<[u8; 4]>,
}

/// Outlines filled with one colour.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    /// Red, green, blue and how solid it is.
    pub color: [u8; 4],
    outlines: Vec<Outline>,
}

/// Turns a picture into shapes.
#[must_use]
pub fn trace(picture: &Pixels, care: Care) -> Traced {
    let width = picture.width;
    let colors = picture.data.as_chunks::<4>().0;
    let mut tones: Vec<Tone> = colors.par_iter().map(|color| Tone::of(*color)).collect();
    let mut traced = Traced {
        width,
        height: picture.height,
        shapes: Vec::new(),
        ground: None,
    };
    if tones.is_empty() {
        return traced;
    }
    let mut calm = still(&tones, width);
    let mut found = palette(&tones, width, &calm, care.colors.unwrap_or(16));
    let is_photo = !is_flat(&tones, &calm, &found);
    if is_photo {
        tones = soften(&soften(&tones, width), width);
        calm = still(&tones, width);
        found = palette(&tones, width, &calm, care.colors.unwrap_or(24));
    }
    if found.is_empty() {
        return traced;
    }
    let longest = picture.width.max(picture.height);
    let spot = longest / if is_photo { 200 } else { 400 };
    let regions = Regions::of(&tones, width, &calm, found, (spot * spot).max(3));
    let rings = rings(&regions);
    let ground = regions.ground();
    let clear = (0u16..)
        .zip(&regions.palette)
        .find(|(_, tone)| tone.is_clear())
        .map(|(name, _)| name);
    // Unless one can see through, it all lies on a sheet of the colour that
    // goes round the most.
    let sheet = if clear.is_none() && !care.without_ground {
        let widest = rings.iter().max_by(|a, b| a.area.total_cmp(&b.area));
        widest.map(|ring| regions.all[ring.region as usize].color)
    } else {
        None
    };
    let behind = sheet.or(clear).or(ground);
    let stack = Stack::of(&regions, &rings, behind);
    let within = if is_photo { 1.1 } else { 0.2 };
    let color = |name: u16| regions.palette[usize::from(name)].color();
    traced.ground = ground.map(color);
    let shapes = stack
        .drawn
        .par_iter()
        .enumerate()
        .map(|(place, drawn)| Shape {
            color: color(drawn.color),
            outlines: drawn
                .rings
                .iter()
                .filter_map(|ring| stack.outline(place, &rings[*ring], &regions, within))
                .collect(),
        })
        .filter(|shape| !shape.outlines.is_empty());
    traced.shapes = sheet
        .map(|name| Shape {
            color: color(name),
            outlines: vec![Outline::sheet(picture.width, picture.height)],
        })
        .into_par_iter()
        .chain(shapes)
        .collect();
    traced
}

/// Whether a picture is made of flat colours, as drawings are.
fn is_flat(tones: &[Tone], calm: &[bool], palette: &[Tone]) -> bool {
    let close = |tone: &Tone| palette.iter().any(|color| color.away(*tone) < 0.045);
    let (flat, all) = tones
        .par_iter()
        .zip(calm)
        .filter(|(_, is_calm)| **is_calm)
        .map(|(tone, _)| (usize::from(close(tone)), 1))
        .reduce(|| (0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    flat * 100 >= all * 92 && all * 2 > tones.len()
}

/// Smooths a photo but for its edges.
fn soften(tones: &[Tone], width: usize) -> Vec<Tone> {
    let height = tones.len() / width;
    let mut soft = vec![Tone::default(); tones.len()];
    soft.par_chunks_mut(width).enumerate().for_each(|(y, row)| {
        for (x, tone) in row.iter_mut().enumerate() {
            let here = tones[y * width + x];
            let (mut sum, mut whole) = (Tone::default(), 0.0);
            for ny in y.saturating_sub(2)..(y + 3).min(height) {
                for nx in x.saturating_sub(2)..(x + 3).min(width) {
                    let other = tones[ny * width + nx];
                    // The more it differs, the less it counts.
                    let weight = 1.0 / (1.0 + (other.apart(here) * 300.0).powi(2));
                    sum = sum.plus(other.times(weight));
                    whole += weight;
                }
            }
            *tone = sum.times(1.0 / whole);
        }
    });
    soft
}

impl Shape {
    /// The outlines as SVG writes them, at some scale and from some place.
    #[must_use]
    pub fn path(&self, scale: f64, (left, top): (f64, f64)) -> String {
        let mut data = String::new();
        let mut put = |word: char, points: &[Point]| {
            data.push(word);
            for (place, point) in points.iter().enumerate() {
                for (part, value) in [(point.x - left) * scale, (point.y - top) * scale]
                    .into_iter()
                    .enumerate()
                {
                    let value = (value * 100.0).round() / 100.0 + 0.0;
                    if (place, part) != (0, 0) && value >= 0.0 {
                        data.push(' ');
                    }
                    let _ = write!(data, "{value}");
                }
            }
        };
        for outline in &self.outlines {
            put('M', &[outline.start]);
            for piece in &outline.pieces {
                match piece {
                    Piece::Line(to) => put('L', &[*to]),
                    Piece::Curve(a, b, to) => put('C', &[*a, *b, *to]),
                }
            }
            put('Z', &[]);
        }
        data
    }

    /// How many points its outlines have.
    #[must_use]
    pub fn points(&self) -> usize {
        self.outlines.iter().map(|line| line.pieces.len()).sum()
    }
}

impl Traced {
    /// Without the empty room around its shapes. `None` when there are none.
    #[must_use]
    pub fn trimmed(&self) -> Option<Self> {
        let outlines = self.shapes.iter().flat_map(|shape| &shape.outlines);
        let bounds = outlines.map(Outline::bounds).reduce(|(a, b), (c, d)| {
            let least = Point::new(a.x.min(c.x), a.y.min(c.y));
            (least, Point::new(b.x.max(d.x), b.y.max(d.y)))
        });
        let (least, most) = bounds?;
        let away = least * -1.0;
        let shapes = self.shapes.iter().map(|shape| Shape {
            color: shape.color,
            outlines: shape.outlines.iter().map(|own| own.moved(away)).collect(),
        });
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a part of a picture"
        )]
        let side = |length: f64| (length - 0.3).ceil().max(1.0) as usize;
        Some(Self {
            width: side(most.x - least.x),
            height: side(most.y - least.y),
            shapes: shapes.collect(),
            ground: self.ground,
        })
    }

    /// The same with its colours taken from `colors`, as far as it has close
    /// ones. Whoever paints with a colour never gets it quite right.
    #[must_use]
    pub fn dyed(mut self, colors: &[[u8; 4]]) -> Self {
        const CLOSE: f32 = 0.11;
        let tones: Vec<Tone> = colors.iter().map(|color| Tone::of(*color)).collect();
        for shape in &mut self.shapes {
            let own = Tone::of(shape.color);
            let near = tones.iter().zip(colors);
            let near = near.map(|(tone, color)| (own.away(*tone), color));
            let near = near.min_by(|one, other| one.0.total_cmp(&other.0));
            if let Some((_, color)) = near.filter(|(away, _)| *away < CLOSE) {
                shape.color = *color;
            }
        }
        self
    }

    /// What is in each cell of a sheet with so many of them across and down,
    /// without the room around it. The cells go from left to right and from
    /// top to bottom. Lines between them belong to none.
    #[must_use]
    pub fn cells(&self, across: usize, down: usize) -> Vec<Option<Self>> {
        #[expect(clippy::cast_precision_loss, reason = "the sides of a picture")]
        let cell = Point::new(
            self.width as f64 / across.max(1) as f64,
            self.height as f64 / down.max(1) as f64,
        );
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a number of cells"
        )]
        let place = |at: f64, cell: f64, count: usize| {
            ((at / cell).max(0.0) as usize).min(count.saturating_sub(1))
        };
        let mut cells = vec![Vec::new(); across * down];
        for shape in &self.shapes {
            let mut parts = vec![Vec::new(); across * down];
            for outline in &shape.outlines {
                let (least, most) = outline.bounds();
                let size = most - least;
                let is_between = size.x > cell.x * 1.5 || size.y > cell.y * 1.5;
                let middle = least.toward(most, 0.5);
                let column = place(middle.x, cell.x, across);
                let row = place(middle.y, cell.y, down);
                if let Some(part) = parts.get_mut(row * across + column)
                    && !is_between
                {
                    part.push(outline.clone());
                }
            }
            for (cell, outlines) in cells.iter_mut().zip(parts) {
                if !outlines.is_empty() {
                    cell.push(Shape {
                        color: shape.color,
                        outlines,
                    });
                }
            }
        }
        let cells = cells.into_iter().map(|shapes| {
            let own = Self {
                shapes,
                ..self.clone()
            };
            own.trimmed()
        });
        cells.collect()
    }

    /// The shapes as an SVG file.
    #[must_use]
    pub fn svg(&self) -> String {
        let (width, height) = (self.width, self.height);
        let mut svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" \
             viewBox=\"0 0 {width} {height}\">"
        );
        for shape in &self.shapes {
            let [red, green, blue, solid] = shape.color;
            let _ = write!(svg, "<path fill=\"#{red:02x}{green:02x}{blue:02x}\"");
            if solid < 255 {
                let _ = write!(svg, " fill-opacity=\"{:.2}\"", f32::from(solid) / 255.0);
            }
            let _ = write!(svg, " d=\"{}\"/>", shape.path(1.0, (0.0, 0.0)));
        }
        svg.push_str("</svg>");
        svg
    }
}

#[cfg(test)]
#[path = "trace_tests.rs"]
mod tests;
