//
//  Zoba
//  shape.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The outlines of layers.

use std::{collections::HashMap, sync::Arc};

use skia_safe::{
    Canvas, ClipOp, Matrix, Paint, Path, PathBuilder, PathFillType, Point, RRect, Rect as SkRect,
    Vector,
};
use zoba_doc::{Node, Shape, Sides};
use zoba_file::FillRule;

use crate::num::{px, read_path};

/// How many parsed paths are kept before starting again.
const KEPT: usize = 20_000;

/// The outline of a layer in its own space, where 0, 0 is its top left.
#[derive(Clone, Debug)]
pub(crate) enum Outline {
    /// A box with any corners. An ellipse is one too.
    Box(RRect),
    /// Anything else. A line that is open has no inside.
    Path { path: Path, open: bool },
}

impl From<Path> for Outline {
    fn from(path: Path) -> Self {
        Self::Path { path, open: false }
    }
}

impl Outline {
    pub fn path(&self) -> Path {
        match self {
            Self::Box(shape) => Path::rrect(shape, None),
            Self::Path { path, .. } => path.clone(),
        }
    }

    pub fn bounds(&self) -> SkRect {
        match self {
            Self::Box(shape) => *shape.bounds(),
            Self::Path { path, .. } => *path.bounds(),
        }
    }

    /// The same without the points that only bend its curves, which takes a
    /// little longer.
    pub fn reach(&self) -> SkRect {
        match self {
            Self::Box(shape) => *shape.bounds(),
            Self::Path { path, .. } => path.compute_tight_bounds(),
        }
    }

    pub fn draw(&self, canvas: &Canvas, paint: &Paint) {
        match self {
            Self::Box(shape) if shape.is_rect() => canvas.draw_rect(shape.rect(), paint),
            Self::Box(shape) => canvas.draw_rrect(shape, paint),
            Self::Path { path, .. } => canvas.draw_path(path, paint),
        };
    }

    /// Keeps what is drawn from now on inside it, or outside it.
    pub fn clip(&self, canvas: &Canvas, op: ClipOp) {
        match self {
            Self::Box(shape) if shape.is_rect() => canvas.clip_rect(shape.rect(), op, true),
            Self::Box(shape) => canvas.clip_rrect(shape, op, true),
            Self::Path { path, .. } => canvas.clip_path(path, op, true),
        };
    }

    /// The same outline with its sides on the edges of pixels.
    pub fn snapped(self, pixels: Option<Pixels>) -> Self {
        match (self, pixels) {
            (Self::Box(shape), Some(pixels)) => Self::Box(pixels.snap(&shape)),
            (outline, _) => outline,
        }
    }
}

/// The pixels under a canvas, when its sides are parallel to theirs.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pixels {
    scale: (f32, f32),
    shift: (f32, f32),
}

impl Pixels {
    pub fn of(canvas: &Canvas) -> Option<Self> {
        let matrix = canvas.local_to_device_as_3x3();
        let upright = matrix.is_scale_translate() && matrix.scale_x() > 0.0;
        (upright && matrix.scale_y() > 0.0).then(|| Self {
            scale: (matrix.scale_x(), matrix.scale_y()),
            shift: (matrix.translate_x(), matrix.translate_y()),
        })
    }

    /// Moves a box's straight sides onto the edges of pixels, so they are
    /// sharp. Sides that are all curve stay, or a small circle would come out
    /// oval. So does a box thinner than a pixel, or it could vanish.
    pub fn snap(&self, shape: &RRect) -> RRect {
        let (rect, radii) = (shape.rect(), shape.radii_ref());
        let edge = |at: f32, scale: f32, shift: f32, straight: f32| {
            if straight < 1.0 {
                return at;
            }
            ((at * scale + shift + 0.5).floor() - shift) / scale
        };
        let (w, h) = (rect.width() * self.scale.0, rect.height() * self.scale.1);
        // How long the straight part of a side is, between two corners.
        let level = |one: usize, two: usize| w - (radii[one].x + radii[two].x) * self.scale.0;
        let upright = |one: usize, two: usize| h - (radii[one].y + radii[two].y) * self.scale.1;
        let mut snapped = *rect;
        if w >= 1.0 {
            let edge = |at, straight| edge(at, self.scale.0, self.shift.0, straight);
            snapped.left = edge(rect.left, upright(0, 3));
            snapped.right = edge(rect.right, upright(1, 2));
        }
        if h >= 1.0 {
            let edge = |at, straight| edge(at, self.scale.1, self.shift.1, straight);
            snapped.top = edge(rect.top, level(0, 1));
            snapped.bottom = edge(rect.bottom, level(3, 2));
        }
        if snapped == *rect {
            return *shape;
        }
        RRect::new_rect_radii(snapped, radii)
    }
}

/// A box grown by a length on each side. Its corners stay parallel, and sharp
/// ones stay sharp. A negative length shrinks it.
pub(crate) fn grown(shape: &RRect, by: Sides) -> RRect {
    let (top, right, bottom, left) = (px(by.top), px(by.right), px(by.bottom), px(by.left));
    let from = shape.rect();
    let mut rect = SkRect::new(
        from.left - left,
        from.top - top,
        from.right + right,
        from.bottom + bottom,
    );
    // A box can't be smaller than nothing.
    if rect.right < rect.left {
        rect.right = from.center_x();
        rect.left = rect.right;
    }
    if rect.bottom < rect.top {
        rect.bottom = from.center_y();
        rect.top = rect.bottom;
    }
    let corner = |radius: &Vector, x: f32, y: f32| {
        if radius.x <= 0.0 || radius.y <= 0.0 {
            return Vector::default();
        }
        Vector::new((radius.x + x).max(0.0), (radius.y + y).max(0.0))
    };
    let radii = shape.radii_ref();
    RRect::new_rect_radii(
        rect,
        &[
            corner(&radii[0], left, top),
            corner(&radii[1], right, top),
            corner(&radii[2], right, bottom),
            corner(&radii[3], left, bottom),
        ],
    )
}

/// The box of a layer with its corner radii, clockwise from the top left.
pub(crate) fn rounded(w: f64, h: f64, radius: [f32; 4]) -> RRect {
    let rect = SkRect::from_wh(px(w.max(0.0)), px(h.max(0.0)));
    RRect::new_rect_radii(rect, &radius.map(|radius| Vector::new(radius, radius)))
}

/// An SVG path that has been read.
#[derive(Clone, Debug)]
struct Parsed {
    path: Path,
    bounds: SkRect,
    open: bool,
}

/// Works out the outlines of shapes. It keeps the paths it has read.
#[derive(Default)]
pub(crate) struct Shapes {
    parsed: HashMap<Arc<str>, Option<Parsed>>,
}

impl Shapes {
    /// The outline of a layer, unless it takes text or icons to know it.
    pub fn outline(&mut self, node: &Node) -> Option<Outline> {
        let (w, h) = (node.rect.w, node.rect.h);
        match &node.shape {
            Shape::Text(_) | Shape::Icon(_) | Shape::Group { .. } | Shape::Script { .. } => None,
            Shape::Ellipse { start, sweep, hole } => {
                Some(ellipse(px(w), px(h), *start, *sweep, *hole))
            }
            Shape::Polygon { sides } => {
                let round = node.radius.into_iter().fold(0.0, f32::max);
                Some(polygon(px(w), px(h), *sides, round).into())
            }
            Shape::Path { data, view, rule } => self.path(data, *view, *rule, w, h),
            Shape::Frame
            | Shape::Rect
            | Shape::Web { .. }
            | Shape::Note { .. }
            | Shape::Missing(_) => Some(Outline::Box(rounded(w, h, node.radius))),
        }
    }

    /// The box around an SVG path in its own space.
    pub fn bounds(&mut self, data: &str) -> Option<SkRect> {
        self.parse(data).map(|parsed| parsed.bounds)
    }

    fn path(
        &mut self,
        data: &str,
        view: Option<[f32; 4]>,
        rule: FillRule,
        w: f64,
        h: f64,
    ) -> Option<Outline> {
        let parsed = self.parse(data)?;
        let from = view.map_or(parsed.bounds, |[x, y, w, h]| SkRect::from_xywh(x, y, w, h));
        // A flat line has no height to stretch.
        let scale = |to: f64, from: f32| if from > 0.0 { px(to) / from } else { 1.0 };
        let scale = (scale(w, from.width()), scale(h, from.height()));
        let matrix = Matrix::scale_translate(scale, (-from.left * scale.0, -from.top * scale.1));
        let fill = match rule {
            FillRule::Nonzero => PathFillType::Winding,
            FillRule::Evenodd => PathFillType::EvenOdd,
        };
        Some(Outline::Path {
            path: parsed.path.with_fill_type(fill).with_transform(&matrix),
            open: parsed.open,
        })
    }

    fn parse(&mut self, data: &str) -> Option<&Parsed> {
        if !self.parsed.contains_key(data) {
            if self.parsed.len() >= KEPT {
                self.parsed.clear();
            }
            self.parsed.insert(data.into(), read(data));
        }
        self.parsed.get(data)?.as_ref()
    }
}

fn read(data: &str) -> Option<Parsed> {
    let path = read_path(data).filter(|path| path.count_verbs() > 0 && path.is_finite())?;
    let bounds = path.compute_tight_bounds();
    Some(Parsed {
        bounds,
        // One closed part is enough for an inside.
        open: !data.contains(['z', 'Z']) && !ends_where_it_starts(&path),
        path,
    })
}

fn ends_where_it_starts(path: &Path) -> bool {
    let points = path.points();
    points.len() > 2 && points.first() == points.last()
}

/// An ellipse, ring or arc that fills a box. Degrees go clockwise from the
/// right.
fn ellipse(w: f32, h: f32, start: f32, sweep: f32, hole: f32) -> Outline {
    let outer = SkRect::from_wh(w, h);
    let hole = hole.clamp(0.0, 1.0);
    let inner = outer.with_inset((w * (1.0 - hole) / 2.0, h * (1.0 - hole) / 2.0));
    let whole = sweep.abs() >= 360.0;
    let mut path = PathBuilder::new();
    match (whole, hole > 0.0) {
        (true, false) => return Outline::Box(RRect::new_oval(outer)),
        (true, true) => {
            path.add_oval(outer, None, None);
            path.add_oval(inner, None, None);
            path.set_fill_type(PathFillType::EvenOdd);
        }
        (false, false) => {
            path.move_to(outer.center());
            path.arc_to(outer, start, sweep, false);
            path.close();
        }
        (false, true) => {
            path.arc_to(outer, start, sweep, true);
            path.arc_to(inner, start + sweep, -sweep, false);
            path.close();
        }
    }
    path.detach().into()
}

/// A regular polygon in the ellipse of a box, with its first corner up.
fn polygon(w: f32, h: f32, sides: u32, round: f32) -> Path {
    let mut path = PathBuilder::new();
    if sides < 3 {
        return path.detach();
    }
    #[expect(clippy::cast_precision_loss, reason = "nobody can see that many sides")]
    let corners: Vec<_> = (0..sides)
        .map(|side| {
            let turn = std::f32::consts::TAU * side as f32 / sides as f32;
            let (sin, cos) = turn.sin_cos();
            Point::new(w / 2.0 * (1.0 + sin), h / 2.0 * (1.0 - cos))
        })
        .collect();
    if round <= 0.0 {
        for (at, corner) in corners.iter().enumerate() {
            if at == 0 {
                path.move_to(*corner);
            } else {
                path.line_to(*corner);
            }
        }
        path.close();
        return path.detach();
    }
    let count = corners.len();
    let middle = |a: Point, b: Point| Point::new(f32::midpoint(a.x, b.x), f32::midpoint(a.y, b.y));
    // Start half way along a side, so the first corner can be rounded too.
    path.move_to(middle(corners[count - 1], corners[0]));
    for (at, corner) in corners.iter().enumerate() {
        let next = middle(*corner, corners[(at + 1) % count]);
        let before = middle(*corner, corners[(at + count - 1) % count]);
        let room = Point::distance(*corner, next).min(Point::distance(*corner, before));
        if room > 0.0 {
            let radius = round.min(largest(*corner, before, next, room));
            path.arc_to_tangent(*corner, next, radius);
        } else {
            path.line_to(*corner);
        }
    }
    path.close();
    path.detach()
}

/// The largest radius a corner can have when it may use `room` of each side.
fn largest(corner: Point, before: Point, after: Point, room: f32) -> f32 {
    let (mut a, mut b) = (before - corner, after - corner);
    if !a.normalize() || !b.normalize() {
        return 0.0;
    }
    let cos = a.dot(b).clamp(-1.0, 1.0);
    let half = ((1.0 - cos) / (1.0 + cos).max(1e-6)).sqrt();
    room * half
}

/// Turns a stroked line into the shape it covers.
pub(crate) fn stroked(path: &Path, paint: &Paint) -> Path {
    let mut out = PathBuilder::new();
    skia_safe::path_utils::fill_path_with_paint(path, paint, &mut out, None, None);
    out.detach()
}

#[cfg(test)]
#[path = "shape_tests.rs"]
mod tests;
