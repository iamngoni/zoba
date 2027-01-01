//
//  Zoba
//  laid.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A layer on a page with everything in it, laid out.

use std::{collections::BTreeSet, ops::ControlFlow, sync::Arc};

use zoba_doc::{Document, Fill, Node, Rect, Resolver, Shape, Trouble, Used};
use zoba_draw::{Artist, families};
use zoba_file::{Color, Id, Path};
use zoba_layout::place;
use zoba_script::{ScriptNote, Scripted, Scripts};

use crate::{Affine, Studio, check::Kept};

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

impl<'a> Placed<'a> {
    /// What is directly in it, the lowest first.
    pub fn children(self) -> impl DoubleEndedIterator<Item = Self> + use<'a> {
        let (x, y) = self.node.origin;
        let inside = self.way.after(&Affine::moved(x, y));
        self.node.children.iter().map(move |node| Self {
            node,
            way: inside.after(&Affine::of(node)),
            parent: Some(self.node),
        })
    }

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

    /// The same somewhere else on the page.
    pub(crate) fn moved_to(&self, x: f64, y: f64) -> Self {
        let mut node = self.node.clone();
        (node.x, node.y) = (x, y);
        let place = (x - node.origin.0, y - node.origin.1);
        let by = (place.0 - node.rect.x, place.1 - node.rect.y);
        (node.rect.x, node.rect.y) = place;
        Self {
            node,
            used: self.used.clone(),
            troubles: self.troubles.clone(),
            notes: self.notes.clone(),
            reach: self.reach.moved(by.0, by.1),
            families: self.families.clone(),
            fonts: self.fonts,
            kept: Kept::default(),
        }
    }

    /// A box of one colour, for what lies between two screens.
    #[must_use]
    pub fn shade(area: Rect, color: Color) -> Self {
        let mut node = Node::new(Id::from_hash("shade").into(), "", Shape::Rect);
        node.rect = area;
        node.fills = Arc::from([Fill::from(color)]);
        Self::of(node, area, 0)
    }

    fn of(node: Node, reach: Rect, fonts: u64) -> Self {
        Self {
            node,
            used: Used::default(),
            troubles: Vec::new(),
            notes: Vec::new(),
            reach,
            families: BTreeSet::new(),
            fonts,
            kept: Kept::default(),
        }
    }

    /// A screen without what stays where it is while it scrolls, and each of
    /// those layers by itself, where it lies on the page. `None` when it has
    /// none.
    #[must_use]
    pub fn apart(&self, studio: &Studio) -> Option<(Self, Vec<Self>)> {
        let children = &self.node.children;
        if self.node.rotate != 0.0 || !children.iter().any(|child| child.stays) {
            return None;
        }
        let mut rest = self.node.clone();
        let (stays, scrolls) = std::mem::take(&mut rest.children)
            .into_iter()
            .partition(|child| child.stays);
        rest.children = scrolls;
        let (x, y) = (
            self.node.rect.x + self.node.origin.0,
            self.node.rect.y + self.node.origin.1,
        );
        let stays: Vec<Node> = stays;
        let stays = stays.into_iter().map(|mut node| {
            node.rect = node.rect.moved(x, y);
            let reach = studio.draw(|artist| artist.reach(&node));
            Self::of(node, reach, self.fonts)
        });
        Some((Self::of(rest, self.reach, self.fonts), stays.collect()))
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

    /// Whether it is drawn the same as another version of itself, wherever
    /// the two are on the page.
    #[must_use]
    pub(crate) fn looks_like(&self, other: &Self) -> bool {
        // Fonts that arrived since can look different in the same place.
        if self.fonts != other.fonts || self.node.children.len() != other.node.children.len() {
            return false;
        }
        let mut here = other.node.clone();
        here.name = Arc::clone(&self.node.name);
        (here.x, here.y) = (self.node.x, self.node.y);
        (here.rect.x, here.rect.y) = (self.node.rect.x, self.node.rect.y);
        here == self.node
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

    /// Something in it by its path, and everything around that, the outermost
    /// first. Empty when it isn't there.
    #[must_use]
    pub fn line(&self, path: &Path) -> Vec<Placed<'_>> {
        let mut line = Vec::new();
        follow(self.placed(), path, &mut line);
        line.reverse();
        line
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
        for child in placed.children() {
            visit(child, look)?;
        }
    }
    ControlFlow::Continue(())
}

/// Adds a node and those around it to `line`, the innermost first.
fn follow<'a>(placed: Placed<'a>, path: &Path, line: &mut Vec<Placed<'a>>) -> bool {
    let is_found =
        placed.node.path == *path || placed.children().any(|child| follow(child, path, line));
    if is_found {
        line.push(placed);
    }
    is_found
}

#[cfg(test)]
#[path = "laid_tests.rs"]
mod tests;
