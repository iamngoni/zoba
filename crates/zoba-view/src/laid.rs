//
//  Zoba
//  laid.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A layer on a page with everything in it, laid out.

use std::{collections::BTreeSet, ops::ControlFlow, sync::Arc};

use zoba_doc::{Document, Node, Rect, Resolver, Trouble, Used};
use zoba_draw::{Artist, families};
use zoba_file::{Id, Path};
use zoba_layout::place;
use zoba_script::{ScriptNote, Scripted, Scripts};

use crate::{Affine, check::Kept};

/// A layer on a page with everything in it, laid out.
#[derive(Debug)]
pub struct Laid {
    /// The layer. Everything in it knows its place.
    pub node: Node,
    /// What it was made from.
    pub used: Used,
    /// What it refers to that isn't there.
    pub troubles: Vec<Trouble>,
    /// What there is to know about the scripts in it.
    pub notes: Vec<ScriptNote>,
    /// How far it reaches on the page when it is drawn, shadows included.
    pub reach: Rect,
    /// The font families its text asks for.
    pub families: BTreeSet<Arc<str>>,
    /// The fonts there were when it was laid out.
    pub(crate) fonts: u64,
    /// What looks wrong in it, once somebody has asked.
    pub(crate) kept: Kept,
}

/// A node in its place on the page.
#[derive(Clone, Copy, Debug)]
pub struct Placed<'a> {
    /// The node.
    pub node: &'a Node,
    /// The way from its own space to the page's.
    pub way: Affine,
    /// The node it is in, unless it is on the page itself.
    pub parent: Option<&'a Node>,
}

impl Placed<'_> {
    /// Its box in its own space.
    #[must_use]
    pub const fn own(&self) -> Rect {
        Rect::new(0.0, 0.0, self.node.rect.w, self.node.rect.h)
    }

    /// The upright box around it on the page.
    #[must_use]
    pub fn bounds(&self) -> Rect {
        self.way.around(&self.own())
    }

    /// Its corners on the page, clockwise from its own top left.
    #[must_use]
    pub fn corners(&self) -> [(f64, f64); 4] {
        self.way.corners(&self.own())
    }
}

impl Laid {
    /// Lays out a layer on a page. `None` when it is hidden or isn't there.
    pub(crate) fn new(
        doc: &Document,
        id: Id,
        artist: &mut Artist,
        scripts: &Scripts,
        fonts: u64,
    ) -> Option<Self> {
        let mut resolver = Resolver::new(doc);
        let mut node = resolver.resolve(id)?;
        scripts.draw_ahead(std::slice::from_ref(&node));
        let mut ruler = Scripted::new(artist, scripts);
        place(&mut node, &mut ruler);
        let mut used = resolver.used;
        used.add(ruler.used);
        let notes = ruler.notes;
        let mut asked = BTreeSet::new();
        node.walk(&mut |node| asked.extend(families(node)));
        Some(Self {
            reach: artist.reach(&node),
            node,
            used,
            troubles: resolver.troubles,
            notes,
            families: asked,
            fonts,
            kept: Kept::default(),
        })
    }

    /// Itself, in its place.
    #[must_use]
    pub fn placed(&self) -> Placed<'_> {
        Placed {
            node: &self.node,
            way: Affine::of(&self.node),
            parent: None,
        }
    }

    /// Something in it, or itself, by its path.
    #[must_use]
    pub fn find(&self, path: &Path) -> Option<Placed<'_>> {
        let mut found = None;
        let _ = visit(self.placed(), &mut |placed| {
            if placed.node.path == *path {
                found = Some(placed);
                return ControlFlow::Break(());
            }
            ControlFlow::Continue(true)
        });
        found
    }

    /// Visits it and everything in it, parents first and the lowest first.
    /// `visit` says whether to go into the node.
    pub fn walk<'a>(&'a self, look: &mut impl FnMut(Placed<'a>) -> bool) {
        let _ = visit(self.placed(), &mut |placed| {
            ControlFlow::Continue(look(placed))
        });
    }
}

/// Goes through a node and everything in it, until `look` has seen enough.
fn visit<'a>(
    placed: Placed<'a>,
    look: &mut impl FnMut(Placed<'a>) -> ControlFlow<(), bool>,
) -> ControlFlow<()> {
    if look(placed)? {
        for child in children(placed) {
            visit(child, look)?;
        }
    }
    ControlFlow::Continue(())
}

/// What is directly in a node, the lowest first.
pub(crate) fn children(placed: Placed<'_>) -> impl DoubleEndedIterator<Item = Placed<'_>> {
    let (x, y) = placed.node.origin;
    let inside = placed.way.after(&Affine::moved(x, y));
    placed.node.children.iter().map(move |node| Placed {
        node,
        way: inside.after(&Affine::of(node)),
        parent: Some(placed.node),
    })
}

#[cfg(test)]
#[path = "laid_tests.rs"]
mod tests;
