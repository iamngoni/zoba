//
//  Zoba
//  arrows.rs
//
//  Created by Ngonidzashe Mangudya on 02/01/2027.
//  Copyright (c) 2027 Codecraft Solutions.
//

//! Arrows from what can be clicked to the screens that it leads to. Only what
//! is selected has them, so that a page with many links can still be seen:
//! those that lead out of it, and those that lead to it.

use std::collections::HashSet;

use skia_safe::PathBuilder;
use zoba_doc::Rect;
use zoba_file::Path;
use zoba_view::View;

use crate::{
    easel::{Easel, Pen, point},
    hand::Hand,
    show::Inks,
};

/// How long the head of an arrow is, in points.
const HEAD: f64 = 7.0;

/// How far an arrow goes straight on before it bends, at least and at most.
const BEND: (f64, f64) = (24.0, 160.0);

/// No more than so many are drawn. Nobody could follow them.
const MOST: usize = 200;

/// An arrow: where it starts, what it bends towards, and where it ends.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Arrow {
    from: (f64, f64),
    bends: [(f64, f64); 2],
    to: (f64, f64),
}

impl Arrow {
    /// From the side of one box to the side of another that is closest.
    fn between(from: &Rect, to: &Rect) -> Self {
        let y = (from.center().1, to.center().1.min(to.y + 40.0));
        let (start, end, ways) = if to.x >= from.right() {
            (from.right(), to.x, (1.0, -1.0))
        } else if to.right() <= from.x {
            (from.x, to.right(), (-1.0, 1.0))
        } else {
            // One over the other: out on the right, and in on the right.
            (from.right(), to.right(), (1.0, 1.0))
        };
        let bend = ((end - start).abs() / 2.0).clamp(BEND.0, BEND.1);
        Self {
            from: (start, y.0),
            bends: [(start + ways.0 * bend, y.0), (end + ways.1 * bend, y.1)],
            to: (end, y.1),
        }
    }

    /// The two ends of its head.
    fn head(&self) -> [(f64, f64); 2] {
        let back = if self.bends[1].0 > self.to.0 {
            HEAD
        } else {
            -HEAD
        };
        [-0.6, 0.6].map(|up| (self.to.0 + back, self.to.1 + up * HEAD))
    }
}

impl Hand {
    /// The boxes that arrows go between, on the page.
    fn linked(&self, view: &View) -> Vec<(Rect, Rect)> {
        if self.picked.is_empty() {
            return Vec::new();
        }
        let picked: HashSet<&Path> = self.picked.iter().collect();
        let is_picked = |path: &Path| picked.iter().any(|own| is_in(view, path, own));
        let mut found = Vec::new();
        for laid in view.page(self.page) {
            for link in laid.links() {
                let Some(screen) = link.go.screen() else {
                    continue;
                };
                // Arrows to other pages would end in the middle of nowhere.
                let is_here = view.doc().page_of(screen) == Some(self.page);
                let Some(to) = view.top(screen).filter(|_| is_here) else {
                    continue;
                };
                if found.len() < MOST
                    && (picked.contains(&Path::from(screen)) || is_picked(&link.path))
                {
                    found.push((link.area, to.node.bounds()));
                }
            }
        }
        found
    }

    pub(crate) fn draw_links(&self, easel: &Easel<'_>, view: &View, inks: &Inks) {
        let pen = Pen::new(inks.pick, 1.5);
        for (from, to) in self.linked(view) {
            let [from, to] = [from, to].map(|own| self.camera.on_canvas(&own));
            let arrow = Arrow::between(&from, &to);
            let mut path = PathBuilder::new();
            path.move_to(point(arrow.from)).cubic_to(
                point(arrow.bends[0]),
                point(arrow.bends[1]),
                point(arrow.to),
            );
            easel.shape(&path.detach(), pen, None);
            let [one, other] = arrow.head();
            easel.trace(&[one, arrow.to, other], pen);
            easel.dot(arrow.from, 2.5, pen, inks.paper);
        }
    }
}

/// Whether a layer or part is another one, or anywhere in it.
fn is_in(view: &View, path: &Path, holder: &Path) -> bool {
    match holder.as_id() {
        Some(holder) => view.doc().is_inside(path.first(), holder),
        None => path.starts_with(holder),
    }
}

#[cfg(test)]
#[path = "arrows_tests.rs"]
mod tests;
