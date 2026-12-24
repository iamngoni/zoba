//
//  Zoba
//  palette.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Finds the few colours a picture is made of.

use std::cmp::Ordering;

use rayon::prelude::*;

use super::tone::Tone;

/// Two colours closer than this are one colour with some noise.
const SAME: f32 = 0.065;

/// How many colours there are to start with, before those that are alike or
/// hardly there are joined.
const FIRST: usize = 160;

/// How much of the picture has to look different for a colour to be worth
/// having: about fifty pixels of a million and a half that are nothing like
/// the rest.
const WORTH: f32 = 3.0e-6;

/// How far a colour of a thin line has to be from every blend of the others.
const THIN: f32 = 0.12;

/// Colours that are nearly the same, how many pixels have them, and their sum.
#[derive(Clone, Copy, Default)]
struct Heap {
    count: f32,
    sum: Tone,
}

impl Heap {
    fn mean(self) -> Tone {
        self.sum.times(1.0 / self.count.max(1.0))
    }

    fn take(&mut self, other: Self) {
        self.count += other.count;
        self.sum = self.sum.plus(other.sum);
    }

    /// How much worse the picture gets when two become one.
    fn cost(self, other: Self) -> f32 {
        self.count * other.count / (self.count + other.count) * self.mean().apart(other.mean())
    }
}

/// The colours of a picture, those with the most pixels first.
///
/// Pixels along edges are blends of the colours on both sides, so only the
/// `still` ones count. Of those, the ones in the middle of a colour come
/// first. Thin lines have none, and may only be half as dark as they should
/// be, so the farthest of theirs is taken.
pub(super) fn palette(tones: &[Tone], width: usize, still: &[bool], most: usize) -> Vec<Tone> {
    let solid = solid(tones, width, still);
    let mut colors = main(tones, &solid, most);
    if colors.is_empty() {
        // Too small, or nothing but noise.
        colors = main(tones, still, most);
    }
    if colors.is_empty() {
        colors = main(tones, &vec![true; tones.len()], most);
    }
    #[expect(clippy::cast_precision_loss, reason = "pictures have far fewer pixels")]
    let worth = (WORTH * tones.len() as f32).max(1.0);
    let thin: Vec<bool> = still.iter().zip(&solid).map(|(a, b)| *a && !b).collect();
    let mut thin = heaps(tones, &thin);
    thin.retain(|heap| heap.count >= 2.0);
    while colors.len() < most.max(1) {
        thin.retain(|heap| off(heap.mean(), &colors) > THIN);
        if thin.iter().map(|heap| heap.count).sum::<f32>() < worth * 8.0 {
            break;
        }
        let far = |heap: &Heap| off(heap.mean(), &colors);
        let Some(next) = thin.iter().max_by(|a, b| far(a).total_cmp(&far(b))) else {
            break;
        };
        colors.push(next.mean());
    }
    colors
}

/// How far a colour is from every blend of two others.
fn off(tone: Tone, colors: &[Tone]) -> f32 {
    let mut least = f32::INFINITY;
    for (place, a) in colors.iter().enumerate() {
        for b in &colors[place..] {
            least = least.min(a.toward(*b, tone.between(*a, *b)).apart(tone));
        }
    }
    least.sqrt()
}

/// Which pixels are inside of a colour: all around them look the same.
fn solid(tones: &[Tone], width: usize, still: &[bool]) -> Vec<bool> {
    let height = tones.len() / width;
    let mut all = vec![false; tones.len()];
    all.par_chunks_mut(width).enumerate().for_each(|(y, row)| {
        for (x, is_solid) in row.iter_mut().enumerate() {
            let here = tones[y * width + x];
            let rows = y.saturating_sub(1)..(y + 2).min(height);
            *is_solid = still[y * width + x]
                && rows.clone().all(|ny| {
                    let row = ny * width;
                    let near = &tones[row + x.saturating_sub(1)..row + (x + 2).min(width)];
                    near.iter().all(|tone| tone.apart(here) < SAME * SAME)
                });
        }
    });
    all
}

/// The colours that some pixels have, those with the most first.
fn main(tones: &[Tone], still: &[bool], most: usize) -> Vec<Tone> {
    let heaps = heaps(tones, still);
    let mut found = gather(&heaps);
    #[expect(clippy::cast_precision_loss, reason = "pictures have far fewer pixels")]
    let worth = WORTH * tones.len() as f32;
    // First those that look the same, which are noise and the bright rims
    // that sharpening leaves, then those that are hardly there.
    let alike = |a: Heap, b: Heap| a.mean().away(b.mean());
    while let Some((apart, a, b)) = closest(&found, alike)
        && apart < SAME
    {
        let gone = found.swap_remove(b);
        found[a].take(gone);
    }
    while let Some((cost, a, b)) = closest(&found, Heap::cost)
        && (cost < worth || found.len() > most.max(1))
    {
        let gone = found.swap_remove(b);
        found[a].take(gone);
    }
    found.sort_by(|a, b| b.count.partial_cmp(&a.count).unwrap_or(Ordering::Equal));
    found.into_iter().map(Heap::mean).collect()
}

/// The two that are the closest by some measure, the first of them before the
/// second.
fn closest(found: &[Heap], measure: impl Fn(Heap, Heap) -> f32) -> Option<(f32, usize, usize)> {
    let mut best: Option<(f32, usize, usize)> = None;
    for (b, second) in found.iter().enumerate() {
        for (a, first) in found[..b].iter().enumerate() {
            let apart = measure(*first, *second);
            if best.is_none_or(|(least, ..)| apart < least) {
                best = Some((apart, a, b));
            }
        }
    }
    best
}

/// Pixels in heaps of nearly the same colour, the largest first.
fn heaps(tones: &[Tone], still: &[bool]) -> Vec<Heap> {
    let mut all = vec![Heap::default(); 1 << 17];
    for (tone, is_still) in tones.iter().zip(still) {
        if *is_still {
            let [red, green, blue, solid] = tone.0;
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "the parts of a colour are from 0 to 1"
            )]
            let step = |value: f32, steps: f32| (value * steps) as usize;
            let place = step(solid, 3.0) << 15
                | step(red, 65.0) << 10
                | step(green, 46.0) << 5
                | step(blue, 53.0);
            all[place].take(Heap {
                count: 1.0,
                sum: *tone,
            });
        }
    }
    all.retain(|heap| heap.count > 0.0);
    all.sort_by(|a, b| b.count.partial_cmp(&a.count).unwrap_or(Ordering::Equal));
    all
}

/// Gathers heaps around the colours that are there the most.
fn gather(heaps: &[Heap]) -> Vec<Heap> {
    let mut centers: Vec<Tone> = Vec::new();
    for heap in heaps {
        let here = heap.mean();
        if centers.len() < FIRST && centers.iter().all(|center| center.away(here) >= SAME / 2.0) {
            centers.push(here);
        }
    }
    let mut found = Vec::new();
    for _ in 0..4 {
        found = vec![Heap::default(); centers.len()];
        for heap in heaps {
            if let Some(place) = nearest(heap.mean(), &centers) {
                found[place].take(*heap);
            }
        }
        found.retain(|heap| heap.count > 0.0);
        centers = found.iter().map(|heap| heap.mean()).collect();
    }
    found
}

/// Which of some colours is the closest.
pub(super) fn nearest(tone: Tone, colors: &[Tone]) -> Option<usize> {
    let mut best = None;
    let mut least = f32::INFINITY;
    for (place, color) in colors.iter().enumerate() {
        let apart = tone.apart(*color);
        if apart < least {
            least = apart;
            best = Some(place);
        }
    }
    best
}
