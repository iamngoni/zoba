//
//  Zoba
//  sight.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Where a change can be seen: the screens it touched, and what on them.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use zoba_doc::{Delta, Document, Rect, Touched};
use zoba_file::{Id, Page, Path};
use zoba_view::{Laid, View};

/// When a change touched more screens than this, all of the page is shown.
const FEW: usize = 3;
/// When it touched more layers than this, marks around them say nothing.
const MARKS: usize = 60;
/// How much of what is around the screens is shown too, for their size, and at
/// least this many units.
const MARGIN: (f64, f64) = (0.025, 12.0);

/// Something to put a line around.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    /// Where it is on the page.
    pub area: Rect,
    /// How round its corners are.
    pub radius: f64,
}

/// Where to look to see what a change did.
#[derive(Clone, Debug, PartialEq)]
pub struct Sight {
    /// The page.
    pub page: Id,
    /// The part of it.
    pub area: Rect,
    /// How much of that is around the screens, on every side.
    pub margin: f64,
    /// The layers directly on the page that are to be seen.
    pub tops: Vec<Id>,
    /// What was changed, as it was before and as it is after.
    pub marks: [Vec<Mark>; 2],
    /// Whether what was changed was there before, and is there after.
    pub is_there: [bool; 2],
}

/// Finds where a change can be seen. `looked_at` is the page somebody looks at
/// now, for changes that have no place of their own. `None` when there is
/// nothing on the page.
#[must_use]
pub fn sight(before: &View, after: &View, looked_at: Id) -> Option<Sight> {
    let views = [before, after];
    let docs = views.map(View::doc);
    let delta = Delta::between(docs[0], docs[1]);
    let touched = delta.touched(docs[0], docs[1]);
    let mut tops: BTreeSet<Id> = touched.tops.union(&touched.moved).copied().collect();
    for (_, change) in delta.comments() {
        for (doc, own) in docs.iter().zip([&change.before, &change.after]) {
            tops.extend(own.as_ref().and_then(|own| doc.top_of(own.on)));
        }
    }
    let page = page_with(docs, &tops, looked_at)
        .or_else(|| changed_page(docs))
        .or_else(|| docs[1].page(looked_at).map(|page| page.id))
        .or_else(|| docs[1].pages().first().map(|page| page.id))?;
    let mut is_there = [!delta.is_empty(), true];
    if tops.is_empty() {
        tops = made_from(after, page, &touched);
    } else {
        is_there = docs.map(|doc| {
            let mut own = tops.iter();
            own.any(|top| doc.page_of(*top) == Some(page))
        });
    }
    let seen = |ids: &dyn Fn(&Document) -> Vec<Id>| -> Vec<(Id, Rect)> {
        let all = views.iter().flat_map(|view| view.tops(&ids(view.doc())));
        all.filter_map(|laid| Some((top_id(&laid)?, laid.node.bounds())))
            .collect()
    };
    let on_page = |doc: &Document| doc.children(&page.into()).to_vec();
    let mut boxes = seen(&|doc| {
        let own = on_page(doc).into_iter();
        own.filter(|id| tops.contains(id)).collect()
    });
    let count = boxes
        .iter()
        .map(|(id, _)| id)
        .collect::<BTreeSet<_>>()
        .len();
    // Where something was moved to only says something with what is around it.
    let is_moved = touched.tops.is_empty() && !touched.moved.is_empty();
    if count == 0 || count > FEW || is_moved {
        boxes = seen(&on_page);
    }
    let area = boxes.iter().map(|(_, own)| *own);
    let area = area.reduce(|one, other| one.union(&other))?;
    let marks =
        [0, 1].map(|side| marks(views[side], page, &changed(&delta, docs[side], side == 1)));
    let mut ids: Vec<Id> = boxes.into_iter().map(|(id, _)| id).collect();
    ids.sort_unstable();
    ids.dedup();
    let margin = (area.w.max(area.h) * MARGIN.0).max(MARGIN.1);
    Some(Sight {
        page,
        area: area.grown(margin),
        margin,
        tops: ids,
        marks,
        is_there,
    })
}

fn top_id(laid: &Arc<Laid>) -> Option<Id> {
    laid.node.path.as_id()
}

/// The page with most of these layers.
fn page_with(docs: [&Document; 2], tops: &BTreeSet<Id>, looked_at: Id) -> Option<Id> {
    let mut pages: BTreeMap<Id, usize> = BTreeMap::new();
    for top in tops {
        let page = docs[1].page_of(*top).or_else(|| docs[0].page_of(*top));
        if let Some(page) = page {
            *pages.entry(page).or_default() += 1;
        }
    }
    let most = pages
        .into_iter()
        .max_by_key(|(page, count)| (*count, *page == looked_at));
    most.map(|(page, _)| page)
}

/// The first page that is new, gone, or otherwise not the same.
fn changed_page([before, after]: [&Document; 2]) -> Option<Id> {
    let is_other = |own: &&Page| before.page(own.id) != Some(*own);
    let is_gone = |own: &&Page| after.page(own.id).is_none();
    let changed = after.pages().iter().find(is_other);
    let changed = changed.or_else(|| before.pages().iter().find(is_gone));
    changed.map(|page| page.id)
}

/// What on a page is made from something that changed, such as a variable.
fn made_from(view: &View, page: Id, touched: &Touched) -> BTreeSet<Id> {
    if *touched == Touched::default() {
        return BTreeSet::new();
    }
    let all = view.page(page).into_iter();
    all.filter_map(|laid| {
        let id = top_id(&laid)?;
        touched.matters_to(id, &laid.used).then_some(id)
    })
    .collect()
}

/// The layers of one of the two versions that aren't as in the other, without
/// those inside of them.
fn changed(delta: &Delta, doc: &Document, is_after: bool) -> Vec<Id> {
    let mut all: BTreeSet<Id> = BTreeSet::new();
    for (id, change) in delta.layers() {
        let own = if is_after {
            &change.after
        } else {
            &change.before
        };
        if own.is_some() {
            all.insert(id);
        }
    }
    for (parent, change) in delta.children() {
        // What is in it is the same, only in another order.
        let sorted = |own: &Option<Arc<[Id]>>| {
            let mut ids = own.as_deref().unwrap_or_default().to_vec();
            ids.sort_unstable();
            ids
        };
        if sorted(&change.before) == sorted(&change.after) {
            all.insert(parent.first());
        }
    }
    for (_, change) in delta.comments() {
        all.extend(
            change
                .after
                .as_ref()
                .or(change.before.as_ref())
                .map(|own| own.on),
        );
    }
    let is_outermost = |id: &Id| !doc.above(*id).any(|above| all.contains(&above.id));
    all.iter().copied().filter(is_outermost).collect()
}

/// Where these layers are on the page.
fn marks(view: &View, page: Id, layers: &[Id]) -> Vec<Mark> {
    let doc = view.doc();
    let place = |id: &Id| {
        let parent = &doc.layer(*id)?.parent;
        // What was put into the use of a component is in its place there, or
        // the whole use has to do.
        let ways = [Path::from(*id), parent.join(*id), parent.first().into()];
        ways.iter().find_map(|path| {
            let laid = view.holder(path)?;
            let placed = laid.find(path)?;
            Some(Mark {
                area: placed.bounds(),
                radius: placed.node.radius[0].into(),
            })
        })
    };
    let own = layers.iter().filter(|id| doc.page_of(**id) == Some(page));
    let mut found: Vec<Mark> = Vec::new();
    for mark in own.filter_map(place) {
        if !found.contains(&mark) {
            found.push(mark);
        }
    }
    if found.len() > MARKS {
        found.clear();
    }
    found
}

#[cfg(test)]
#[path = "sight_tests.rs"]
mod tests;
