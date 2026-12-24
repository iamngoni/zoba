//
//  Zoba
//  part.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A layer while something is done to it, as it was at the start.

use std::sync::Arc;

use zoba_doc::{Draft, EditError, Node, Rect, Shape, Sizing};
use zoba_file::{Id, JsonMap, LayoutMode, Path, PinX, PinY};
use zoba_view::{Affine, Laid, Placed, View, share, stretch};

use super::neat;

/// A layer that is dragged, resized or turned.
pub(crate) struct Part {
    pub path: Path,
    pub laid: Arc<Laid>,
    /// From the space it is placed in to the page's.
    pub outside: Affine,
    /// What it is in: a layer or the page.
    pub parent: Path,
    /// Whether the layout of what it is in says where it is.
    pub flows: bool,
    /// How big what it is in is. A page has no size.
    pub room: Option<(f64, f64)>,
}

impl Part {
    /// A layer as a view shows it. `None` when it isn't shown.
    pub fn new(view: &View, page: Id, path: &Path) -> Option<Self> {
        let laid = view.holder(path)?;
        let placed = laid.find(path)?;
        let back = Affine::of(placed.node).back().unwrap_or_default();
        let outside = placed.way.after(&back);
        let parent = placed.parent;
        let flows = parent
            .is_some_and(|parent| parent.layout.mode != LayoutMode::Free && !placed.node.free);
        Some(Self {
            path: path.clone(),
            outside,
            parent: parent.map_or_else(|| page.into(), |parent| parent.path.clone()),
            flows,
            room: parent.map(|parent| (parent.rect.w, parent.rect.h)),
            laid: Arc::clone(&laid),
        })
    }

    /// Several layers, in the order they are drawn in.
    pub fn all(view: &View, page: Id, paths: &[Path]) -> Vec<Self> {
        let mut parts: Vec<Self> = paths
            .iter()
            .filter_map(|path| Self::new(view, page, path))
            .collect();
        parts.sort_by_cached_key(|part| view.doc().place_in_order(part.path.first()));
        parts
    }

    pub fn placed(&self) -> Placed<'_> {
        self.laid
            .find(&self.path)
            .unwrap_or_else(|| self.laid.placed())
    }

    pub fn node(&self) -> &Node {
        self.placed().node
    }

    /// A step on the page, in the space it is placed in.
    pub fn step(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let back = self.outside.back().unwrap_or_default();
        let (start, end) = (back.apply(0.0, 0.0), back.apply(x, y));
        (end.0 - start.0, end.1 - start.1)
    }

    /// Puts it somewhere else in what it is in, with another size if that is
    /// given. `to` is its box before it is turned.
    pub fn put(
        &self,
        draft: &mut Draft,
        to: &Rect,
        resizes: (bool, bool),
    ) -> Result<(), EditError> {
        let node = self.node();
        let mut keys = JsonMap::new();
        if resizes.0 {
            keys.insert("w".into(), neat(to.w));
        }
        if resizes.1 {
            keys.insert("h".into(), neat(to.h));
        }
        if !self.flows {
            self.place(node, to, &mut keys);
        }
        // A group is as big as what is in it, so that changes instead.
        if let Shape::Group { .. } = node.shape {
            keys.shift_remove("w");
            keys.shift_remove("h");
            let by = (share(to.w, node.rect.w), share(to.h, node.rect.h));
            if by != (1.0, 1.0) {
                stretch(draft, node, by)?;
            }
        }
        if keys.is_empty() {
            return Ok(());
        }
        draft.update(&self.path, &keys)
    }

    /// The keys that say where its box is, from the sides it is placed from.
    fn place(&self, node: &Node, to: &Rect, keys: &mut JsonMap) {
        let (w, h) = self.room.unwrap_or_default();
        let (sx, sy) = match node.shape {
            Shape::Group { .. } => (share(to.w, node.rect.w), share(to.h, node.rect.h)),
            _ => (1.0, 1.0),
        };
        let left = to.x + node.origin.0 * sx;
        let top = to.y + node.origin.1 * sy;
        if (to.x - node.rect.x).abs() > 1e-6 || (to.w - node.rect.w).abs() > 1e-6 {
            if node.w == Sizing::Fill {
                keys.insert("w".into(), neat(to.w));
            }
            let x = match node.pin.x {
                PinX::Left => left,
                PinX::Right => w - to.right(),
                PinX::Center => to.center().0 - w / 2.0,
            };
            keys.insert("x".into(), neat(x));
        }
        if (to.y - node.rect.y).abs() > 1e-6 || (to.h - node.rect.h).abs() > 1e-6 {
            if node.h == Sizing::Fill {
                keys.insert("h".into(), neat(to.h));
            }
            let y = match node.pin.y {
                PinY::Top => top,
                PinY::Bottom => h - to.bottom(),
                PinY::Middle => to.center().1 - h / 2.0,
            };
            keys.insert("y".into(), neat(y));
        }
    }
}
