//
//  Zoba
//  panel.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What the panels beside the canvas ask for: other keys for each layer, a
//! place and size in numbers, another name, and another place in the list.

use std::sync::Arc;

use serde_json::Value as Json;
use zoba_doc::{At, Draft, EditError, Rect};
use zoba_file::{JsonMap, Path};

use super::style::Trying;
use crate::{
    drag::{Part, settled},
    hand::{Deed, Hand},
    landing::{Cargo, Landing},
};

impl Hand {
    /// Changes keys of layers, of each its own. `thing` says what they are,
    /// such as "the width".
    pub fn set_each(&mut self, thing: &str, each: &[(Path, JsonMap)]) {
        if let (Some(typing), [(path, keys)]) = (&self.typing, each)
            && typing.path == *path
        {
            // They are for the words that are selected.
            let keys = keys.clone();
            self.set(thing, &keys);
            return;
        }
        if each.is_empty() {
            return;
        }
        let what = self.changed(thing, each);
        let each = self.dressed(each);
        self.change(what, |draft, _| update_all(draft, &each));
    }

    /// Shows what they would look like with other keys, until
    /// [`Self::keep_tried`] or the next try.
    pub fn try_each(&mut self, thing: &str, each: &[(Path, JsonMap)]) {
        if let (Some(typing), [(path, keys)]) = (&self.typing, each)
            && typing.path == *path
        {
            let keys = keys.clone();
            self.try_set(thing, &keys);
            return;
        }
        let what = self.changed(thing, each);
        let each = self.dressed(each);
        self.try_with(what, |draft, _| update_all(draft, &each));
    }

    /// Puts layers where these boxes are, as large as they are. A box is in
    /// the space of what its layer is in, and is what the layer has before it
    /// is turned.
    pub fn put_at(&mut self, to: &[(Path, Rect)]) {
        if to.is_empty() {
            return;
        }
        let what = self.put_what(to);
        let parts = self.parts_for(to);
        self.change(what, |draft, _| put_all(draft, &parts));
    }

    /// Shows what that would look like, until [`Self::keep_tried`] or the next
    /// try.
    pub fn try_put_at(&mut self, to: &[(Path, Rect)]) {
        let what = self.put_what(to);
        let parts = self.parts_for(to);
        self.try_with(what, |draft, _| put_all(draft, &parts));
    }

    fn parts_for(&self, to: &[(Path, Rect)]) -> Vec<(Part, Rect)> {
        // While something is tried, each try starts from what was there.
        let base = self.trying.as_ref().map(|trying| &trying.base.view);
        let view = base.unwrap_or_else(|| self.view());
        to.iter()
            .filter_map(|(path, rect)| Some((Part::new(view, self.page, path)?, *rect)))
            .collect()
    }

    fn changed(&self, thing: &str, each: &[(Path, JsonMap)]) -> String {
        let paths: Vec<Path> = each.iter().map(|(path, _)| path.clone()).collect();
        format!("Changed {thing} of {}", self.called(&paths))
    }

    fn put_what(&self, to: &[(Path, Rect)]) -> String {
        let paths: Vec<Path> = to.iter().map(|(path, _)| path.clone()).collect();
        let is_moved = self.parts_for(to).iter().all(|(part, rect)| {
            let own = part.node().rect;
            is_same(own.w, rect.w) && is_same(own.h, rect.h)
        });
        let did = if is_moved { "Moved" } else { "Resized" };
        format!("{did} {}", self.called(&paths))
    }

    /// Shows a change that somebody may still take back or change further.
    pub(super) fn try_with(
        &mut self,
        what: String,
        change: impl FnOnce(&mut Draft, &zoba_view::Views) -> Result<(), EditError>,
    ) {
        if self.drag.is_some() {
            return;
        }
        let trying = self.trying.take().unwrap_or_else(|| Trying {
            base: self.base(),
            what,
        });
        match self.attempt(&trying.base, change) {
            Ok(()) => self.trying = Some(trying),
            Err(why) => self.refuse(&why),
        }
    }

    /// Gives a layer another name. Without any words it is called by what is
    /// in it again.
    pub fn name(&mut self, path: &Path, name: &str) {
        let name = name.trim();
        let called = self.called(std::slice::from_ref(path));
        let (what, name) = if name.is_empty() {
            (format!("Took the name of {called} away"), Json::Null)
        } else {
            (format!("Renamed {called} to {name}"), name.into())
        };
        let keys = JsonMap::from_iter([("name".to_owned(), name)]);
        self.change(what, |draft, _| draft.update(path, &keys));
    }

    /// Makes a change that isn't about what is selected, such as one of the
    /// variables. Says whether it could be made.
    pub fn edit(
        &mut self,
        what: impl Into<Arc<str>>,
        change: impl FnOnce(&mut Draft) -> Result<(), EditError>,
    ) -> bool {
        self.change(what, |draft, _| change(draft))
    }

    /// Shows what such a change would come to, until [`Self::keep_tried`] or
    /// the next try.
    pub fn try_edit(
        &mut self,
        what: impl Into<String>,
        change: impl FnOnce(&mut Draft) -> Result<(), EditError>,
    ) {
        self.try_with(what.into(), |draft, _| change(draft));
    }

    /// Uses the components and variables of another design from now on. `file`
    /// is where that is, seen from this one. The library is called like it.
    pub fn use_library(&mut self, file: &str) -> bool {
        let libraries = self.view().doc().libraries();
        if let Some(own) = libraries.iter().find(|own| *own.file == *file) {
            let words = format!("This design uses that already. It is called {}.", own.name);
            self.tell(Deed::Told(words));
            return false;
        }
        let stem = file.rsplit('/').next().unwrap_or(file);
        let stem = stem.strip_suffix(".zob").unwrap_or(stem);
        let is_odd = |letter: char| letter == ':' || letter.is_whitespace();
        let words = stem.split(is_odd).filter(|word| !word.is_empty());
        let name = words.collect::<Vec<_>>().join("-");
        let name = if name.is_empty() { "library" } else { &name };
        let more = (2..).map(|count| format!("{name}-{count}"));
        let mut names = std::iter::once(name.to_owned()).chain(more);
        let is_free = |name: &String| !libraries.iter().any(|own| *own.name == **name);
        let name = names.find(is_free).unwrap_or_default();
        self.change(format!("Started using the library {name}"), |draft, _| {
            draft.add_library(&name, file)
        })
    }

    /// Takes a library out of another file from now on.
    pub fn move_library(&mut self, name: &str, file: &str) -> bool {
        let what = format!("Used another file for the library {name}");
        self.change(what, |draft, _| draft.move_library(name, file))
    }

    /// Moves what is selected into something else, or to another place in
    /// what it is in. On the page it stays where it is, unless a layout says
    /// where it goes.
    pub fn put_in(&mut self, into: &Path, at: At) {
        let mut picked = self.outer();
        let doc = self.view().doc().clone();
        picked.sort_by_cached_key(|path| doc.place_in_order(path.first()));
        let beside = match at {
            At::Before(id) | At::After(id) => Some(Path::from(id)),
            _ => None,
        };
        if picked.is_empty() || beside.is_some_and(|own| picked.contains(&own)) {
            return;
        }
        let is_on_page = into.as_id().is_some_and(|id| doc.page(id).is_some());
        let landing = if is_on_page {
            into.as_id().map(Landing::on_page)
        } else {
            Landing::into(self.view(), into, (0.0, 0.0), &Cargo::default())
        };
        let page = self.page;
        let view = Arc::clone(self.view());
        let what = format!("Moved {}", self.called(&picked));
        self.change(what, |draft, _| {
            let mut at = at;
            for path in &picked {
                draft.move_to(path, into, at)?;
                // Those that aren't shown have no place to keep.
                if let Some(landing) = &landing
                    && let Some(part) = Part::new(&view, page, path)
                    && part.parent != *into
                {
                    draft.update(path, &settled(&part, landing, (0.0, 0.0)))?;
                }
                if !matches!(at, At::Before(_) | At::End) {
                    at = At::After(path.last());
                }
            }
            Ok(())
        });
    }
}

fn is_same(one: f64, other: f64) -> bool {
    (one - other).abs() < 1e-6
}

fn put_all(draft: &mut Draft, parts: &[(Part, Rect)]) -> Result<(), EditError> {
    parts.iter().try_for_each(|(part, to)| {
        let own = part.node().rect;
        let resizes = (!is_same(own.w, to.w), !is_same(own.h, to.h));
        part.put(draft, to, resizes)
    })
}

pub(super) fn update_all(draft: &mut Draft, each: &[(Path, JsonMap)]) -> Result<(), EditError> {
    each.iter().try_for_each(|(path, keys)| {
        draft.update(path, keys)?;
        // The picture of a part may only be in its library.
        draft.bring_assets(path.first());
        Ok(())
    })
}

#[cfg(test)]
#[path = "panel_tests.rs"]
mod tests;
