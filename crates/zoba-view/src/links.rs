//
//  Zoba
//  links.rs
//
//  Created by Ngonidzashe Mangudya on 02/01/2027.
//  Copyright (c) 2027 Codecraft Solutions.
//

//! The screens of a page, and where a click in them leads.

use std::{collections::HashSet, sync::Arc};

use serde_json::json;
use zoba_doc::{Document, Draft, Rect, Shape};
use zoba_file::{Go, Id, JsonMap, Path, Refs, Theme};

use crate::{
    Laid, Placed, View, Views,
    check::{Finding, Problem},
    rows,
};

/// Something in a screen that can be clicked.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    /// The layer.
    pub path: Path,
    /// What a click on it does.
    pub go: Arc<Go>,
    /// The upright box around it on the page.
    pub area: Rect,
}

/// What links lead to.
#[derive(Default)]
struct Targets(HashSet<Id>);

impl Refs for Targets {
    fn screen(&mut self, id: Id) -> Option<Id> {
        self.0.insert(id);
        None
    }
}

impl Laid {
    /// Whether it is something to work on and to show, rather than a thing
    /// that lies on the page.
    #[must_use]
    pub fn is_screen(&self) -> bool {
        matches!(self.node.shape, Shape::Frame)
            && self.node.of.is_none()
            && !self.node.children.is_empty()
    }

    /// Everything in it that can be clicked, the lowest first.
    #[must_use]
    pub fn links(&self) -> Vec<Link> {
        let mut found = Vec::new();
        self.walk(&mut |placed: Placed<'_>| {
            found.extend(placed.node.go.as_ref().map(|go| Link {
                path: placed.node.path.clone(),
                go: Arc::clone(go),
                area: placed.bounds(),
            }));
            true
        });
        found
    }

    /// The use of a component that changes when something in it says so: the
    /// layer itself, or the nearest around it.
    #[must_use]
    pub fn use_around(&self, path: &Path) -> Option<Path> {
        let line = self.line(path);
        let around = line.iter().rev().map(|placed| placed.node);
        let mut uses = around.filter(|node| node.of.is_some());
        uses.next().map(|node| node.path.clone())
    }
}

/// What a use shows after a click that wants it to show `to`. `now` is what
/// clicks have made of it so far, and `None` is the way it is in the design. A
/// use that leads to what it shows already turns back, like a switch.
#[must_use]
pub fn turn(now: Option<&Theme>, to: &Theme, is_its_own: bool) -> Option<Theme> {
    match now {
        Some(now) if is_its_own && to.holds_in(now) => None,
        Some(now) => Some(now.with(to)),
        None => Some(to.clone()),
    }
}

impl Views {
    /// A design in which uses of components show other variants. Those that
    /// can't are taken out of `turned`.
    pub fn turned(&self, doc: &Document, turned: &mut Vec<(Path, Theme)>) -> Arc<View> {
        let mut draft = Draft::new(doc);
        turned.retain(|(path, theme)| {
            let all = theme.0.iter();
            let all = all.map(|(axis, value)| (axis.to_string(), json!(**value)));
            let keys =
                JsonMap::from_iter([("variant".to_owned(), all.collect::<JsonMap>().into())]);
            draft.update(path, &keys).is_ok()
        });
        self.of(&draft.finish().0)
    }
}

/// Whether a layer is a component. Those lie beside the screens to be used,
/// and not to be shown.
fn is_part(doc: &Document, id: Id) -> bool {
    let layer = doc.layer(id);
    layer.is_some_and(|own| own.is_component() || own.has_variants())
}

impl View {
    /// The screens of a page that can be shown one after another, in the
    /// order one reads them.
    #[must_use]
    pub fn screens(&self, page: Id) -> Vec<Id> {
        let tops = self.page(page);
        let is_shown = |laid: &&Arc<Laid>| {
            laid.is_screen() && !laid.node.locked && !is_part(self.doc(), laid.node.path.first())
        };
        let screens: Vec<&Arc<Laid>> = tops.iter().filter(is_shown).collect();
        let boxes: Vec<Rect> = screens.iter().map(|laid| laid.node.bounds()).collect();
        let order = rows(&boxes).into_iter().flatten();
        order.map(|at| screens[at].node.path.first()).collect()
    }

    /// Whether a click can lead to a layer: it is there, lies directly on a
    /// page, and isn't hidden.
    #[must_use]
    pub fn can_show(&self, id: Id) -> bool {
        self.doc().is_screen(id) && self.top(id).is_some()
    }

    /// Whether a layer is made to be led to: a frame or a use of a component
    /// that can be shown, and not a component that lies there to be used.
    #[must_use]
    pub fn is_for_showing(&self, id: Id) -> bool {
        let top = self.top(id);
        let is_made_so =
            top.is_some_and(|own| matches!(own.node.shape, Shape::Frame) || own.node.of.is_some());
        is_made_so && self.can_show(id) && !is_part(self.doc(), id)
    }

    /// Whether a layer is a component, or is drawn in one.
    fn is_in_part(&self, id: Id) -> bool {
        let doc = self.doc();
        is_part(doc, id) || doc.above(id).any(|own| is_part(doc, own.id))
    }

    /// What is wrong with links from and to `tops`.
    pub(crate) fn check_links(&self, tops: &[Id], found: &mut Vec<Finding>) {
        let all = self.tops(tops);
        for laid in &all {
            for link in laid.links() {
                let problem = match &*link.go {
                    Go::To { screen, .. } if !self.can_show(*screen) => Problem::NoScreen(*screen),
                    // In a component it is for the uses of that.
                    Go::Show(_)
                        if laid.use_around(&link.path).is_none()
                            && !self.is_in_part(link.path.first()) =>
                    {
                        Problem::NothingToShow
                    }
                    _ => continue,
                };
                let node = laid.find(&link.path).map(|placed| placed.node);
                found.extend(node.map(|node| Finding::new(node, problem)));
            }
        }
        let mut targets = Targets::default();
        for layer in self.doc().layers() {
            layer.map_refs(&mut targets);
        }
        for page in self.doc().pages() {
            let screens = self.screens(page.id);
            if !screens.iter().any(|id| tops.contains(id)) {
                continue;
            }
            let laid = self.tops(&screens);
            let links: Vec<Vec<Link>> = laid.iter().map(|laid| laid.links()).collect();
            let leads = |link: &Link| match &*link.go {
                Go::To { screen, .. } => self.can_show(*screen),
                Go::Back | Go::Next { .. } => true,
                Go::Show(_) => false,
            };
            // Nobody clicks through slides.
            if !links.iter().flatten().any(leads) {
                continue;
            }
            for (at, laid) in laid.iter().enumerate() {
                if !tops.contains(&screens[at]) {
                    continue;
                }
                let follows = at > 0
                    && links[at - 1]
                        .iter()
                        .any(|link| matches!(*link.go, Go::Next { .. }));
                if at > 0 && !follows && !targets.0.contains(&screens[at]) {
                    found.push(Finding::new(&laid.node, Problem::NoWayIn));
                }
                if !links[at].iter().any(leads) {
                    found.push(Finding::new(&laid.node, Problem::NoWayOut));
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "links_tests.rs"]
mod tests;
