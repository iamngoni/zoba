//
//  Zoba
//  mesh.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Mesh gradients: a grid of colours that flow into each other.
//!
//! Each mesh is drawn once into a small picture. It has no sharp details, so
//! the picture can be stretched to any size, and used wherever a paint can.

use std::collections::HashMap;

use skia_safe::{
    AlphaType, BlendMode, Color, ColorSpace, ColorType, Image, ImageInfo, Matrix, Paint, Point,
    Rect as SkRect, Vertices, surfaces,
    vertices::{Builder, BuilderFlags, VertexMode},
};
use zoba_file::{Color as Ink, MeshPoint};

use crate::{Curve, Knot, Strand, curve::Place};

/// How many pieces each side of a patch is drawn in.
const PIECES: usize = 14;

/// The longest side of the picture a mesh is drawn into.
const LONGEST: f32 = 384.0;

/// How many pictures are kept.
const KEPT: usize = 64;

#[derive(PartialEq, Eq, Hash)]
struct Key {
    columns: u8,
    colors: Vec<Ink>,
    points: Vec<MeshPoint>,
    size: (i32, i32),
}

/// Draws mesh gradients, and keeps the pictures.
#[derive(Default)]
pub(crate) struct Meshes {
    drawn: HashMap<Key, Image>,
}

impl Meshes {
    /// A picture of a mesh, for a box with the shape of `area`.
    pub fn image(
        &mut self,
        columns: u8,
        rows: u8,
        colors: &[Ink],
        points: &[MeshPoint],
        area: SkRect,
    ) -> Option<Image> {
        let count = usize::from(columns) * usize::from(rows);
        if columns < 2 || rows < 2 || colors.len() < count || area.is_empty() {
            return None;
        }
        let longest = area.width().max(area.height());
        let side = |length: f32| {
            let pixels = (length / longest * LONGEST).round().max(16.0);
            #[expect(clippy::cast_possible_truncation, reason = "at most LONGEST")]
            let pixels = pixels as i32;
            // Boxes of nearly the same shape share a picture.
            pixels / 16 * 16
        };
        let key = Key {
            columns,
            colors: colors[..count].to_vec(),
            points: points.to_vec(),
            size: (side(area.width()), side(area.height())),
        };
        if let Some(image) = self.drawn.get(&key) {
            return Some(image.clone());
        }
        if self.drawn.len() >= KEPT {
            self.drawn.clear();
        }
        let image = Mesh::new(usize::from(columns), &key.colors, points).image(key.size)?;
        self.drawn.insert(key, image.clone());
        Some(image)
    }
}

/// A colour ready to mix: red, green, blue and alpha from 0 to 1, with the
/// first three already multiplied by the last.
type Mixed = [f32; 4];

/// The points of a mesh, and the lines between them. Places are parts of the
/// layer's box, from 0 to 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Net {
    /// Points across.
    pub columns: usize,
    /// Points down.
    pub rows: usize,
    at: Vec<Point>,
    /// The bends to the left, right, top and bottom of each point.
    bends: Vec<[Point; 4]>,
}

struct Mesh {
    net: Net,
    colors: Vec<Mixed>,
}

#[expect(clippy::cast_possible_truncation, reason = "fractions of a box")]
fn point([x, y]: [zoba_file::Real; 2]) -> Point {
    Point::new(x.get() as f32, y.get() as f32)
}

impl Net {
    /// A mesh with these points. Those that are left out are spread evenly.
    #[must_use]
    pub fn new(columns: usize, rows: usize, points: &[MeshPoint]) -> Self {
        let spread = |at: usize, count: usize| {
            #[expect(clippy::cast_precision_loss, reason = "at most 16 points")]
            let part = at as f32 / (count.max(2) - 1) as f32;
            part
        };
        let at: Vec<_> = (0..columns * rows)
            .map(|index| {
                points.get(index).map_or_else(
                    || {
                        Point::new(
                            spread(index % columns, columns),
                            spread(index / columns, rows),
                        )
                    },
                    |own| point(own.at),
                )
            })
            .collect();
        // Without a bend of its own, a point leans the way its neighbours lie,
        // so the lines through it are smooth.
        let smooth = |column: usize, row: usize| {
            let get = |column: usize, row: usize| at[row * columns + column];
            let along = |before: Point, after: Point, inside: bool| {
                let part = if inside { 6.0 } else { 3.0 };
                (after - before) * (1.0 / part)
            };
            let (left, right) = (column.max(1) - 1, (column + 1).min(columns - 1));
            let (up, down) = (row.max(1) - 1, (row + 1).min(rows - 1));
            let across = along(
                get(left, row),
                get(right, row),
                column > 0 && column + 1 < columns,
            );
            let below = along(
                get(column, up),
                get(column, down),
                row > 0 && row + 1 < rows,
            );
            [-across, across, -below, below]
        };
        let bends = (0..columns * rows)
            .map(|index| {
                let own = points.get(index).map_or([None; 4], |own| own.handles);
                let smooth = smooth(index % columns, index / columns);
                std::array::from_fn(|side| own[side].map_or(smooth[side], point))
            })
            .collect();
        Self {
            columns,
            rows,
            at,
            bends,
        }
    }

    /// Where its points are, row by row.
    pub fn places(&self) -> impl ExactSizeIterator<Item = Place> {
        self.at.iter().map(|at| (f64::from(at.x), f64::from(at.y)))
    }

    /// Where the handle is that bends the line from a point to its neighbour
    /// on the left, on the right, above or below. There is none where the
    /// mesh ends.
    #[must_use]
    pub fn bend(&self, index: usize, side: usize) -> Option<Place> {
        let (column, row) = (index % self.columns, index / self.columns);
        let is_there = match side {
            0 => column > 0,
            1 => column + 1 < self.columns,
            2 => row > 0,
            _ => row + 1 < self.rows,
        };
        let bend = self.bends.get(index)?.get(side).filter(|_| is_there)?;
        let at = self.at[index];
        Some((f64::from(at.x + bend.x), f64::from(at.y + bend.y)))
    }

    /// The lines along its rows and down its columns.
    #[must_use]
    pub fn lines(&self) -> Curve {
        let knot = |index: usize, before: usize, after: usize| Knot {
            at: (f64::from(self.at[index].x), f64::from(self.at[index].y)),
            before: self.bend(index, before),
            after: self.bend(index, after),
        };
        let strand = |knots: Vec<Knot>| Strand {
            knots,
            is_closed: false,
        };
        let across = (0..self.rows).map(|row| {
            let knots = (0..self.columns).map(|column| knot(row * self.columns + column, 0, 1));
            strand(knots.collect())
        });
        let down = (0..self.columns).map(|column| {
            let knots = (0..self.rows).map(|row| knot(row * self.columns + column, 2, 3));
            strand(knots.collect())
        });
        Curve {
            strands: across.chain(down).collect(),
        }
    }
}

impl Mesh {
    fn new(columns: usize, colors: &[Ink], points: &[MeshPoint]) -> Self {
        let colors: Vec<_> = colors
            .iter()
            .map(|color| {
                let part = |value: u8| f32::from(value) / 255.0 * color.alpha();
                [part(color.r), part(color.g), part(color.b), color.alpha()]
            })
            .collect();
        Self {
            net: Net::new(columns, colors.len() / columns, points),
            colors,
        }
    }

    fn image(&self, (w, h): (i32, i32)) -> Option<Image> {
        let info = ImageInfo::new(
            (w, h),
            ColorType::RGBAF16,
            AlphaType::Premul,
            ColorSpace::new_srgb(),
        );
        let mut surface = surfaces::raster(&info, None, None)?;
        let canvas = surface.canvas();
        #[expect(clippy::cast_precision_loss, reason = "at most LONGEST")]
        canvas.concat(&Matrix::scale((w as f32, h as f32)));
        let paint = Paint::default();
        for row in 0..self.net.rows - 1 {
            for column in 0..self.net.columns - 1 {
                let patch = self.patch(column, row);
                // The corners' colours are used as they are.
                canvas.draw_vertices(&patch, BlendMode::Dst, &paint);
            }
        }
        Some(surface.image_snapshot())
    }

    /// The patch to the right of and below a point.
    fn patch(&self, column: usize, row: usize) -> Vertices {
        let side = PIECES + 1;
        let mut patch = Builder::new(
            VertexMode::Triangles,
            side * side,
            PIECES * PIECES * 6,
            BuilderFlags::HAS_COLORS,
        );
        #[expect(clippy::cast_precision_loss, reason = "a small count")]
        let part = |at: usize| {
            (
                (at % side) as f32 / PIECES as f32,
                (at / side) as f32 / PIECES as f32,
            )
        };
        for (at, place) in patch.positions().iter_mut().enumerate() {
            let (u, v) = part(at);
            *place = self.place(column, row, u, v);
        }
        for (at, color) in patch.colors().into_iter().flatten().enumerate() {
            let (u, v) = part(at);
            *color = self.color(column, row, u, v);
        }
        let squares = (0..PIECES * PIECES).flat_map(|at| {
            let first = at / PIECES * side + at % PIECES;
            let below = first + side;
            [first, first + 1, below, first + 1, below + 1, below]
        });
        for (to, corner) in patch.indices().into_iter().flatten().zip(squares) {
            *to = u16::try_from(corner).unwrap_or_default();
        }
        patch.detach()
    }

    /// Where a point of a patch is. Its four sides are curves, and the inside
    /// follows them.
    fn place(&self, column: usize, row: usize, u: f32, v: f32) -> Point {
        let net = &self.net;
        let index = |right: usize, down: usize| (row + down) * net.columns + column + right;
        let at = |right, down| net.at[index(right, down)];
        let bend = |right, down, side: usize| net.bends[index(right, down)][side];
        let across = |down| {
            curve(
                [
                    at(0, down),
                    at(0, down) + bend(0, down, 1),
                    at(1, down) + bend(1, down, 0),
                    at(1, down),
                ],
                u,
            )
        };
        let along = |right| {
            curve(
                [
                    at(right, 0),
                    at(right, 0) + bend(right, 0, 3),
                    at(right, 1) + bend(right, 1, 2),
                    at(right, 1),
                ],
                v,
            )
        };
        let between = |a: Point, b: Point, t: f32| a * (1.0 - t) + b * t;
        let corners = between(
            between(at(0, 0), at(1, 0), u),
            between(at(0, 1), at(1, 1), u),
            v,
        );
        between(across(0), across(1), v) + between(along(0), along(1), u) - corners
    }

    /// The colour of a point of a patch. It takes in the colours around the
    /// patch too, so no lines show where patches meet.
    fn color(&self, column: usize, row: usize, u: f32, v: f32) -> Color {
        let across = |row: usize| {
            let get = |at: usize| self.colors[row * self.net.columns + at];
            spline(column, self.net.columns, u, get)
        };
        let [r, g, b, a] = spline(row, self.net.rows, v, across);
        let a = a.clamp(0.0, 1.0);
        let byte = |part: f32| {
            let part = if a > 0.0 { part / a } else { 0.0 };
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "clamped to a byte"
            )]
            let byte = (part.clamp(0.0, 1.0) * 255.0).round() as u8;
            byte
        };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to a byte"
        )]
        Color::from_argb((a * 255.0).round() as u8, byte(r), byte(g), byte(b))
    }
}

/// A point along a cubic curve.
fn curve([a, b, c, d]: [Point; 4], t: f32) -> Point {
    let s = 1.0 - t;
    a * (s * s * s) + b * (3.0 * s * s * t) + c * (3.0 * s * t * t) + d * (t * t * t)
}

/// A colour between the `at`th one and the next, on a smooth line through all
/// of them.
fn spline(at: usize, count: usize, t: f32, get: impl Fn(usize) -> Mixed) -> Mixed {
    let (a, b) = (get(at), get(at + 1));
    let before = at.checked_sub(1).map_or_else(|| mirror(a, b), &get);
    let after = if at + 2 < count {
        get(at + 2)
    } else {
        mirror(b, a)
    };
    std::array::from_fn(|part| {
        let (p, a, b, n) = (before[part], a[part], b[part], after[part]);
        let (start, end) = ((b - p) / 2.0, (n - a) / 2.0);
        let (t2, t3) = (t * t, t * t * t);
        a * (2.0 * t3 - 3.0 * t2 + 1.0)
            + start * (t3 - 2.0 * t2 + t)
            + b * (3.0 * t2 - 2.0 * t3)
            + end * (t3 - t2)
    })
}

/// The colour that would come before `a` if the line went on straight.
fn mirror(a: Mixed, b: Mixed) -> Mixed {
    std::array::from_fn(|part| 2.0 * a[part] - b[part])
}

#[cfg(test)]
#[path = "mesh_tests.rs"]
mod tests;
