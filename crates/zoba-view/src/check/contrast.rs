//
//  Zoba
//  contrast.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Whether words stand out from what is behind them.
//!
//! What is behind text can be a picture, a gradient or a shader, so it is
//! drawn, without any words, and looked at where each line would be.

use std::sync::Arc;

use skia_safe::{AlphaType, ColorSpace, ColorType, Image, ImageInfo, image::CachingHint};
use zoba_doc::{Fill, FillKind, Node, Rect, Shape};
use zoba_draw::{Artist, Look, Shot};
use zoba_file::Color;

use super::{
    Finding, Problem,
    sight::{Sight, Walk},
};
use crate::Laid;

/// What small letters need, says WCAG.
const SMALL: f64 = 4.5;

/// What big letters need.
const BIG: f64 = 3.0;

/// How big letters are when they count as big, and when bold ones do.
const BIG_FROM: (f32, f32) = (24.0, 18.66);

/// Letters this big can be faint because they are there for how they look.
const DISPLAY: f32 = 64.0;

/// Below this, not even the biggest letters can be made out.
const LOST: f64 = 1.1;

/// In how many places along a line it is looked at.
const PLACES: u8 = 8;

/// The most pixels the longest side of the picture has.
const MOST: f64 = 4_096.0;

/// How far a place may change with a picture that isn't there yet, and still
/// be known.
const SLIGHT: u8 = 6;

pub(super) fn look(
    laid: &Laid,
    walk: &Walk<'_>,
    artist: &mut Artist,
    look: &Look<'_>,
    behind: Color,
    found: &mut Vec<Finding>,
) {
    let is_judged = |sight: &&Sight<'_>| {
        let line = sight.in_place();
        !sight.is_changed && line.w > 1.0 && line.h > 1.0 && sight.way.is_upright()
    };
    let sights: Vec<&Sight<'_>> = walk.sights.iter().filter(is_judged).collect();
    let areas = sights.iter().map(|sight| sight.seen);
    let Some(area) = areas.reduce(|all, one| all.union(&one)) else {
        return;
    };
    let Some(ground) = Ground::draw(laid, artist, look, area.grown(2.0), behind) else {
        return;
    };
    let mut last: Option<(&Node, Problem)> = None;
    let mut keep = |last: &mut Option<(&Node, Problem)>| {
        found.extend(
            last.take()
                .map(|(node, problem)| Finding::new(node, problem)),
        );
    };
    for sight in sights {
        let Some(problem) = judge(sight, &ground) else {
            continue;
        };
        // Of all the lines of a text, only the worst.
        match &last {
            Some((node, known)) if std::ptr::eq(*node, sight.owner) => {
                if ratio(&problem) < ratio(known) {
                    last = Some((sight.owner, problem));
                }
            }
            _ => {
                keep(&mut last);
                last = Some((sight.owner, problem));
            }
        }
    }
    keep(&mut last);
}

const fn ratio(problem: &Problem) -> f64 {
    match problem {
        Problem::Contrast { ratio, .. } => *ratio,
        _ => f64::MAX,
    }
}

fn judge(sight: &Sight<'_>, ground: &Ground) -> Option<Problem> {
    let run = sight.words.runs.get(sight.run)?;
    if !run.text.chars().any(char::is_alphanumeric) {
        return None;
    }
    let style = &run.style;
    let inks: Vec<Color> = style
        .fills
        .iter()
        .rev()
        .find_map(|fill| {
            let solid = sight.opacity * fill.opacity;
            let fade = |color: Color| faded(color, solid);
            match &fill.kind {
                FillKind::Solid(color) => Some(vec![fade(*color)]),
                FillKind::Linear { stops, .. }
                | FillKind::Radial { stops, .. }
                | FillKind::Angular { stops, .. } => {
                    Some(stops.iter().map(|stop| fade(stop.color)).collect())
                }
                _ => None,
            }
        })
        .unwrap_or_default();
    #[expect(clippy::cast_possible_truncation, reason = "scales are small numbers")]
    let size = style.size * sight.way.scale() as f32;
    let is_big = size >= BIG_FROM.0 || size >= BIG_FROM.1 && style.weight >= 700.0;
    let needs = if is_big { BIG } else { SMALL };
    let enough = if size >= DISPLAY { LOST } else { needs };
    let mut worst: Option<(f64, Color, Color)> = None;
    let (mut low, mut seen) = (0, 0);
    let line = sight.in_place();
    let places = (0..PLACES).map(|place| part(&line, place));
    for place in places {
        if sight.over.iter().any(|(over, _)| over.overlaps(&place)) {
            continue;
        }
        // Over a picture that is still to come, nobody can tell.
        let Some(behind) = ground.at(&place) else {
            continue;
        };
        seen += 1;
        // Of a gradient, the colour that stands out most.
        let best = inks
            .iter()
            .map(|ink| {
                let ink = ink.over(behind);
                (ink.contrast(behind), ink, behind)
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))?;
        low += i32::from(best.0 < enough);
        if worst.is_none_or(|worst| best.0 < worst.0) {
            worst = Some(best);
        }
    }
    let (ratio, ink, ground) = worst.filter(|worst| worst.0 < enough)?;
    Some(Problem::Contrast {
        ink,
        ground,
        ratio,
        needs,
        better: better(ink, ground, needs),
        in_places: low < seen,
    })
}

/// One of the places along a line.
fn part(line: &Rect, place: u8) -> Rect {
    let w = line.w / f64::from(PLACES);
    Rect::new(line.x + w * f64::from(place), line.y, w, line.h)
}

/// A colour that lets more through.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "between 0 and 255"
)]
pub(crate) fn faded(color: Color, solid: f32) -> Color {
    color.with_alpha((f32::from(color.a) * solid.clamp(0.0, 1.0)).round() as u8)
}

/// The colour nearest to this one that stands out enough.
fn better(ink: Color, ground: Color, needs: f64) -> Color {
    let away = if Color::WHITE.contrast(ground) > Color::BLACK.contrast(ground) {
        Color::WHITE
    } else {
        Color::BLACK
    };
    // With a little to spare, because colours are rounded.
    let does = |color: &Color| color.contrast(ground) >= needs + 0.02;
    (0..=u8::MAX)
        .map(|part| away.with_alpha(part).over(ink))
        .find(does)
        .unwrap_or(away)
}

/// What is behind the words of a screen.
struct Ground {
    pixels: Vec<u8>,
    /// The same with other colours in the place of pictures that only stand in
    /// for others, when there are such.
    other: Option<Vec<u8>>,
    /// How many pixels a row has, and how many rows there are.
    size: (usize, usize),
    area: Rect,
    scale: f64,
}

impl Ground {
    fn draw(
        laid: &Laid,
        artist: &mut Artist,
        look: &Look<'_>,
        area: Rect,
        behind: Color,
    ) -> Option<Self> {
        let scale = (MOST / area.w.max(area.h)).min(1.0);
        #[expect(clippy::cast_possible_truncation, reason = "at most 1")]
        let shot = Shot {
            area,
            scale: scale as f32,
            background: Some(behind),
        };
        let mut node = laid.node.clone();
        silence(&mut node);
        let mut draw = |node: &Node| {
            let image = artist.image(&shot, &mut |artist, canvas| {
                artist.draw(canvas, node, look);
            });
            read(&image.ok()?)
        };
        let mut other = None;
        if stand_ins(&mut node, Color::WHITE) {
            other = Some(draw(&node)?.0);
            // They aren't stand-ins any more.
            node = laid.node.clone();
            silence(&mut node);
            stand_ins(&mut node, Color::BLACK);
        }
        let (pixels, size) = draw(&node)?;
        Some(Self {
            pixels,
            other,
            size,
            area,
            scale,
        })
    }

    /// The colour a part of the page has, on average. `None` when that depends
    /// on a picture that isn't there yet.
    fn at(&self, part: &Rect) -> Option<Color> {
        let color = self.mean(&self.pixels, part);
        let other = self.other.as_ref().map(|own| self.mean(own, part));
        let is_known = other.is_none_or(|other| {
            let parts = [(color.r, other.r), (color.g, other.g), (color.b, other.b)];
            parts.iter().all(|(one, two)| one.abs_diff(*two) <= SLIGHT)
        });
        is_known.then_some(color)
    }

    fn mean(&self, pixels: &[u8], part: &Rect) -> Color {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_precision_loss,
            clippy::cast_sign_loss,
            reason = "clamped to the picture first, which is never that big"
        )]
        let span = |start: f64, long: f64, size: usize| {
            let most = size as f64 - 1.0;
            let first = (start * self.scale).clamp(0.0, most) as usize;
            // The one it ends in, which isn't the one after it when it ends
            // where that begins.
            let last = ((start + long) * self.scale).ceil() - 1.0;
            first..=(last.clamp(0.0, most) as usize).max(first)
        };
        let across = span(part.x - self.area.x, part.w, self.size.0);
        let down = span(part.y - self.area.y, part.h, self.size.1);
        let mut sums = [0_u64; 3];
        let mut count = 0;
        for y in down {
            for x in across.clone() {
                let at = (y * self.size.0 + x) * 4;
                for (sum, value) in sums.iter_mut().zip(&pixels[at..at + 3]) {
                    *sum += u64::from(*value);
                }
                count += 1;
            }
        }
        let [r, g, b] = sums.map(|sum| u8::try_from(sum / count).unwrap_or(u8::MAX));
        Color::rgb(r, g, b)
    }
}

/// Takes the paint off all words. They keep their places.
fn silence(node: &mut Node) {
    if let Shape::Text(words) = &mut node.shape {
        for run in &mut words.runs {
            Arc::make_mut(&mut run.style).fills = Arc::from([]);
        }
    }
    node.children.iter_mut().for_each(silence);
}

/// Paints one colour wherever a picture only stands in for another. Whether
/// there are any.
fn stand_ins(node: &mut Node, color: Color) -> bool {
    let is_to_come =
        |fill: &Fill| matches!(&fill.kind, FillKind::Image { asset, .. } if asset.wish().is_some());
    let plain = |fills: &mut [Fill]| {
        for fill in fills.iter_mut().filter(|fill| is_to_come(fill)) {
            fill.kind = FillKind::Solid(color);
        }
    };
    let mut are_any = false;
    if node.fills.iter().any(is_to_come) {
        are_any = true;
        plain(Arc::make_mut(&mut node.fills));
    }
    let mut painted = node.borders.iter().flat_map(|border| &border.fills);
    if painted.any(is_to_come) {
        are_any = true;
        for border in Arc::make_mut(&mut node.borders) {
            plain(&mut border.fills);
        }
    }
    for child in &mut node.children {
        are_any |= stand_ins(child, color);
    }
    are_any
}

fn read(image: &Image) -> Option<(Vec<u8>, (usize, usize))> {
    let info = ImageInfo::new(
        image.dimensions(),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        ColorSpace::new_srgb(),
    );
    let mut pixels = vec![0; info.compute_min_byte_size()];
    let row = info.min_row_bytes();
    let is_read = image.read_pixels(&info, &mut pixels, row, (0, 0), CachingHint::Disallow);
    let size = (
        usize::try_from(image.width()).ok()?,
        usize::try_from(image.height()).ok()?,
    );
    is_read.then_some((pixels, size))
}

#[cfg(test)]
#[path = "contrast_tests.rs"]
mod tests;
