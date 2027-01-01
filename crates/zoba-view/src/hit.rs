//
//  Zoba
//  hit.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Which layers are at a point.

use std::sync::Arc;

use zoba_doc::Shape;
use zoba_draw::Artist;
use zoba_file::{Id, Path};

use crate::{Laid, Studio, View, laid::Placed};

impl View {
    /// The layers at a point of a page, from the one on the page itself to
    /// the innermost, where several are drawn over each other the topmost.
    /// `near` is how far off a thin line may be missed. Locked layers are
    /// never hit, and what a mask or a frame hides isn't either.
    #[must_use]
    pub fn at(&self, page: Id, at: (f64, f64), near: f64) -> Vec<Path> {
        self.under(page, at, near, &|_| false)
    }

    /// The same as if the layers that `skip` picks weren't there.
    #[must_use]
    pub fn under(
        &self,
        page: Id,
        (x, y): (f64, f64),
        near: f64,
        skip: &(dyn Fn(&Path) -> bool + Sync),
    ) -> Vec<Path> {
        let tops = self.page(page);
        let is_close = |top: &&Arc<Laid>| {
            let around = top.reach.union(&top.node.bounds());
            around.grown(near + 0.01).holds(x, y)
        };
        let close: Vec<_> = tops.iter().rev().filter(is_close).collect();
        if close.is_empty() {
            return Vec::new();
        }
        self.studio().draw(|artist| {
            let mut search = Search {
                artist,
                at: (x, y),
                near,
                skip,
                plays: false,
                chain: Vec::new(),
            };
            for top in close {
                if search.hit(top.placed()) {
                    search.chain.reverse();
                    break;
                }
            }
            search.chain
        })
    }
}

impl Laid {
    /// The layers at a point of the page, from this one to the innermost, as
    /// somebody hits them who plays the page. Empty when it isn't hit.
    #[must_use]
    pub fn touched(&self, studio: &Studio, at: (f64, f64)) -> Vec<Path> {
        studio.draw(|artist| {
            let mut search = Search {
                artist,
                at,
                near: 0.0,
                skip: &|_| false,
                plays: true,
                chain: Vec::new(),
            };
            search.hit(self.placed());
            search.chain.reverse();
            search.chain
        })
    }
}

/// Looks for what is at a point.
struct Search<'a> {
    artist: &'a mut Artist,
    at: (f64, f64),
    near: f64,
    skip: &'a (dyn Fn(&Path) -> bool + Sync),
    /// Whether it is about what a click does while the page is played. Locked
    /// layers count then, and what leads somewhere is hit anywhere in its box.
    plays: bool,
    /// What is hit, the innermost first.
    chain: Vec<Path>,
}

impl Search<'_> {
    fn hit(&mut self, placed: Placed<'_>) -> bool {
        let node = placed.node;
        if node.locked && !self.plays || node.opacity <= 0.0 || (self.skip)(&node.path) {
            return false;
        }
        let Some(back) = placed.way.back() else {
            return false;
        };
        let (x, y) = back.apply(self.at.0, self.at.1);
        let is_in_box = placed.own().holds(x, y);
        if node.clip && !is_in_box {
            return false;
        }
        let is_hit = self.inside(placed)
            || self.artist.touches(node, x, y, self.near * back.scale())
            || self.plays && is_in_box && node.go.is_some()
            // A screen can be picked up anywhere, even where it is empty.
            || placed.parent.is_none() && is_in_box && !node.children.is_empty();
        if is_hit {
            self.chain.push(node.path.clone());
        }
        is_hit
    }

    /// The same for what is inside a layer, the topmost first.
    fn inside(&mut self, placed: Placed<'_>) -> bool {
        // What a script draws, and shapes joined into one, aren't there by
        // themselves.
        if matches!(
            placed.node.shape,
            Shape::Script { .. } | Shape::Group { combine: Some(_) }
        ) {
            return false;
        }
        let all: Vec<Placed<'_>> = placed.children().collect();
        // Everything after a mask is only seen through it.
        let mut shown = all.len();
        for (index, child) in all.iter().enumerate() {
            let is_seen_through = !child.node.mask
                || child.way.back().is_some_and(|back| {
                    let (x, y) = back.apply(self.at.0, self.at.1);
                    self.artist.encloses(child.node, x, y)
                });
            if !is_seen_through {
                shown = index;
                break;
            }
        }
        all[..shown].iter().rev().any(|child| self.hit(*child))
    }
}

#[cfg(test)]
#[path = "hit_tests.rs"]
mod tests;
