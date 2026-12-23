//
//  Zoba
//  clash.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What a change writes over that its author didn't know about.
//!
//! An agent works from the design as it last saw it. When somebody has
//! changed something since, and the agent now changes the same thing, it
//! would undo their work without knowing. That is so even when it writes the
//! very value it remembers.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    sync::Arc,
};

use zoba_file::{Id, Key, Kind, Layer, Name, Path, Props, Value};

use crate::{
    Delta, Document,
    delta::{changed_keys, entries},
};

/// One thing that was written over.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Wrote {
    /// The design's name.
    Name,
    /// A library.
    Library(Name),
    /// An axis.
    Axis(Name),
    /// A variable.
    Var(Name),
    /// A page.
    Page(Id),
    /// A key of a layer.
    Key(Id, Key),
    /// A layer's kind, or what it is in.
    Place(Id),
    /// A layer that is gone now, with something in it that was new.
    Removed(Id),
    /// A comment.
    Comment(Id),
}

impl fmt::Display for Wrote {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name => f.write_str("the design's name"),
            Self::Library(name) => write!(f, "library `{name}`"),
            Self::Axis(name) => write!(f, "axis `{name}`"),
            Self::Var(name) => write!(f, "variable `{name}`"),
            Self::Page(id) => write!(f, "page {id}"),
            Self::Key(id, key) => write!(f, "`{key}` of layer {id}"),
            Self::Place(id) => write!(f, "the place of layer {id}"),
            Self::Removed(id) => write!(f, "layer {id}, which it removes"),
            Self::Comment(id) => write!(f, "comment {id}"),
        }
    }
}

impl Delta {
    /// Everything this writes over that is no longer as it was in `seen`,
    /// the design as the author last saw it.
    #[must_use]
    pub fn overwrites(&self, seen: &Document) -> Vec<Wrote> {
        let mut all: BTreeSet<Wrote> = BTreeSet::new();
        if let Some((before, after)) = &self.header
            && before.name != after.name
            && before.name != seen.header.name
        {
            all.insert(Wrote::Name);
        }
        all.extend(
            rewritten(self.libraries.as_ref(), &seen.libraries, |one| {
                one.name.clone()
            })
            .map(Wrote::Library),
        );
        all.extend(
            rewritten(self.axes.as_ref(), &seen.axes, |axis| axis.name.clone()).map(Wrote::Axis),
        );
        all.extend(
            rewritten(self.vars.as_ref(), &seen.vars, |var| var.name.clone()).map(Wrote::Var),
        );
        all.extend(rewritten(self.pages.as_ref(), &seen.pages, |page| page.id).map(Wrote::Page));
        for (id, change) in &self.layers {
            // What the author made itself is nobody else's.
            let Some(before) = &change.before else {
                continue;
            };
            let then = seen.layer(*id);
            let Some(after) = &change.after else {
                if then != Some(before) {
                    all.insert(Wrote::Removed(self.outermost(*id)));
                }
                continue;
            };
            if place(before) != place(after) && then.map(place) != Some(place(before)) {
                all.insert(Wrote::Place(*id));
            }
            all.extend(
                changed_keys(before, after)
                    .into_iter()
                    .filter(|key| {
                        let then = then.and_then(|then| then.get(*key));
                        rewrites(before.get(*key), after.get(*key), then)
                    })
                    .map(|key| Wrote::Key(*id, key)),
            );
        }
        for (id, change) in &self.comments {
            let Some(before) = &change.before else {
                continue;
            };
            let then = seen.comment(*id);
            let lost = match &change.after {
                None => then != Some(before),
                Some(after) => {
                    before.first != after.first
                        && then.map(|then| &then.first) != Some(&before.first)
                }
            };
            if lost {
                all.insert(Wrote::Comment(*id));
            }
        }
        all.into_iter().collect()
    }

    /// Whether this change wrote that. For finding out who did.
    #[must_use]
    pub fn wrote(&self, what: &Wrote) -> bool {
        match what {
            Wrote::Name => self.header.is_some(),
            Wrote::Library(name) => differs(self.libraries.as_ref(), |one| one.name == *name),
            Wrote::Axis(name) => differs(self.axes.as_ref(), |axis| axis.name == *name),
            Wrote::Var(name) => differs(self.vars.as_ref(), |var| var.name == *name),
            Wrote::Page(id) => differs(self.pages.as_ref(), |page| page.id == *id),
            Wrote::Key(id, key) => self.layers.get(id).is_some_and(|change| {
                let value = |layer: &Option<Arc<Layer>>| {
                    layer.as_ref().and_then(|layer| layer.get(*key)).cloned()
                };
                value(&change.before) != value(&change.after)
            }),
            Wrote::Place(id) => self.layers.get(id).is_some_and(|change| {
                change.before.as_ref().map(place) != change.after.as_ref().map(place)
            }),
            Wrote::Removed(id) => self.layers.contains_key(id),
            Wrote::Comment(id) => self.comments.contains_key(id),
        }
    }

    /// The layer around this one that goes with it, furthest out.
    fn outermost(&self, id: Id) -> Id {
        let mut out = id;
        while let Some(change) = self.layers.get(&out)
            && let (Some(layer), None) = (&change.before, &change.after)
            && let holder = layer.parent.first()
            && self
                .layers
                .get(&holder)
                .is_some_and(|change| change.after.is_none())
        {
            out = holder;
        }
        out
    }
}

/// Whether the entry of a list that `is` picks differs before and after.
fn differs<T: PartialEq>(change: Option<&Both<T>>, is: impl Fn(&T) -> bool) -> bool {
    change.is_some_and(|(before, after)| {
        before.iter().find(|item| is(item)) != after.iter().find(|item| is(item))
    })
}

fn place(layer: &Arc<Layer>) -> (&Kind, &Path) {
    (&layer.kind, &layer.parent)
}

/// A list as it was, and as it became.
type Both<T> = (Arc<Vec<T>>, Arc<Vec<T>>);

/// The entries of a list that a change has replaced or removed, and that
/// were something else when the author last looked.
fn rewritten<T: PartialEq, K: PartialEq>(
    change: Option<&Both<T>>,
    then: &[T],
    key: impl Fn(&T) -> K,
) -> impl Iterator<Item = K> {
    change.into_iter().flat_map(move |(before, after)| {
        let same = |list: &[T], old: &T| list.iter().any(|item| item == old);
        before
            .iter()
            .filter(|old| !same(after, old) && !same(then, old))
            .map(&key)
            .collect::<Vec<K>>()
    })
}

/// Whether a value that a change replaces was something else when its author
/// last looked. In values that are lists of separate choices, only the
/// choices that it changes count.
fn rewrites(before: Option<&Value>, after: Option<&Value>, then: Option<&Value>) -> bool {
    if before == after || then == before {
        return false;
    }
    let all = [before, after, then];
    if let Some(maps) = entries(all, |value| match value {
        Value::Set(set) => Some(&set.0),
        _ => None,
    }) {
        return any_entry(maps, |_, _, _| true);
    }
    if let Some(maps) = entries(all, |value| match value {
        Value::Theme(theme) => Some(&theme.0),
        _ => None,
    }) {
        return any_entry(maps, |_, _, _| true);
    }
    if let Some(maps) = entries(all, |value| match value {
        Value::Overrides(all) => Some(&all.0),
        _ => None,
    }) {
        return any_entry(maps, |before, after, then| {
            let of = |props: Option<&Props>, key| props.and_then(|props| props.get(key)).cloned();
            let keys = [before, after]
                .into_iter()
                .flatten()
                .flat_map(|props| props.iter().map(|(key, _)| key));
            keys.into_iter().any(|key| {
                rewrites(
                    of(before, key).as_ref(),
                    of(after, key).as_ref(),
                    of(then, key).as_ref(),
                )
            })
        });
    }
    true
}

/// Whether an entry was changed, both before and by this change, in a way
/// that `matters`.
fn any_entry<K: Ord, V: PartialEq>(
    [before, after, then]: [Option<&BTreeMap<K, V>>; 3],
    matters: impl Fn(Option<&V>, Option<&V>, Option<&V>) -> bool,
) -> bool {
    let keys = [before, after]
        .into_iter()
        .flatten()
        .flat_map(BTreeMap::keys);
    keys.into_iter().any(|key| {
        let [before, after, then] =
            [before, after, then].map(|map| map.and_then(|map| map.get(key)));
        before != after && then != before && matters(before, after, then)
    })
}

#[cfg(test)]
#[path = "clash_tests.rs"]
mod tests;
