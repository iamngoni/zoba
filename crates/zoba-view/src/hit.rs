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

use crate::{
    Laid, View,
    laid::{Placed, children},
};

impl View {
    /// The layers at a point of a page, from the one on the page itself to
    /// the innermost, where several are drawn over each other the topmost.
    /// `near` is how far off a thin line may be missed. Locked layers are
    /// never hit, and what a mask or a frame hides isn't either.
    #[must_use]
    pub fn at(&self, page: Id, (x, y): (f64, f64), near: f64) -> Vec<Path> {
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
            let mut chain = Vec::new();
            for top in close {
                if hit(artist, top.placed(), (x, y), near, &mut chain) {
                    chain.reverse();
                    break;
                }
            }
            chain
        })
    }
}

/// Adds what is hit to `chain`, the innermost first.
fn hit(
    artist: &mut Artist,
    placed: Placed<'_>,
    at: (f64, f64),
    near: f64,
    chain: &mut Vec<Path>,
) -> bool {
    let node = placed.node;
    if node.locked || node.opacity <= 0.0 {
        return false;
    }
    let Some(back) = placed.way.back() else {
        return false;
    };
    let (x, y) = back.apply(at.0, at.1);
    let is_in_box = placed.own().holds(x, y);
    if node.clip && !is_in_box {
        return false;
    }
    let is_hit = inside(artist, placed, at, near, chain)
        || artist.touches(node, x, y, near * back.scale())
        // A screen can be picked up anywhere, even where it is empty.
        || placed.parent.is_none() && is_in_box && !node.children.is_empty();
    if is_hit {
        chain.push(node.path.clone());
    }
    is_hit
}

/// The same for what is inside a layer, the topmost first.
fn inside(
    artist: &mut Artist,
    placed: Placed<'_>,
    at: (f64, f64),
    near: f64,
    chain: &mut Vec<Path>,
) -> bool {
    // What a script draws, and shapes joined into one, aren't there by
    // themselves.
    if matches!(
        placed.node.shape,
        Shape::Script { .. } | Shape::Group { combine: Some(_) }
    ) {
        return false;
    }
    let all: Vec<Placed<'_>> = children(placed).collect();
    // Everything after a mask is only seen through it.
    let hides = |child: &Placed<'_>| {
        child.node.mask
            && child.way.back().is_none_or(|back| {
                let (x, y) = back.apply(at.0, at.1);
                !artist.encloses(child.node, x, y)
            })
    };
    let shown = all.iter().position(hides).unwrap_or(all.len());
    all[..shown]
        .iter()
        .rev()
        .any(|child| hit(artist, *child, at, near, chain))
}

#[cfg(test)]
#[path = "hit_tests.rs"]
mod tests;
