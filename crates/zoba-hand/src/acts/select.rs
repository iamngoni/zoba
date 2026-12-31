//
//  Zoba
//  select.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Going from what is selected to something else.

use std::sync::Arc;

use serde_json::Value as Json;
use zoba_doc::{Rect, Shape};
use zoba_file::{Key, LayoutMode, Path, Ref};
use zoba_view::{View, rows};

use crate::{hand::Hand, landing::Landing, pick::is_screen, typing::words_in};

/// What layers can have in common.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Same {
    Fill,
    Border,
    Text,
    Effects,
    Component,
}

impl Same {
    /// The keys that have to be the same.
    const fn keys(self) -> &'static [Key] {
        match self {
            Self::Fill => &[Key::Fill],
            Self::Border => &[Key::Stroke],
            Self::Text => &[
                Key::Font,
                Key::FontSize,
                Key::Weight,
                Key::Italic,
                Key::LineHeight,
                Key::Tracking,
                Key::Raise,
                Key::Case,
            ],
            Self::Effects => &[Key::Effects],
            Self::Component => &[Key::Of],
        }
    }
}

/// What a layer is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Holder {
    Page,
    Layer(Path),
}

impl Holder {
    /// The layer, unless it is the page.
    pub(super) fn layer(self) -> Option<Path> {
        match self {
            Self::Page => None,
            Self::Layer(path) => Some(path),
        }
    }
}

/// What a layer is in, when it is shown.
pub(super) fn holder_of(view: &View, path: &Path) -> Option<Holder> {
    let laid = view.holder(path)?;
    let parent = laid.find(path)?.parent;
    Some(parent.map_or(Holder::Page, |parent| Holder::Layer(parent.path.clone())))
}

/// What is directly in a layer, or on the page, in the order one reads it.
/// Locked layers are left out, because only the list of layers reaches those.
fn inside(view: &View, page: zoba_file::Id, holder: Option<&Path>) -> Vec<Path> {
    let mut found: Vec<(Path, Rect)> = Vec::new();
    let mut flows = false;
    match holder {
        None => {
            let tops = view.page(page);
            let tops = tops.iter().filter(|laid| !laid.node.locked);
            found.extend(tops.map(|laid| (laid.node.path.clone(), laid.node.bounds())));
        }
        Some(holder) => {
            let laid = view.holder(holder);
            let Some(placed) = laid.as_ref().and_then(|laid| laid.find(holder)) else {
                return Vec::new();
            };
            flows = placed.node.layout.mode != LayoutMode::Free;
            let children = placed.children().filter(|child| !child.node.locked);
            found.extend(children.map(|child| (child.node.path.clone(), child.bounds())));
        }
    }
    if flows {
        return found.into_iter().map(|(path, _)| path).collect();
    }
    let boxes: Vec<Rect> = found.iter().map(|(_, own)| *own).collect();
    let order = rows(&boxes).into_iter().flatten();
    order.map(|at| found[at].0.clone()).collect()
}

/// The screens of a page, in the order one reads them.
pub(crate) fn screens(view: &View, page: zoba_file::Id) -> Vec<Path> {
    let mut all = inside(view, page, None);
    all.retain(|path| view.holder(path).is_some_and(|laid| is_screen(&laid)));
    all
}

/// The one so many places further on, from the start again after the last.
pub(crate) fn onward<T>(all: &[T], from: Option<usize>, by: isize) -> Option<&T> {
    let count = isize::try_from(all.len()).ok().filter(|count| *count > 0)?;
    let from = from.and_then(|from| isize::try_from(from).ok());
    let to = match from {
        Some(from) => (from + by).rem_euclid(count),
        None if by > 0 => 0,
        None => count - 1,
    };
    all.get(usize::try_from(to).ok()?)
}

impl Hand {
    /// What the selected layers are in, each only once.
    fn holders(&self) -> Vec<Option<Path>> {
        let view = self.view();
        let mut holders: Vec<Option<Path>> = Vec::new();
        for holder in self.picked.iter().filter_map(|path| holder_of(view, path)) {
            let holder = holder.layer();
            if !holders.contains(&holder) {
                holders.push(holder);
            }
        }
        if holders.is_empty() {
            holders.push(None);
        }
        holders
    }

    /// Everything that is in the same place as what is selected.
    fn beside(&self) -> Vec<Path> {
        let holders = self.holders();
        let all = holders
            .iter()
            .flat_map(|holder| inside(self.view(), self.page, holder.as_ref()));
        all.collect()
    }

    pub(super) fn select_all(&mut self) {
        self.picked = self.beside();
    }

    pub(super) fn select_rest(&mut self) {
        let mut rest = self.beside();
        rest.retain(|path| !self.picked.contains(path));
        self.picked = rest;
    }

    /// Goes one further in. In a text that is typing, and in a path its
    /// points. Once those are done, it goes back to the whole path.
    pub(super) fn select_inside(&mut self) {
        if self.points.is_some() || self.coat().is_some() {
            self.stop_points();
            self.stop_coat();
            return;
        }
        let view = Arc::clone(self.view());
        if let [only] = &self.picked[..]
            && let only = only.clone()
            && let Some(laid) = view.holder(&only)
            && laid
                .find(&only)
                .is_some_and(|own| words_in(own.node).is_some())
        {
            self.write_in(&only);
            return;
        }
        if let [only] = &self.picked[..]
            && let only = only.clone()
            && (self.crop(&only) || self.edit_points(&only))
        {
            return;
        }
        let all = self.picked.iter();
        let inner: Vec<Path> = all
            .flat_map(|path| inside(&view, self.page, Some(path)))
            .collect();
        if !inner.is_empty() {
            self.picked = inner;
        }
    }

    /// Goes one further out.
    pub(super) fn select_around(&mut self) {
        if self.is_in_points() || self.coat().is_some() {
            self.stop_points();
            self.stop_coat();
            return;
        }
        let mut outer: Vec<Path> = self.holders().into_iter().flatten().collect();
        outer.dedup();
        if !outer.is_empty() {
            self.stop_typing();
            self.picked = outer;
        }
    }

    /// Goes to the next one, or the one before.
    pub(super) fn select_beside(&mut self, by: isize) {
        let all = self.beside();
        let last = self.picked.last();
        let at = last.and_then(|last| all.iter().position(|path| path == last));
        if let Some(next) = onward(&all, at, by).cloned() {
            self.stop_typing();
            self.bring_into_view(&next);
            self.picked = vec![next];
        }
    }

    /// Everything on the page that looks the same in some way.
    pub(super) fn select_same(&mut self, same: Same) {
        let doc = self.view().doc();
        let look = |path: &Path| -> Vec<Option<Json>> {
            if same == Same::Component {
                // The use says so, and not what it shows.
                let of = match path.as_id().and_then(|id| doc.layer(id)) {
                    Some(layer) => layer.to_json().get("of").cloned(),
                    None => self.shows(path).map(|of| of.to_string().into()),
                };
                return vec![of];
            }
            let layer = self.layer_keys(path);
            let keys = same.keys().iter();
            keys.map(|key| layer.get(key.name()).cloned()).collect()
        };
        let is_text = |path: &Path| {
            let layer = doc.layer(path.last());
            layer.is_some_and(|layer| layer.kind == zoba_file::Kind::Text)
        };
        // What has none of it has nothing in common, except that letters
        // always look like something.
        let wanted: Vec<_> = self
            .picked
            .iter()
            .filter(|path| same != Same::Text || is_text(path))
            .map(&look)
            .filter(|look| same == Same::Text || look.iter().any(Option::is_some))
            .collect();
        if wanted.is_empty() {
            return;
        }
        let mut found = Vec::new();
        doc.walk(&self.page.into(), &mut |layer, _| {
            if layer.is_on(Key::Hidden) || layer.is_on(Key::Locked) {
                return false;
            }
            let path = Path::from(layer.id);
            if (same != Same::Text || is_text(&path)) && wanted.contains(&look(&path)) {
                found.push(path);
            }
            true
        });
        for path in &self.picked {
            if !found.contains(path) {
                found.push(path.clone());
            }
        }
        self.picked = found;
    }

    /// Shows the next screen on the page, or the one before.
    pub(super) fn show_screen(&mut self, by: isize) {
        let view = Arc::clone(self.view());
        let screens = screens(&view, self.page);
        // From the one that is selected, or else the one in the middle.
        let middle = self.camera.page((self.size.0 / 2.0, self.size.1 / 2.0));
        let now = self
            .picked
            .first()
            .map(zoba_file::Path::first)
            .or_else(|| {
                let there =
                    Landing::at(&view, self.page, middle, &crate::landing::Cargo::default());
                Some(there.into.first())
            })
            .and_then(|own| screens.iter().position(|path| path.first() == own));
        if let Some(next) = onward(&screens, now, by).cloned() {
            self.stop_typing();
            self.picked = vec![next];
            self.show_picked();
        }
    }

    /// The component a use shows.
    fn shows(&self, path: &Path) -> Option<Ref> {
        let laid = self.view().holder(path)?;
        laid.find(path)?.node.of.clone()
    }

    /// Goes to the component that something shows, wherever that is.
    pub(super) fn go_to_component(&mut self) {
        let doc = self.view().doc();
        let Some(of) = self.picked.iter().find_map(|path| self.shows(path)) else {
            return;
        };
        let there = (of.library.is_none())
            .then(|| doc.page_of(of.id).map(|page| (page, of.id)))
            .flatten();
        let Some((page, id)) = there else {
            self.told("It is in another file");
            return;
        };
        self.turn_to(page);
        self.stop_typing();
        self.picked = vec![id.into()];
        self.show_picked();
    }

    /// Whether everything that is selected is words.
    pub(super) fn is_words(&self, path: &Path) -> bool {
        let laid = self.view().holder(path);
        laid.is_some_and(|laid| {
            laid.find(path)
                .is_some_and(|own| matches!(own.node.shape, Shape::Text(_)))
        })
    }
}

#[cfg(test)]
#[path = "select_tests.rs"]
mod tests;
