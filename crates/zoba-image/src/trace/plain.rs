//
//  Zoba
//  plain.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Cuts drawings out of the plain ground they stand on.

use rayon::prelude::*;

use super::{
    is_flat,
    palette::palette,
    regions::{Regions, still},
    tone::Tone,
};
use crate::pixels::Pixels;

/// How far around a pixel on an edge the colours on both sides are looked
/// for.
const AROUND: usize = 3;

/// A picture on a ground of one colour.
pub(crate) struct Plain {
    regions: Regions,
    still: Vec<bool>,
    /// The colour of the ground.
    ground: u16,
    is_drawing: bool,
}

impl Plain {
    /// Looks whether a picture has a plain ground all around.
    pub(crate) fn of(picture: &Pixels) -> Option<Self> {
        let width = picture.width;
        let colors = picture.data.as_chunks::<4>().0;
        let tones: Vec<Tone> = colors.par_iter().map(|color| Tone::of(*color)).collect();
        if tones.is_empty() {
            return None;
        }
        let still = still(&tones, width);
        let found = palette(&tones, width, &still, 16);
        let is_drawing = is_flat(&tones, &still, &found);
        let regions = Regions::of(&tones, width, &still, found, 3);
        let (ground, share) = regions.rim()?;
        (share > 0.94).then_some(Self {
            regions,
            still,
            ground,
            is_drawing,
        })
    }

    /// Whether the rest has few flat colours too.
    pub(crate) fn is_drawing(&self) -> bool {
        self.is_drawing
    }

    /// The picture without its ground.
    pub(crate) fn cut(&self, picture: &Pixels, holes: Option<bool>) -> Option<Pixels> {
        let regions = &self.regions;
        let has_holes = holes.unwrap_or(regions.palette.len() <= 2);
        let outer = regions.at_the_rim();
        // Which regions are behind what the picture shows.
        let behind: Vec<bool> = (0..)
            .zip(&regions.all)
            .map(|(name, region)| {
                region.color == self.ground && (has_holes || outer.contains(&name))
            })
            .collect();
        let is_behind = |pixel: usize| {
            let region = regions.of[pixel] as usize;
            behind.get(region).copied().unwrap_or(false)
        };
        let mut cut = picture.clone();
        let rows = cut.data.par_chunks_mut(picture.width * 4).enumerate();
        rows.for_each(|(y, row)| {
            for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let here = (y + 1) * regions.wide + x + 1;
                *pixel = self.without(here, (x, y), picture, &is_behind);
            }
        });
        let solid = cut.data.as_chunks::<4>().0.iter();
        let solid = solid.filter(|pixel| pixel[3] > 128).count();
        (solid > 0 && solid < picture.width * picture.height).then_some(cut)
    }

    /// The colour of a pixel without what it has of the ground.
    fn without(
        &self,
        here: usize,
        (x, y): (usize, usize),
        picture: &Pixels,
        is_behind: &impl Fn(usize) -> bool,
    ) -> [u8; 4] {
        let regions = &self.regions;
        let own = picture.at(x, y);
        let is_ground = is_behind(here);
        // What is close by on the other side of an edge, if there is one.
        let (mut has_ground, mut inside, mut count) = (is_ground, Tone::default(), 0.0);
        let mut nearest = None;
        let mut least = usize::MAX;
        for ny in y.saturating_sub(AROUND)..(y + AROUND + 1).min(picture.height) {
            for nx in x.saturating_sub(AROUND)..(x + AROUND + 1).min(picture.width) {
                let pixel = (ny + 1) * regions.wide + nx + 1;
                let apart = nx.abs_diff(x).pow(2) + ny.abs_diff(y).pow(2);
                if is_behind(pixel) {
                    has_ground |= apart <= 5;
                } else {
                    if apart < least {
                        (least, nearest) = (apart, Some(regions.colors[pixel]));
                    }
                    if self.still[ny * picture.width + nx] {
                        inside = inside.plus(regions.tones[pixel]);
                        count += 1.0;
                    }
                }
            }
        }
        let clear = [own[0], own[1], own[2], 0];
        if !has_ground {
            return own;
        }
        let Some(name) = nearest else {
            return clear;
        };
        let ground = regions.palette[usize::from(self.ground)];
        let shown = if count > 0.0 {
            inside.times(1.0 / count)
        } else {
            regions.palette[usize::from(name)]
        };
        let part = regions.tones[here].between(ground, shown);
        // A pixel in the middle of something light isn't a blend.
        let is_whole = self.still[y * picture.width + x] && !is_ground && part < 0.9;
        if part < 0.015 {
            clear
        } else if part > 0.985 || is_whole {
            own
        } else {
            let [red, green, blue, solid] = shown.color();
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a part of a byte"
            )]
            let solid = (f32::from(solid) * part).round() as u8;
            [red, green, blue, solid]
        }
    }
}
