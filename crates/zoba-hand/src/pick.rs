//
//  Zoba
//  pick.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Which layer a click means.
//!
//! Layers lie in layers, and a click hits all of them down to the innermost.
//! It means the one that is as deep as somebody already is: the first click
//! on a screen means what is directly on it, and once a layer in a card is
//! selected, a click on its neighbour means that neighbour. A double click
//! goes one deeper, and ⌘ goes all the way.

use zoba_doc::Shape;
use zoba_file::Path;
use zoba_view::{Laid, View};

/// The layers around each selected one, the outermost first.
pub(crate) fn around(view: &View, picked: &[Path]) -> Vec<Path> {
    let mut all = Vec::new();
    for path in picked {
        let Some(laid) = view.holder(path) else {
            continue;
        };
        let line = laid.line(path);
        let outer = line.len().saturating_sub(1);
        for placed in &line[..outer] {
            if !all.contains(&placed.node.path) {
                all.push(placed.node.path.clone());
            }
        }
    }
    all
}

/// Whether a layer directly on a page is something to work on, rather than a
/// thing to pick up.
pub(crate) fn is_screen(laid: &Laid) -> bool {
    matches!(laid.node.shape, Shape::Frame)
        && laid.node.of.is_none()
        && !laid.node.children.is_empty()
}

/// The layer a click means. `chain` has the layers it hits, the outermost
/// first.
pub(crate) fn meant(view: &View, chain: &[Path], picked: &[Path], deep: bool) -> Option<Path> {
    let last = chain.last()?;
    if deep {
        return Some(last.clone());
    }
    let around = around(view, picked);
    let beside = (1..chain.len())
        .rev()
        .find(|index| around.contains(&chain[index - 1]));
    if let Some(index) = beside {
        return Some(chain[index].clone());
    }
    let is_on_screen = view.holder(&chain[0]).is_some_and(|laid| is_screen(&laid));
    chain.get(usize::from(is_on_screen)).or(Some(last)).cloned()
}

/// The layer a double click means: one further in than the one it meant
/// before.
pub(crate) fn deeper(view: &View, chain: &[Path], picked: &[Path]) -> Option<Path> {
    let now = chain.iter().rposition(|path| picked.contains(path));
    match now {
        Some(index) => chain.get(index + 1).or_else(|| chain.last()).cloned(),
        None => meant(view, chain, picked, false),
    }
}

/// Those of some layers that aren't in another one of them. What happens to a
/// layer happens to everything in it anyway.
pub(crate) fn outermost(view: &View, picked: &[Path]) -> Vec<Path> {
    let is_inside = |path: &Path| {
        if let Some(laid) = view.holder(path) {
            let line = laid.line(path);
            if !line.is_empty() {
                let around = line[..line.len() - 1].iter();
                let mut around = around.map(|placed| &placed.node.path);
                return around.any(|outer| picked.contains(outer));
            }
        }
        // What isn't shown is still in something.
        let around = view.doc().above(path.first());
        let mut around = around.map(|layer| Path::from(layer.id));
        around.any(|outer| picked.contains(&outer))
            || picked
                .iter()
                .any(|outer| outer != path && path.starts_with(outer))
    };
    picked
        .iter()
        .filter(|path| !is_inside(path))
        .cloned()
        .collect()
}

#[cfg(test)]
#[path = "pick_tests.rs"]
mod tests;
