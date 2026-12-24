//
//  Zoba
//  view.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A design laid out, and the views that lead from one version to the next.
//!
//! Laying out a big design takes a while, and most changes matter to one
//! screen. So a view of the next version takes over every layer of the last
//! one that the change doesn't matter to. The rest are laid out when somebody
//! asks about them.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError},
    time::{Duration, Instant},
};

use zoba_doc::{Delta, Document, Used};
use zoba_file::{Bind, Id, Key, Path, Value};

use crate::{Laid, Studio};

/// One version of a design, laid out as far as somebody has asked.
#[derive(Debug)]
pub struct View {
    studio: Studio,
    doc: Document,
    /// The fonts there were when it was made.
    fonts: u64,
    /// The layers on its pages. `None` inside is one that isn't shown.
    tops: HashMap<Id, OnceLock<Option<Arc<Laid>>>>,
}

impl View {
    fn new(studio: &Studio, doc: &Document, before: Option<&Self>) -> Self {
        let fonts = studio.stock().fonts.version();
        let pages = doc.pages().iter();
        let ids = pages.flat_map(|page| doc.children(&page.id.into()));
        let mut tops: HashMap<Id, OnceLock<_>> = ids.map(|id| (*id, OnceLock::new())).collect();
        if let Some(before) = before.filter(|before| before.has_the_same_libraries(doc)) {
            let touched = Delta::between(&before.doc, doc).touched(&before.doc, doc);
            let nothing = Used::default();
            for (id, laid) in &before.tops {
                let (Some(laid), Some(own)) = (laid.get(), tops.get_mut(id)) else {
                    continue;
                };
                let used = laid.as_ref().map_or(&nothing, |laid| &laid.used);
                let is_set_well = laid.as_ref().is_none_or(|laid| laid.fonts == fonts);
                if !is_set_well || touched.matters_to(*id, used) {
                    continue;
                }
                let laid = match (laid, doc.layer(*id)) {
                    (Some(laid), Some(layer)) if touched.moved.contains(id) => {
                        let along = |key| match layer.get(key) {
                            Some(Value::Number(Bind::Is(place))) => place.get(),
                            _ => 0.0,
                        };
                        let moved = laid.moved_to(along(Key::X), along(Key::Y));
                        Some(Arc::new(moved))
                    }
                    _ => laid.clone(),
                };
                *own = OnceLock::from(laid);
            }
        }
        Self {
            studio: studio.clone(),
            doc: doc.clone(),
            fonts,
            tops,
        }
    }

    /// The designs behind a design's libraries can change without its own
    /// lines changing.
    fn has_the_same_libraries(&self, doc: &Document) -> bool {
        let (ours, theirs) = (self.doc.linked(), doc.linked());
        std::ptr::eq(ours, theirs)
            || ours.len() == theirs.len()
                && ours
                    .iter()
                    .zip(theirs)
                    .all(|(ours, theirs)| ours.0 == theirs.0 && Arc::ptr_eq(ours.1, theirs.1))
    }

    /// Whether this is what a design looks like, with the fonts there are.
    fn is_of(&self, doc: &Document) -> bool {
        self.fonts == self.studio.stock().fonts.version()
            && self.has_the_same_libraries(doc)
            && Delta::between(&self.doc, doc).is_empty()
    }

    /// The design.
    #[must_use]
    pub const fn doc(&self) -> &Document {
        &self.doc
    }

    /// The studio it was laid out in.
    #[must_use]
    pub const fn studio(&self) -> &Studio {
        &self.studio
    }

    /// Whether a layer on a page has been laid out already, so asking for it
    /// takes no time.
    #[must_use]
    pub fn is_ready(&self, top: Id) -> bool {
        self.tops.get(&top).is_none_or(|laid| laid.get().is_some())
    }

    /// Layers on pages, laid out side by side. Those that are hidden or
    /// aren't there are left out.
    #[must_use]
    pub fn tops(&self, ids: &[Id]) -> Vec<Arc<Laid>> {
        let waiting: Vec<Id> = ids
            .iter()
            .copied()
            .filter(|id| !self.is_ready(*id))
            .collect();
        if !waiting.is_empty() {
            self.studio.each(&waiting, |artist, id| {
                if let Some(laid) = self.tops.get(id) {
                    laid.get_or_init(|| {
                        self.studio.count();
                        let scripts = self.studio.scripts();
                        let laid = Laid::new(&self.doc, *id, artist, scripts, self.fonts);
                        laid.map(Arc::new)
                    });
                }
            });
        }
        let laid = ids
            .iter()
            .filter_map(|id| self.tops.get(id)?.get()?.clone());
        laid.collect()
    }

    /// One layer on a page.
    #[must_use]
    pub fn top(&self, id: Id) -> Option<Arc<Laid>> {
        self.tops(&[id]).pop()
    }

    /// Everything on a page that is shown, the lowest first.
    #[must_use]
    pub fn page(&self, page: Id) -> Vec<Arc<Laid>> {
        self.tops(self.doc.children(&page.into()))
    }

    /// The layer on a page that a layer is in, or is. A part of a component
    /// is where its use is.
    #[must_use]
    pub fn holder(&self, path: &Path) -> Option<Arc<Laid>> {
        self.top(self.doc.top_of(path.first())?)
    }
}

/// The views of one design, from version to version.
#[derive(Debug)]
pub struct Views {
    studio: Studio,
    last: Mutex<Option<Arc<View>>>,
}

impl Views {
    /// Views of a design nobody has looked at yet.
    #[must_use]
    pub fn new(studio: &Studio) -> Self {
        Self {
            studio: studio.clone(),
            last: Mutex::default(),
        }
    }

    fn last(&self) -> MutexGuard<'_, Option<Arc<View>>> {
        self.last.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The view of a version. The next one starts from it.
    #[must_use]
    pub fn of(&self, doc: &Document) -> Arc<View> {
        let mut last = self.last();
        if let Some(view) = last.as_ref().filter(|view| view.is_of(doc)) {
            return Arc::clone(view);
        }
        let view = Arc::new(View::new(&self.studio, doc, last.as_deref()));
        *last = Some(Arc::clone(&view));
        view
    }

    /// Views that go their own way from here, for changes that may never be
    /// made.
    #[must_use]
    pub fn branch(&self) -> Self {
        let last = self.last().clone();
        Self {
            studio: self.studio.clone(),
            last: Mutex::new(last),
        }
    }

    /// The view of a version with these layers of its pages laid out in the
    /// fonts they ask for. Fonts that are still on their way when `most` has
    /// passed are done without.
    #[must_use]
    pub fn settled(&self, doc: &Document, tops: &[Id], most: Duration) -> Arc<View> {
        let until = Instant::now() + most;
        let fonts = &self.studio.stock().fonts;
        loop {
            let view = self.of(doc);
            let laid = view.tops(tops);
            let asked = laid.iter().flat_map(|top| &top.families);
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() || !fonts.is_coming(asked.map(|family| &**family)) {
                // One that arrived while this was laid out counts too.
                if view.fonts == fonts.version() || left.is_zero() {
                    return view;
                }
            } else {
                fonts.wait_past(view.fonts, left);
            }
        }
    }
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
