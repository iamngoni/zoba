//
//  Zoba
//  turned.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Layers that are turned or mirrored.
//!
//! Pen turns a node about its top-left corner and mirrors it across its left
//! or top edge, so a turned node isn't where its `x` and `y` say. Zoba does
//! both about the middle. Moving from one to the other takes the node's size,
//! which some nodes only have once they are laid out.

use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use zoba_doc::{Document, Node, Resolver};
use zoba_file::{File, Id, Key, Real, Value};
use zoba_layout::{Measure, place};

use crate::world::World;

/// How a node is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Turned {
    pub x: f64,
    pub y: f64,
    /// Degrees, the way Pen counts them: against the clock.
    pub degrees: f64,
    /// Whether it is mirrored across, and down.
    pub flip: (bool, bool),
}

/// A turned layer whose size isn't known yet.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Waiting {
    pub file: usize,
    pub layer: Id,
    pub turned: Turned,
}

/// Where a layer goes to cover what the node did, now that it is turned about
/// its middle. `corner` is where its box starts, from where its `x` and `y`
/// are: only a group's box starts anywhere else.
pub(crate) fn upright(turned: &Turned, corner: (f64, f64), size: (f64, f64)) -> (f64, f64) {
    let middle = (corner.0 + size.0 / 2.0, corner.1 + size.1 / 2.0);
    let across = if turned.flip.0 { -middle.0 } else { middle.0 };
    let down = if turned.flip.1 { -middle.1 } else { middle.1 };
    let (sin, cos) = turned.degrees.to_radians().sin_cos();
    (
        turned.x + across * cos + down * sin - middle.0,
        turned.y - across * sin + down * cos - middle.1,
    )
}

/// Lays out what is still waiting for a size, and puts it where it goes.
pub(crate) fn settle(
    made: &mut [(String, File)],
    world: &World,
    waiting: &[Waiting],
    measure: &mut dyn Measure,
) {
    if waiting.is_empty() {
        return;
    }
    let docs = linked(made, world);
    for (file, (_, made)) in made.iter_mut().enumerate() {
        let doc = &docs[file];
        let mut resolver = Resolver::new(doc);
        let mut placed: HashMap<Id, Option<Node>> = HashMap::new();
        for waiting in waiting.iter().filter(|waiting| waiting.file == file) {
            let top = doc.above(waiting.layer).last();
            let top = top.map_or(waiting.layer, |layer| layer.id);
            let node = placed.entry(top).or_insert_with(|| {
                let mut node = resolver.resolve(top)?;
                place(&mut node, measure);
                Some(node)
            });
            // One that is hidden has no size, and can stay where it is.
            let found = node.as_ref().and_then(|node| inside(node, waiting.layer));
            let (corner, size) = found.map_or(((0.0, 0.0), (0.0, 0.0)), |node| {
                let corner = (-node.origin.0, -node.origin.1);
                (corner, (node.rect.w, node.rect.h))
            });
            let (x, y) = upright(&waiting.turned, corner, size);
            let layers = made.pages.iter_mut().flat_map(|page| &mut page.layers);
            for layer in layers.filter(|layer| layer.id == waiting.layer) {
                layer.set(Key::X, Value::Number(Real::clamped(x).into()));
                layer.set(Key::Y, Value::Number(Real::clamped(y).into()));
            }
        }
    }
}

/// The files as designs that know each other.
fn linked(made: &[(String, File)], world: &World) -> Vec<Arc<Document>> {
    let mut docs: Vec<Arc<Document>> = made
        .iter()
        .map(|(_, file)| Arc::new(Document::from_file(file.clone())))
        .collect();
    // Libraries come after what uses them.
    for file in (0..docs.len()).rev() {
        let links = &world.sources[file].libraries;
        if links.is_empty() {
            continue;
        }
        let known: BTreeMap<_, _> = links
            .iter()
            .map(|link| (link.name.as_str().into(), Arc::clone(&docs[link.file])))
            .collect();
        let mut doc = (*docs[file]).clone();
        doc.link(Arc::new(known));
        docs[file] = Arc::new(doc);
    }
    docs
}

fn inside(node: &Node, id: Id) -> Option<&Node> {
    if node.path.last() == id {
        return Some(node);
    }
    node.children.iter().find_map(|child| inside(child, id))
}

#[cfg(test)]
#[path = "turned_tests.rs"]
mod tests;
