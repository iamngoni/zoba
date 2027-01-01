//
//  Zoba
//  spec.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Layers that don't exist yet.

use serde_json::{Value as Json, json};
use zoba_file::{Bind, Id, JsonMap, Key, Kind, LayoutMode, Place, Props, Real, Value};

use crate::{
    EditError,
    loose::{self, Loose, Setting},
    names::{a, titled},
    node::Rect,
};

/// Keys that name components, parts or axes. What they mean depends on the
/// design, so they are read once the layer is in it. In this order, each has
/// what it needs: a part can only be named once its component is known.
pub(crate) const LATER: &[Key] = &[
    Key::Of,
    Key::Variant,
    Key::Props,
    Key::Set,
    Key::Override,
    Key::Replaces,
    Key::Theme,
    Key::Go,
];

/// A layer to make, with everything that goes inside it.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    /// What it is.
    pub kind: Kind,
    /// The ID it should have, if that is still free.
    pub id: Option<Id>,
    /// What it sets.
    pub props: Props,
    /// What is inside it, in drawing order.
    pub children: Vec<Self>,
    pub(crate) later: Vec<(Key, Json)>,
}

impl Spec {
    /// A layer with nothing set.
    #[must_use]
    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            id: None,
            props: Props::default(),
            children: Vec::new(),
            later: Vec::new(),
        }
    }

    /// Sets a key.
    #[must_use]
    pub fn with(mut self, key: Key, value: Value) -> Self {
        self.props.set(key, value);
        self
    }

    /// Puts layers inside it.
    #[must_use]
    pub fn containing(mut self, children: impl IntoIterator<Item = Self>) -> Self {
        self.children.extend(children);
        self
    }

    /// Reads a layer as an agent wrote it. `inside` is how the layer around
    /// it places it. What was left out is added to `notes`.
    ///
    /// # Errors
    ///
    /// Says which layer has a value that can't be understood.
    pub fn read(
        json: &Json,
        inside: LayoutMode,
        notes: &mut Vec<String>,
    ) -> Result<Self, EditError> {
        let map = match json {
            Json::Object(map) => map,
            // Words on their own are a text layer.
            Json::String(words) => &JsonMap::from_iter([
                ("type".to_owned(), json!("text")),
                ("text".to_owned(), json!(words)),
            ]),
            _ => {
                return Err(zoba_file::Expected::new(
                    "a layer such as {\"type\":\"frame\",\"name\":\"Card\"}",
                    json,
                )
                .into());
            }
        };
        let kind = match map
            .get("type")
            .or_else(|| map.get("kind"))
            .and_then(Json::as_str)
        {
            Some(word) => loose::kind_named(word).map_or(Kind::Rect, |(kind, _)| kind),
            None => loose::kind_guessed(map),
        };
        let called = describe(&kind, map);
        let from = notes.len();
        let loose = loose::read(
            map,
            &kind,
            Setting {
                inside,
                now: None,
                letters: None,
            },
            notes,
        )
        .map_err(|error| EditError::from(error).on(&called))?;
        for note in &mut notes[from..] {
            *note = format!("{called}: {note}");
        }
        let Loose {
            kind: _,
            id,
            keys,
            children,
        } = loose;
        let mut spec = Self {
            id,
            ..Self::new(kind)
        };
        for (key, json) in keys {
            let Some(json) = json else {
                spec.props.remove(key);
                continue;
            };
            if LATER.contains(&key) {
                spec.later.push((key, json));
            } else {
                spec.props.set(
                    key,
                    key.read(&json)
                        .map_err(|error| EditError::from(error).on(&called))?,
                );
            }
        }
        if let Some(children) = children {
            if !spec.kind.holds_layers() {
                let kind = spec.kind.name();
                return Err(EditError::new(
                    crate::Why::Place,
                    format!(
                        "{called}: {} can't hold layers. Make it a frame, with the {kind} inside",
                        a(kind)
                    ),
                ));
            }
            let inside = match spec.props.get(Key::Layout) {
                Some(Value::Layout(mode)) => *mode,
                _ => LayoutMode::Free,
            };
            spec.children = children
                .iter()
                .map(|child| Self::read(child, inside, notes))
                .collect::<Result<_, _>>()?;
        }
        Ok(spec)
    }

    /// Lets paths that say nothing about their place or size stand where their
    /// data says, as in an SVG. What a layout places isn't touched. `outline`
    /// finds the box around the data of a path.
    pub(crate) fn stand(
        &mut self,
        inside: LayoutMode,
        outline: &mut dyn FnMut(&str) -> Option<Rect>,
    ) {
        const PLACED: [Key; 6] = [Key::X, Key::Y, Key::W, Key::H, Key::Box, Key::Pin];
        let is_free = inside == LayoutMode::Free
            || matches!(self.props.get(Key::Place), Some(Value::Place(Place::Free)));
        if let Some(Value::Words(data)) = self.props.get(Key::Data)
            && is_free
            && self.kind == Kind::Path
            && PLACED.iter().all(|key| self.props.get(*key).is_none())
            && let Some(bounds) = outline(data)
        {
            for (key, at) in [(Key::X, bounds.x), (Key::Y, bounds.y)] {
                if let Some(at) = Real::new(at) {
                    self.props.set(key, Value::Number(Bind::Is(at)));
                }
            }
        }
        self.stand_inside(outline);
    }

    /// The same, only for what is inside it.
    pub(crate) fn stand_inside(&mut self, outline: &mut dyn FnMut(&str) -> Option<Rect>) {
        let inside = match self.props.get(Key::Layout) {
            Some(Value::Layout(mode)) => *mode,
            _ => LayoutMode::Free,
        };
        for child in &mut self.children {
            child.stand(inside, outline);
        }
    }

    /// How many layers there are, counting this one.
    #[must_use]
    pub fn count(&self) -> usize {
        1 + self.children.iter().map(Self::count).sum::<usize>()
    }

    /// How many layers deep it goes, counting this one.
    #[must_use]
    pub fn depth(&self) -> usize {
        1 + self.children.iter().map(Self::depth).max().unwrap_or(0)
    }
}

/// What to call a layer that has no ID yet.
fn describe(kind: &Kind, map: &JsonMap) -> String {
    let words = ["name", "text", "content", "icon", "of"]
        .iter()
        .find_map(|name| map.get(*name))
        .and_then(Json::as_str);
    titled(kind.name(), words.unwrap_or_default())
}

#[cfg(test)]
#[path = "spec_tests.rs"]
mod tests;
