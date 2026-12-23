//
//  Zoba
//  news.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tells an agent what others changed while it wasn't looking.

use std::collections::{BTreeMap, HashSet};

use serde_json::Value as Json;
use zoba_doc::Document;
use zoba_engine::{Author, News};
use zoba_file::{Id, Layer};

use crate::args::short;

/// The most lines this takes. An agent that was away for long is better off
/// looking for itself.
const MOST: usize = 24;

/// What others changed, a line for each layer.
pub(crate) fn told(news: &News) -> Vec<String> {
    let (seen, now) = (&news.seen.doc, &news.now.doc);
    // Whoever changed a layer last is who is named.
    let mut layers: BTreeMap<Id, &Author> = BTreeMap::new();
    let mut lines = Vec::new();
    for made in &news.changes {
        layers.extend(made.delta.layers().map(|(id, _)| (id, &made.note.by)));
        let by = &made.note.by;
        for name in made.delta.vars() {
            let line = match now.var(&name) {
                Some(var) => {
                    let value = var.value.to_json();
                    format!("{by} set the variable `${name}` to {}", short(&value))
                }
                None => format!("{by} removed the variable `${name}`"),
            };
            if !lines.contains(&line) {
                lines.push(line);
            }
        }
        for (id, change) in made.delta.comments() {
            if let Some(after) = &change.after {
                let last = after.replies.last().unwrap_or(&after.first);
                let on = now.called(&after.on.into());
                lines.push(format!(
                    "{by} wrote on {on}, in comment `{id}`: {}",
                    last.text
                ));
            }
        }
    }
    let changed: HashSet<Id> = layers.keys().copied().collect();
    for (id, by) in layers {
        lines.extend(layer(seen, now, id, by, &changed));
    }
    let lost = lines.len().saturating_sub(MOST);
    if lost > 0 {
        lines.truncate(MOST);
        lines.push(format!(
            "and {lost} more changes. `read` shows how it is now"
        ));
    }
    lines
}

fn layer(
    seen: &Document,
    now: &Document,
    id: Id,
    by: &Author,
    changed: &HashSet<Id>,
) -> Option<String> {
    let with_parent = |doc: &Document, layer: &Layer| {
        let parent = layer.parent.first();
        changed.contains(&parent) && doc.layer(parent).is_some()
    };
    match (seen.layer(id), now.layer(id)) {
        (None, Some(after)) => {
            // What is in a new layer came with it.
            if with_parent(now, after) && seen.layer(after.parent.first()).is_none() {
                return None;
            }
            let (what, into) = (now.called(&id.into()), now.called(&after.parent));
            Some(format!("{by} added {what} to {into}"))
        }
        (Some(before), None) => {
            if with_parent(seen, before) && now.layer(before.parent.first()).is_none() {
                return None;
            }
            Some(format!("{by} removed {}", seen.called(&id.into())))
        }
        (Some(before), Some(after)) if before != after => {
            let keys = keys(before, after);
            Some(format!("{by} changed {}: {keys}", now.called(&id.into())))
        }
        _ => None,
    }
}

/// The keys that differ, with what they were and are.
fn keys(before: &Layer, after: &Layer) -> String {
    let (before, after) = (before.to_json(), after.to_json());
    let mut all: Vec<String> = Vec::new();
    for (key, value) in &after {
        let old = before.get(key);
        if old == Some(value) {
            continue;
        }
        all.push(match (key.as_str(), old) {
            ("in", _) => format!("it is in `{}` now", value.as_str().unwrap_or_default()),
            (_, None) => format!("`{key}` is {}", short(value)),
            (_, Some(old)) => format!("`{key}` was {} and is {}", short(old), short(value)),
        });
    }
    let gone = before.iter().filter(|(key, _)| !after.contains_key(*key));
    all.extend(
        gone.map(|(key, old): (&String, &Json)| format!("`{key}` was {} and is gone", short(old))),
    );
    all.join(", ")
}

#[cfg(test)]
#[path = "news_tests.rs"]
mod tests;
