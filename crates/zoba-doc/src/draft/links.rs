//
//  Zoba
//  links.rs
//
//  Created by Ngonidzashe Mangudya on 02/01/2027.
//  Copyright (c) 2027 Codecraft Solutions.
//

//! Where clicks lead, and what becomes of that when screens are copied.

use std::collections::HashMap;

use serde_json::{Value as Json, json};
use zoba_file::{Id, Key, Layer, Overrides, Refs, Value};

use super::Draft;
use crate::{Document, EditError, Why, names::did_you_mean};

/// Points links at the copies of the screens they lead to.
struct Copies<'a>(&'a HashMap<Id, Id>);

impl Refs for Copies<'_> {
    fn screen(&mut self, id: Id) -> Option<Id> {
        self.0.get(&id).copied()
    }
}

/// Takes the links out of a layer that `keeps` doesn't want, and says whether
/// there were any. Those of the parts of a use are among them.
pub(super) fn unlink(layer: &mut Layer, keeps: impl Fn(Id) -> bool) -> bool {
    let is_lost = |value: Option<&Value>| match value {
        Some(Value::Go(go)) => go.screen().is_some_and(|screen| !keeps(screen)),
        _ => false,
    };
    let mut found = is_lost(layer.get(Key::Go));
    if found {
        layer.remove(Key::Go);
    }
    if let Some(Value::Overrides(all)) = layer.get(Key::Override)
        && all.0.values().any(|own| is_lost(own.get(Key::Go)))
    {
        let mut all = all.0.clone();
        for own in all.values_mut() {
            if is_lost(own.get(Key::Go)) {
                own.remove(Key::Go);
            }
        }
        all.retain(|_, own| !own.is_empty());
        layer.set(Key::Override, Value::Overrides(Overrides(all).into()));
        found = true;
    }
    found
}

impl Document {
    /// Whether a layer is a screen, which is one that lies directly on a page.
    #[must_use]
    pub fn is_screen(&self, id: Id) -> bool {
        let layer = self.layer(id);
        layer.is_some_and(|own| self.page(own.parent.first()).is_some())
    }
}

impl Draft {
    /// Layers were copied one by one, and belong together. Links between them
    /// lead from copy to copy then, and no longer back to what was copied.
    pub fn link_copies(&mut self, copies: &[(Id, Id)]) {
        let ids: HashMap<Id, Id> = copies.iter().copied().collect();
        for copy in ids.values() {
            for layer in self.doc.subtree(*copy) {
                if let Some(layer) = layer.map_refs(&mut Copies(&ids)) {
                    self.doc.put(layer);
                }
            }
        }
    }

    /// Reads where a click leads, with a screen by its name or its ID.
    pub(super) fn go_wanted(&self, json: &Json) -> Result<Value, EditError> {
        let named = |to: &Json| match to.as_str() {
            Some(word) if !matches!(word.trim(), "back" | "next") => {
                self.screen_named(word).map(|id| json!(id.as_str()))
            }
            Some(word) => Ok(json!(word.trim())),
            None => Ok(to.clone()),
        };
        let json = match json {
            Json::Object(map) => {
                let mut map = map.clone();
                if let Some(to) = map.get_mut("to") {
                    *to = named(to)?;
                }
                map.into()
            }
            own => named(own)?,
        };
        Ok(Key::Go.read(&json)?)
    }

    /// The screen meant by an ID or a name.
    fn screen_named(&self, wanted: &str) -> Result<Id, EditError> {
        let wanted = wanted.trim();
        if let Some(layer) = wanted.parse().ok().and_then(|id| self.doc.layer(id)) {
            if self.doc.is_screen(layer.id) {
                return Ok(layer.id);
            }
            return Err(EditError::new(
                Why::Place,
                format!(
                    "{} isn't a screen, so a click can't lead there. A screen is a layer that lies directly on a page",
                    self.doc.called(&layer.id.into())
                ),
            ));
        }
        let pages = self.doc.pages().iter();
        let screens: Vec<&Layer> = pages
            .flat_map(|page| self.doc.children(&page.id.into()))
            .filter_map(|id| self.doc.layer(*id))
            .map(|layer| &**layer)
            .collect();
        let is_same = |layer: &&&Layer| layer.name() == wanted;
        let is_like = |layer: &&&Layer| layer.name().to_lowercase() == wanted.to_lowercase();
        let mut found: Vec<&&Layer> = screens.iter().filter(is_same).collect();
        if found.is_empty() {
            found = screens.iter().filter(is_like).collect();
        }
        match found.as_slice() {
            [screen] => Ok(screen.id),
            [] if wanted.contains("://") => Err(EditError::new(
                Why::Value,
                "`go` leads to a screen of this design. For a web address, set `link` on a text",
            )),
            [] => Err(EditError::not_found(format!(
                "there is no screen `{wanted}`{} Make a screen before you link to it",
                match did_you_mean(wanted, screens.iter().map(|layer| layer.name())) {
                    hint if hint.is_empty() => ".".to_owned(),
                    hint => hint,
                }
            ))),
            several => {
                let list: Vec<String> = several.iter().map(|own| own.id.to_string()).collect();
                Err(EditError::new(
                    Why::Unclear,
                    format!(
                        "{} screens are called \"{wanted}\". Use an ID: {}",
                        several.len(),
                        list.join(", ")
                    ),
                ))
            }
        }
    }

    /// Lets go of links to screens that aren't in this design, in layers that
    /// came from another one.
    pub(super) fn unlink_strangers(&mut self, layers: impl IntoIterator<Item = Id>) {
        let mut count = 0;
        for id in layers {
            let Some(layer) = self.doc.layer(id) else {
                continue;
            };
            let mut layer = (**layer).clone();
            if unlink(&mut layer, |screen| self.doc.layer(screen).is_some()) {
                self.doc.put(layer);
                count += 1;
            }
        }
        if count > 0 {
            let layers = if count == 1 {
                "layer led"
            } else {
                "layers led"
            };
            self.warn(format!(
                "{count} {layers} to screens that aren't in this design, so the links were left out"
            ));
        }
    }
}

#[cfg(test)]
#[path = "links_tests.rs"]
mod tests;
