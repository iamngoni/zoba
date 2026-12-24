//
//  Zoba
//  brew.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Making one paint out of another: a gradient out of a colour, a mesh out of
//! a gradient, and a mesh with more points out of one with fewer.

use zoba_doc::FillKind;
use zoba_draw::{Net, Place};
use zoba_file::{AssetId, Bind, Color, Fit, MeshPoint, PaintKind, Point, Real, Stop};
use zoba_hand::{color_along, mixed};

use super::Sort;
use crate::tint::kin;

/// How close to a colour of a gradient a place counts as that colour's.
const CLOSE: f64 = 0.01;

/// A colour for what had none.
const FIRST: Color = Color::rgb(0x8F, 0xA8, 0xC8);

/// The middle of a side.
pub(super) const HALF: f64 = 0.5;

pub(super) fn real(value: f64) -> Real {
    Real::fraction(value).unwrap_or(Real::ZERO)
}

fn point((x, y): Place) -> Point {
    [real(x), real(y)]
}

/// How far along their line the colours of a gradient are.
pub(super) fn places(fill: &FillKind) -> Vec<f64> {
    match fill {
        FillKind::Linear { stops, .. }
        | FillKind::Radial { stops, .. }
        | FillKind::Angular { stops, .. } => stops.iter().map(|stop| f64::from(stop.at)).collect(),
        _ => Vec::new(),
    }
}

pub(super) fn colors(fill: &FillKind) -> Vec<Color> {
    match fill {
        FillKind::Solid(color) => vec![*color],
        FillKind::Linear { stops, .. }
        | FillKind::Radial { stops, .. }
        | FillKind::Angular { stops, .. } => stops.iter().map(|stop| stop.color).collect(),
        FillKind::Mesh { colors, .. } => colors.clone(),
        _ => Vec::new(),
    }
}

pub(super) const fn stops(kind: &PaintKind) -> Option<&Vec<Stop>> {
    match kind {
        PaintKind::Linear { stops, .. }
        | PaintKind::Radial { stops, .. }
        | PaintKind::Angular { stops, .. } => Some(stops),
        _ => None,
    }
}

/// Which way lighter is still to be seen for a colour.
fn lighter(color: Color, by: f32) -> f32 {
    if color.luminance() > 0.4 { -by } else { by }
}

/// Colours that go with one, which comes first.
fn kindred(own: Bind<Color>, color: Color) -> [Bind<Color>; 4] {
    let new = |turn: f32, by: f32| Bind::Is(kin(color, turn, lighter(color, by)));
    [own, new(40.0, 0.18), new(-35.0, 0.1), new(75.0, 0.26)]
}

/// Colours with the same way between each two.
fn evenly(colors: Vec<Bind<Color>>) -> Vec<Stop> {
    let last = colors.len().max(2) - 1;
    let own = colors.into_iter().enumerate();
    own.map(|(at, color)| Stop {
        color,
        at: Bind::Is(real(part(at, last))),
    })
    .collect()
}

#[expect(clippy::cast_precision_loss, reason = "there are a few of them")]
fn part(at: usize, last: usize) -> f64 {
    at as f64 / last.max(1) as f64
}

/// The colours a gradient has when it is made of this paint.
fn line_of(kind: &PaintKind, seen: &FillKind) -> Vec<Stop> {
    match kind {
        PaintKind::Mesh {
            columns,
            rows,
            colors,
            ..
        } => {
            let (across, down) = (usize::from(*columns), usize::from(*rows));
            let corners = [0, across - 1, (down - 1) * across, across * down - 1];
            evenly(
                corners
                    .iter()
                    .filter_map(|at| colors.get(*at).cloned())
                    .collect(),
            )
        }
        PaintKind::Solid(own) => {
            let color = colors(seen).first().copied().unwrap_or(FIRST);
            let [first, second, ..] = kindred(own.clone(), color);
            evenly(vec![first, second])
        }
        _ => stops(kind).cloned().unwrap_or_else(|| {
            let [first, second, ..] = kindred(Bind::Is(FIRST), FIRST);
            evenly(vec![first, second])
        }),
    }
}

/// The four corners of a mesh that is made of this paint.
fn corners_of(kind: &PaintKind, seen: &FillKind) -> Vec<Bind<Color>> {
    if let Some(stops) = stops(kind) {
        let places = places(seen);
        let own = (0..4).map(|at| {
            let along = part(at, 3);
            let near = places.iter().position(|at| (at - along).abs() < CLOSE);
            near.and_then(|at| stops.get(at)).map_or_else(
                || Bind::Is(color_along(seen, along).unwrap_or(FIRST)),
                |stop| stop.color.clone(),
            )
        });
        return own.collect();
    }
    match kind {
        PaintKind::Solid(own) => {
            let color = colors(seen).first().copied().unwrap_or(FIRST);
            kindred(own.clone(), color).to_vec()
        }
        _ => kindred(Bind::Is(FIRST), FIRST).to_vec(),
    }
}

/// Another kind of paint with the same colours. `stop` is the one that is left
/// when there is only one. Pictures and shaders have to be chosen.
pub(super) fn turned(
    kind: &PaintKind,
    seen: &FillKind,
    to: Sort,
    stop: usize,
) -> Option<PaintKind> {
    if Sort::of(kind) == to {
        return Some(kind.clone());
    }
    let middle = point((HALF, HALF));
    Some(match to {
        Sort::Solid => {
            let own = match kind {
                PaintKind::Mesh { colors, .. } => colors.get(stop).or_else(|| colors.first()),
                _ => stops(kind)
                    .and_then(|all| all.get(stop).or_else(|| all.first()))
                    .map(|stop| &stop.color),
            };
            PaintKind::Solid(own.cloned().unwrap_or(Bind::Is(FIRST)))
        }
        Sort::Linear => PaintKind::Linear {
            from: point((HALF, 0.0)),
            to: point((HALF, 1.0)),
            stretch: false,
            stops: line_of(kind, seen),
        },
        Sort::Radial => PaintKind::Radial {
            at: middle,
            size: [Real::ONE; 2],
            angle: Real::ZERO,
            stretch: false,
            stops: line_of(kind, seen),
        },
        Sort::Angular => PaintKind::Angular {
            at: middle,
            size: None,
            angle: Real::ZERO,
            stretch: false,
            stops: line_of(kind, seen),
        },
        Sort::Mesh => PaintKind::Mesh {
            columns: 2,
            rows: 2,
            colors: corners_of(kind, seen),
            points: Vec::new(),
        },
        Sort::Image | Sort::Shader => return None,
    })
}

/// A paint made of a picture or shader. A picture is placed like the one that
/// was there.
pub(super) fn poured(kind: &PaintKind, asset: &AssetId, sort: Sort) -> PaintKind {
    if sort == Sort::Shader {
        return PaintKind::Shader {
            asset: asset.clone(),
            inputs: zoba_file::Inputs::new(),
        };
    }
    let fit = match kind {
        PaintKind::Image { fit, .. } => *fit,
        _ => Fit::Cover,
    };
    PaintKind::Image {
        asset: asset.clone(),
        fit,
        crop: [Real::ZERO, Real::ZERO, Real::ONE, Real::ONE],
    }
}

/// Which way a line in a box goes, in degrees: 0 is up and 90 to the right, as
/// in CSS.
pub(super) fn angle_of(from: &Point, to: &Point, (w, h): (f64, f64)) -> f64 {
    let x = (to[0].get() - from[0].get()) * w;
    let y = (to[1].get() - from[1].get()) * h;
    if x.hypot(y) < 1e-9 {
        return 180.0;
    }
    x.atan2(-y).to_degrees().rem_euclid(360.0)
}

/// The line through the middle of a box that goes this way. As in CSS, it is so
/// long that the corners get the first and the last colour.
pub(super) fn line_at(angle: f64, (w, h): (f64, f64)) -> (Point, Point) {
    let (sin, cos) = angle.to_radians().sin_cos();
    let half = f64::midpoint(w * sin.abs(), h * cos.abs());
    let (x, y) = (sin * half / w, -cos * half / h);
    (point((HALF - x, HALF - y)), point((HALF + x, HALF + y)))
}

/// What is a part of the way between two neighbours in a row of `count`, for
/// something that is `along` all of it.
fn between(along: f64, count: usize) -> (usize, usize, f64) {
    #[expect(clippy::cast_precision_loss, reason = "at most 16")]
    let far = along * (count - 1) as f64;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "never less than nothing, and small"
    )]
    let at = (far.floor().max(0.0) as usize).min(count - 1);
    #[expect(clippy::cast_precision_loss, reason = "at most 16")]
    let share = far - at as f64;
    (at, (at + 1).min(count - 1), share)
}

/// A mesh with other numbers of points, which looks as much like it as that
/// allows.
pub(super) fn resized(
    kind: &PaintKind,
    seen: &FillKind,
    columns: usize,
    rows: usize,
) -> Option<PaintKind> {
    let PaintKind::Mesh {
        columns: across,
        rows: down,
        colors: own,
        points,
    } = kind
    else {
        return None;
    };
    let (across, down) = (usize::from(*across), usize::from(*down));
    let seen = colors(seen);
    let net = Net::new(across, down, points);
    let spots: Vec<Place> = net.places().collect();
    let mut new_colors = Vec::with_capacity(columns * rows);
    let mut new_points = Vec::new();
    for row in 0..rows {
        let (up, low, below) = between(part(row, rows - 1), down);
        for column in 0..columns {
            let (left, right, beside) = between(part(column, columns - 1), across);
            let at = |row: usize, column: usize| row * across + column;
            let is_one = |share: f64| share < CLOSE;
            if is_one(beside) && is_one(below) {
                new_colors.push(own.get(at(up, left))?.clone());
            } else {
                let mix = |row: usize| {
                    let (from, to) = (seen.get(at(row, left))?, seen.get(at(row, right))?);
                    Some(mixed(*from, *to, beside))
                };
                new_colors.push(Bind::Is(mixed(mix(up)?, mix(low)?, below)));
            }
            if !points.is_empty() {
                let mix = |row: usize| {
                    let (from, to) = (spots[at(row, left)], spots[at(row, right)]);
                    way(from, to, beside)
                };
                new_points.push(MeshPoint {
                    at: point(way(mix(up), mix(low), below)),
                    handles: [None; 4],
                });
            }
        }
    }
    Some(PaintKind::Mesh {
        columns: u8::try_from(columns).ok()?,
        rows: u8::try_from(rows).ok()?,
        colors: new_colors,
        points: new_points,
    })
}

fn way(from: Place, to: Place, share: f64) -> Place {
    (
        from.0 + (to.0 - from.0) * share,
        from.1 + (to.1 - from.1) * share,
    )
}

#[cfg(test)]
#[path = "brew_tests.rs"]
mod tests;
