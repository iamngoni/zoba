//
//  Zoba
//  space.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Room for something new on a page.

use zoba_doc::Rect;
use zoba_file::{Id, Path};

use crate::View;

/// Which way to go from what is there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    /// To the right.
    #[default]
    Right,
    /// To the left.
    Left,
    /// Down.
    Below,
    /// Up.
    Above,
}

/// Room to look for.
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    /// How wide it has to be.
    pub w: f64,
    /// How high it has to be.
    pub h: f64,
    /// How far everything else has to stay away.
    pub gap: f64,
    /// Which way to look.
    pub side: Side,
    /// What it should be next to. Without this, it is whatever was put on the
    /// page last.
    pub near: Option<Path>,
    /// Layers that aren't in the way, because they are what is moving there.
    pub moving: Vec<Id>,
}

impl View {
    /// Where on a page there is room for something, with nothing else in it.
    #[must_use]
    pub fn room(&self, page: Id, room: &Room) -> (f64, f64) {
        let near = room.near.as_ref().and_then(|path| {
            let holder = self.holder(path)?;
            Some(holder.find(path)?.bounds())
        });
        let tops = self.page(page).into_iter();
        let last = tops
            .filter(|top| !room.moving.contains(&top.node.path.first()))
            .last();
        let near = near.or_else(|| last.map(|top| top.node.bounds()));
        near.map_or((0.0, 0.0), |near| self.room_beside(page, &near, room))
    }

    /// The same, next to a box instead of a layer.
    #[must_use]
    pub fn room_beside(&self, page: Id, near: &Rect, room: &Room) -> (f64, f64) {
        let mut tops = self.page(page);
        let is_moving = |path: &Path| room.moving.contains(&path.first());
        tops.retain(|top| !is_moving(&top.node.path));
        let taken: Vec<Rect> = tops.iter().map(|top| top.node.bounds()).collect();
        let (x, y) = beside(near, room);
        let mut found = Rect::new(x, y, room.w, room.h);
        // Each step leaves one of them behind for good, so this ends.
        while let Some(other) = taken
            .iter()
            .find(|taken| is_too_close(taken, &found, room.gap))
        {
            let (x, y) = beside(other, room);
            match room.side {
                Side::Right | Side::Left => found.x = x,
                Side::Below | Side::Above => found.y = y,
            }
        }
        // Whole numbers read better, and screens stay sharp.
        (found.x.round(), found.y.round())
    }
}

/// The place next to a box, lined up with its top or left side.
fn beside(other: &Rect, room: &Room) -> (f64, f64) {
    match room.side {
        Side::Right => ((other.right() + room.gap).ceil(), other.y),
        Side::Left => ((other.x - room.gap - room.w).floor(), other.y),
        Side::Below => (other.x, (other.bottom() + room.gap).ceil()),
        Side::Above => (other.x, (other.y - room.gap - room.h).floor()),
    }
}

fn is_too_close(taken: &Rect, found: &Rect, gap: f64) -> bool {
    // What only just touches is far enough.
    let gap = (gap - 0.01).max(0.0);
    let around = taken.grown(gap);
    // Something without a size is still in the way.
    found.x < around.right().max(around.x + 0.01)
        && around.x < found.right().max(found.x + 0.01)
        && found.y < around.bottom().max(around.y + 0.01)
        && around.y < found.bottom().max(found.y + 0.01)
}

#[cfg(test)]
#[path = "space_tests.rs"]
mod tests;
