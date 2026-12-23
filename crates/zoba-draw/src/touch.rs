//
//  Zoba
//  touch.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What of a layer is at a point.

use skia_safe::{Paint, PaintStyle, Path, Point};
use zoba_doc::{Fill, FillKind, Node, Shape};
use zoba_file::StrokeAlign;

use crate::{
    num::px,
    scene::Artist,
    shape::{Outline, stroked},
};

impl Artist {
    /// Whether a layer by itself, without what is inside it, is at a point of
    /// its own space, or at most `near` away from it. Where nothing of it can
    /// be seen, it isn't.
    pub fn touches(&mut self, node: &Node, x: f64, y: f64, near: f64) -> bool {
        let reach = near
            + node
                .borders
                .iter()
                .map(|b| b.width.most())
                .fold(0.0, f64::max);
        let (w, h) = (node.rect.w, node.rect.h);
        if x < -reach || y < -reach || x > w + reach || y > h + reach {
            return false;
        }
        let in_box = x >= -near && y >= -near && x <= w + near && y <= h + near;
        match &node.shape {
            Shape::Group { combine: None } => return false,
            // Nobody wants to hit the lines of a letter or an icon.
            Shape::Text(_)
            | Shape::Icon(_)
            | Shape::Script { .. }
            | Shape::Web { .. }
            | Shape::Note { .. }
            | Shape::Missing(_) => return in_box,
            _ => {}
        }
        let Some(outline) = self.outline(node) else {
            return false;
        };
        let point = Point::new(px(x), px(y));
        let is_open = matches!(outline, Outline::Path { open: true, .. });
        if !is_open && node.fills.iter().any(can_be_seen) && outline.path().contains(point) {
            return true;
        }
        let path = outline.path();
        let is_inside = path.contains(point);
        node.borders
            .iter()
            .filter(|border| border.fills.iter().any(can_be_seen) && border.width.most() > 0.0)
            .any(|border| {
                let width = border.width.most();
                // A border on one side of the edge is half of one on both.
                let across = match (border.align, is_inside) {
                    (StrokeAlign::Center, _) => width,
                    (StrokeAlign::Inside, true) | (StrokeAlign::Outside, false) => width * 2.0,
                    _ => 0.0,
                };
                let across = across + near * 2.0;
                across > 0.0 && line(&path, across).contains(point)
            })
    }

    /// Whether a point of a layer's own space is inside its outline, whether
    /// anything of it can be seen there or not.
    pub fn encloses(&mut self, node: &Node, x: f64, y: f64) -> bool {
        self.outline(node).map_or_else(
            || x >= 0.0 && y >= 0.0 && x < node.rect.w && y < node.rect.h,
            |outline| outline.path().contains(Point::new(px(x), px(y))),
        )
    }
}

/// The shape that a line of some width along a path covers.
fn line(path: &Path, width: f64) -> Path {
    let mut paint = Paint::default();
    paint
        .set_style(PaintStyle::Stroke)
        .set_stroke_width(px(width));
    stroked(path, &paint)
}

fn can_be_seen(fill: &Fill) -> bool {
    let is_clear = matches!(fill.kind, FillKind::Solid(color) if color.alpha() <= 0.0);
    fill.opacity > 0.0 && !is_clear
}

#[cfg(test)]
#[path = "touch_tests.rs"]
mod tests;
