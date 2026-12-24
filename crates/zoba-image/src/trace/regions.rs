//
//  Zoba
//  regions.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Says which colour each pixel belongs to, and which pixels belong together.
//!
//! The pixels along an edge are blends of the colours on both sides. Taken
//! by themselves they look like a third colour, which would give every shape
//! a thin rim. So the pixels that aren't blends come first, and the others
//! are explained by the colours around them.

use std::collections::{BTreeMap, BTreeSet};

use rayon::prelude::*;

use super::{curves::Point, palette::nearest, tone::Tone};

/// The colour of what is outside the picture.
pub(super) const NONE: u16 = u16::MAX;
/// The region of what is outside the picture.
pub(super) const OUTSIDE: u32 = u32::MAX;

/// How different two pixels on both sides of another have to be for it to be
/// on an edge.
const EDGE: f32 = 0.06;

/// How many pixels around a blend are looked at for what it is made of.
const AROUND: usize = 3;

/// Pixels of one colour that touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Region {
    /// Which colour it has.
    pub(super) color: u16,
    /// How many pixels.
    pub(super) size: usize,
}

/// How the four pixels around a corner join across it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Joins {
    /// Not at all.
    No,
    /// The top left one with the bottom right one.
    Down,
    /// The bottom left one with the top right one.
    Up,
}

/// A picture as regions of a few colours, with a frame of one pixel of
/// nothing around it.
pub(super) struct Regions {
    /// How many pixels across, with the frame.
    pub(super) wide: usize,
    /// How many pixels down, with the frame.
    pub(super) high: usize,
    /// What each pixel looks like.
    pub(super) tones: Vec<Tone>,
    /// Which colour each pixel has.
    pub(super) colors: Vec<u16>,
    /// Which region each pixel is in.
    pub(super) of: Vec<u32>,
    pub(super) all: Vec<Region>,
    pub(super) palette: Vec<Tone>,
}

/// Which pixels aren't on the way from one colour to another.
pub(super) fn still(tones: &[Tone], width: usize) -> Vec<bool> {
    let height = tones.len() / width;
    let mut all = vec![true; tones.len()];
    all.par_chunks_mut(width).enumerate().for_each(|(y, row)| {
        for (x, is_still) in row.iter_mut().enumerate() {
            let here = tones[y * width + x];
            let (left, right) = (x.saturating_sub(1), (x + 1).min(width - 1));
            let (above, below) = (y.saturating_sub(1), (y + 1).min(height - 1));
            let sides = [
                ((left, y), (right, y)),
                ((x, above), (x, below)),
                ((left, above), (right, below)),
                ((left, below), (right, above)),
            ];
            *is_still = sides.iter().all(|&((ax, ay), (bx, by))| {
                let (from, to) = (tones[ay * width + ax], tones[by * width + bx]);
                from.apart(to) <= EDGE * EDGE || !(0.08..0.92).contains(&here.between(from, to))
            });
        }
    });
    all
}

impl Regions {
    /// Sorts the pixels of a picture into regions. Those with fewer pixels
    /// than `least` go to a neighbour.
    pub(super) fn of(
        tones: &[Tone],
        width: usize,
        still: &[bool],
        palette: Vec<Tone>,
        least: usize,
    ) -> Self {
        let sure = sure(tones, still, &palette);
        let colors = all(tones, width, &sure, &palette);
        let (wide, high) = (width + 2, tones.len() / width + 2);
        let mut framed = Self {
            wide,
            high,
            tones: vec![Tone::default(); wide * high],
            colors: vec![NONE; wide * high],
            of: Vec::new(),
            all: Vec::new(),
            palette,
        };
        for (y, (row, named)) in tones.chunks(width).zip(colors.chunks(width)).enumerate() {
            let start = (y + 1) * wide + 1;
            framed.tones[start..start + width].copy_from_slice(row);
            framed.colors[start..start + width].copy_from_slice(named);
        }
        framed.find();
        for _ in 0..8 {
            if !framed.give_away(least) {
                break;
            }
            framed.find();
        }
        framed
    }

    /// How the four pixels around the corner below and right of one join.
    pub(super) fn joins(&self, top_left: usize) -> Joins {
        let places = [
            top_left,
            top_left + 1,
            top_left + self.wide,
            top_left + self.wide + 1,
        ];
        let [a, b, c, d] = places.map(|place| self.colors[place]);
        let is_down = a == d && a != b && a != c && a != NONE;
        let is_up = b == c && b != a && b != d && b != NONE;
        if !is_down && !is_up {
            return Joins::No;
        }
        let middle = places
            .iter()
            .fold(Tone::default(), |sum, &place| sum.plus(self.tones[place]))
            .times(0.25);
        let near = |color: u16| {
            let tone = self.palette.get(usize::from(color));
            tone.map_or(f32::INFINITY, |tone| tone.apart(middle))
        };
        if is_down && near(a) <= near(b).min(near(c)) {
            Joins::Down
        } else if is_up && near(b) <= near(a).min(near(d)) {
            Joins::Up
        } else {
            Joins::No
        }
    }

    /// The region at a place on the picture. The sides of the picture are
    /// part of it.
    pub(super) fn at(&self, place: Point) -> u32 {
        let step = |value: f64, framed: usize| {
            #[expect(clippy::cast_precision_loss, reason = "the side of a picture")]
            let side = (framed - 2) as f64;
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "it is on the picture"
            )]
            let pixel = value.clamp(0.0, side - 0.5) as usize + 1;
            (-0.01..=side + 0.01).contains(&value).then_some(pixel)
        };
        match (step(place.x, self.wide), step(place.y, self.high)) {
            (Some(x), Some(y)) => self.of[y * self.wide + x],
            _ => OUTSIDE,
        }
    }

    /// The colour that most of the picture's sides have, if most do.
    pub(super) fn ground(&self) -> Option<u16> {
        let (color, share) = self.rim()?;
        (share >= 0.6).then_some(color)
    }

    /// The colour there is the most of along the sides of the picture, and
    /// how much of them have it.
    pub(super) fn rim(&self) -> Option<(u16, f64)> {
        let mut counts: BTreeMap<u16, u32> = BTreeMap::new();
        for pixel in self.sides() {
            *counts.entry(self.colors[pixel]).or_default() += 1;
        }
        let all: u32 = counts.values().sum();
        let most = counts.into_iter().max_by_key(|(_, count)| *count);
        most.map(|(color, count)| (color, f64::from(count) / f64::from(all)))
    }

    /// The regions along the sides of the picture.
    pub(super) fn at_the_rim(&self) -> BTreeSet<u32> {
        self.sides().map(|pixel| self.of[pixel]).collect()
    }

    fn sides(&self) -> impl Iterator<Item = usize> {
        let row = |y: usize| (1..self.wide - 1).map(move |x| y * self.wide + x);
        let column = |x: usize| (1..self.high - 1).map(move |y| y * self.wide + x);
        row(1)
            .chain(row(self.high - 2))
            .chain(column(1))
            .chain(column(self.wide - 2))
    }

    /// Finds which pixels belong together.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a picture has far fewer than four billion pixels"
    )]
    fn find(&mut self) {
        let mut heads: Vec<u32> = (0..self.colors.len() as u32).collect();
        for y in 1..self.high - 1 {
            for x in 1..self.wide - 1 {
                let here = y * self.wide + x;
                for next in [here + 1, here + self.wide] {
                    if self.colors[here] == self.colors[next] {
                        join(&mut heads, here, next);
                    }
                }
                match self.joins(here) {
                    Joins::No => {}
                    Joins::Down => join(&mut heads, here, here + self.wide + 1),
                    Joins::Up => join(&mut heads, here + 1, here + self.wide),
                }
            }
        }
        self.all.clear();
        self.of = vec![OUTSIDE; self.colors.len()];
        let mut names = vec![OUTSIDE; self.colors.len()];
        for here in 0..self.colors.len() {
            let color = self.colors[here];
            if color != NONE {
                let head = head(&mut heads, here);
                if names[head] == OUTSIDE {
                    names[head] = self.all.len() as u32;
                    self.all.push(Region { color, size: 0 });
                }
                self.of[here] = names[head];
                self.all[names[head] as usize].size += 1;
            }
        }
    }

    /// Gives the pixels of the regions that are too small to a neighbour, the
    /// one that looks most like them. Says whether there were any.
    fn give_away(&mut self, least: usize) -> bool {
        let mut small: Vec<(usize, u32)> = (0u32..)
            .zip(&self.all)
            .filter(|(_, region)| region.size < least)
            .map(|(name, region)| (region.size, name))
            .collect();
        if small.is_empty() || small.len() == self.all.len() {
            return false;
        }
        small.sort_unstable();
        let mut pixels: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        for (here, name) in self.of.iter().enumerate() {
            if *name != OUTSIDE && self.all[*name as usize].size < least {
                pixels.entry(*name).or_default().push(here);
            }
        }
        for (_, name) in small {
            let Some(own) = pixels.get(&name) else {
                continue;
            };
            if let Some(color) = self.taker(name, own) {
                for here in own {
                    self.colors[*here] = color;
                }
            }
        }
        true
    }

    /// The colour next to a small region that suits it best.
    fn taker(&self, name: u32, own: &[usize]) -> Option<u16> {
        let mut wants: BTreeMap<u16, f32> = BTreeMap::new();
        for &here in own {
            let around = [here - 1, here + 1, here - self.wide, here + self.wide];
            for next in around {
                let color = self.colors[next];
                if self.of[next] != name && color != NONE {
                    let away = self.tones[here].away(self.palette[usize::from(color)]);
                    *wants.entry(color).or_default() += 1.0 / (0.05 + away);
                }
            }
        }
        let best = wants.into_iter().max_by(|a, b| a.1.total_cmp(&b.1));
        best.map(|(color, _)| color)
    }
}

/// The first pixel of the ones another is joined with.
fn head(heads: &mut [u32], mut here: usize) -> usize {
    while heads[here] as usize != here {
        heads[here] = heads[heads[here] as usize];
        here = heads[here] as usize;
    }
    here
}

fn join(heads: &mut [u32], a: usize, b: usize) {
    let (a, b) = (head(heads, a), head(heads, b));
    if a != b {
        let (first, second) = (a.min(b), a.max(b));
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a picture has far fewer than four billion pixels"
        )]
        let first = first as u32;
        heads[second] = first;
    }
}

/// The colours of the pixels that are surely one of the palette's.
#[expect(clippy::cast_possible_truncation, reason = "a palette is small")]
fn sure(tones: &[Tone], still: &[bool], palette: &[Tone]) -> Vec<u16> {
    let mut colors = vec![NONE; tones.len()];
    colors
        .par_iter_mut()
        .zip(tones.par_iter().zip(still))
        .for_each(|(color, (tone, is_still))| {
            if *is_still
                && let Some(best) = nearest(*tone, palette)
                && palette[best].apart(*tone) < 0.12 * 0.12
            {
                *color = best as u16;
            }
        });
    colors
}

/// The colours of all pixels: what a blend is made of is found around it.
fn all(tones: &[Tone], width: usize, sure: &[u16], palette: &[Tone]) -> Vec<u16> {
    let height = tones.len() / width;
    let mut colors = sure.to_vec();
    colors
        .par_chunks_mut(width)
        .enumerate()
        .for_each(|(y, row)| {
            for (x, color) in row.iter_mut().enumerate() {
                if *color != NONE {
                    continue;
                }
                let mut seen: Vec<(u16, usize)> = Vec::new();
                for ny in y.saturating_sub(AROUND)..(y + AROUND + 1).min(height) {
                    for nx in x.saturating_sub(AROUND)..(x + AROUND + 1).min(width) {
                        let name = sure[ny * width + nx];
                        if name == NONE {
                            continue;
                        }
                        match seen.iter_mut().find(|(other, _)| *other == name) {
                            Some((_, count)) => *count += 1,
                            None => seen.push((name, 1)),
                        }
                    }
                }
                seen.sort_unstable_by_key(|&(name, count)| (usize::MAX - count, name));
                seen.truncate(5);
                *color = explain(tones[y * width + x], &seen, palette);
            }
        });
    colors
}

/// The colour a blend belongs to: that of the side it has more of.
#[expect(clippy::cast_possible_truncation, reason = "a palette is small")]
fn explain(tone: Tone, seen: &[(u16, usize)], palette: &[Tone]) -> u16 {
    let of = |name: u16| palette[usize::from(name)];
    if let Some((name, _)) = seen.iter().find(|(name, _)| of(*name).away(tone) < 0.04) {
        return *name;
    }
    let mut best = nearest(tone, palette).unwrap_or(0) as u16;
    let mut least = f32::INFINITY;
    let mut look = |from: u16, to: u16, handicap: f32| {
        let (a, b) = (of(from), of(to));
        let part = tone.between(a, b);
        let off = a.toward(b, part).away(tone) + handicap * (1.0 - part) + handicap * 0.5;
        if off < least {
            least = off;
            best = if part < 0.5 { from } else { to };
        }
    };
    for (place, &(from, _)) in seen.iter().enumerate() {
        for &(to, _) in &seen[place + 1..] {
            look(from, to, 0.0);
        }
    }
    // Something thinner than a pixel or two has no pixel of its own colour.
    for &(from, _) in seen {
        for to in 0..palette.len() as u16 {
            if to != from && !seen.iter().any(|(name, _)| *name == to) {
                look(from, to, 0.08);
            }
        }
    }
    best
}
