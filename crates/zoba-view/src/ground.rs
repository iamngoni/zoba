//
//  Zoba
//  ground.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What a picture on a layer stands on.

use zoba_doc::{Fill, FillKind, Rect, Shape};
use zoba_file::{AssetId, Blend, Color, Path};

use crate::{Placed, View, check::faded, shot::CANVAS};

impl View {
    /// The colour behind a picture that a layer is filled with, when it is
    /// about the same everywhere. `None` when that is a picture itself, or a
    /// gradient, or when the layer doesn't show it.
    #[must_use]
    pub fn ground(&self, path: &Path, picture: &AssetId) -> Option<Color> {
        let laid = self.holder(path)?;
        let spot = laid.find(path)?;
        let page = self.doc().page_of(laid.node.path.first())?;
        let mut ground = Ground {
            spot,
            picture,
            color: Some(self.behind(page).unwrap_or(CANVAS)),
        };
        ground.reach(laid.placed()).then_some(ground.color)?
    }
}

/// What has been painted where a picture will be, up to some layer.
struct Ground<'a> {
    spot: Placed<'a>,
    picture: &'a AssetId,
    color: Option<Color>,
}

impl Ground<'_> {
    /// Puts on what a layer paints there, and what is in it. Whether that is
    /// all, because the picture comes next.
    fn reach(&mut self, at: Placed<'_>) -> bool {
        let is_it = at.node.path == self.spot.node.path;
        let is_box = matches!(
            at.node.shape,
            Shape::Frame | Shape::Rect | Shape::Ellipse { .. }
        );
        if is_it || is_box && has_room(&at.bounds(), &self.spot.bounds()) {
            for fill in at.node.fills.iter() {
                if is_it && is_picture(fill, self.picture) {
                    return true;
                }
                self.put_on(fill, at.node.opacity);
            }
        }
        !is_it && at.children().any(|child| self.reach(child))
    }

    fn put_on(&mut self, fill: &Fill, opacity: f32) {
        let solid = fill.opacity * opacity;
        if solid <= 0.0 {
            return;
        }
        self.color = match &fill.kind {
            FillKind::Solid(color) if fill.blend == Blend::Normal => {
                let color = faded(*color, solid);
                let is_all = color.a == u8::MAX;
                let behind = self.color.or_else(|| is_all.then_some(color));
                behind.map(|behind| color.over(behind))
            }
            _ => None,
        };
    }
}

/// Whether a box is all in another one, but for what gets lost in counting.
fn has_room(outer: &Rect, inner: &Rect) -> bool {
    let outer = outer.grown(0.5);
    outer.x <= inner.x
        && outer.y <= inner.y
        && outer.right() >= inner.right()
        && outer.bottom() >= inner.bottom()
}

fn is_picture(fill: &Fill, picture: &AssetId) -> bool {
    matches!(&fill.kind, FillKind::Image { asset, .. } if asset.id == *picture)
}

#[cfg(test)]
#[path = "ground_tests.rs"]
mod tests;
