//
//  Zoba
//  style.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What layers look like: their fills, borders and letters.

use std::sync::Arc;

use serde_json::{Value as Json, json};
use zoba_doc::{At, Document, Draft, EditError, Shape, TextStyle, Users, Words};
use zoba_file::{JsonMap, Key, Kind, Path};

use crate::{
    hand::{Base, Hand},
    rich::{Rich, is_style},
};

/// What letters can be or not be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Toggle {
    Bold,
    Italic,
    Underline,
    Strike,
}

/// From this weight on, letters count as bold.
const HEAVY: f64 = 600.0;

/// What a look is made of, for every layer.
const LOOK: &[Key] = &[
    Key::Fill,
    Key::Stroke,
    Key::Effects,
    Key::Radius,
    Key::Opacity,
    Key::Blend,
];

/// And for words.
const LETTERS: &[Key] = &[
    Key::Font,
    Key::FontSize,
    Key::Weight,
    Key::Italic,
    Key::LineHeight,
    Key::Tracking,
    Key::Underline,
    Key::Strike,
    Key::Case,
    Key::Features,
    Key::Axes,
    Key::TextAlign,
    Key::VAlign,
];

/// A change of keys that is shown while somebody still turns the knob.
pub(crate) struct Trying {
    base: Base,
    what: String,
}

impl Toggle {
    const fn key(self) -> &'static str {
        match self {
            Self::Bold => "weight",
            Self::Italic => "italic",
            Self::Underline => "underline",
            Self::Strike => "strike",
        }
    }

    /// The value that switches it on or off.
    fn value(self, on: bool) -> Json {
        match self {
            Self::Bold => json!(if on { 700 } else { 400 }),
            _ => json!(on),
        }
    }

    /// Whether a value means that it is on.
    fn is_on(self, value: Option<&Json>) -> bool {
        match self {
            Self::Bold => value.and_then(Json::as_f64).is_some_and(|own| own >= HEAVY),
            _ => value.and_then(Json::as_bool).unwrap_or_default(),
        }
    }

    fn is_in(self, style: &TextStyle) -> bool {
        match self {
            Self::Bold => f64::from(style.weight) >= HEAVY,
            Self::Italic => style.italic,
            Self::Underline => style.underline,
            Self::Strike => style.strike,
        }
    }
}

/// Whether a kind of layer is drawn in black when it names no fill.
const fn is_inked(kind: &Kind) -> bool {
    matches!(kind, Kind::Text | Kind::Icon)
}

/// A fill that isn't there. Words without one would still be black.
fn no_paint(kind: &Kind) -> Json {
    if is_inked(kind) || *kind == Kind::Note {
        json!([])
    } else {
        Json::Null
    }
}

/// What a layer is filled with, the way it says it. `None` when nothing is.
pub(super) fn fill_of(kind: &Kind, layer: &JsonMap) -> Option<Json> {
    let fill = layer.get("fill").cloned();
    let fill = fill.or_else(|| is_inked(kind).then(|| json!("#000000")));
    fill.filter(|paint| paint.as_array().is_none_or(|all| !all.is_empty()))
}

/// The borders of a layer, the way it says them.
pub(super) fn borders_of(layer: &JsonMap) -> Vec<Json> {
    match layer.get("stroke") {
        Some(Json::Array(all)) => all.clone(),
        own => own.cloned().into_iter().collect(),
    }
}

/// What a border is painted with.
pub(super) fn paint_of(border: &Json) -> Json {
    match border {
        Json::Object(border) => border.get("paint").cloned().unwrap_or_default(),
        paint => paint.clone(),
    }
}

impl Hand {
    /// Changes keys of everything that is selected. `thing` says what they
    /// are, such as "the fill". While somebody types, it is for the words
    /// that are selected.
    pub fn set(&mut self, thing: &str, keys: &JsonMap) {
        if let Some(path) = self.typing.as_ref().map(|typing| typing.path.clone()) {
            let (letters, rest): (JsonMap, JsonMap) =
                keys.clone().into_iter().partition(|(key, _)| is_style(key));
            let what = format!(
                "Changed {thing} of {}",
                self.called(std::slice::from_ref(&path))
            );
            if !letters.is_empty() {
                self.style_text(&what, &letters);
            }
            if !rest.is_empty() {
                self.change_in(what, None, |draft, _| draft.update(&path, &rest));
            }
            return;
        }
        let changes = self.dressed(keys);
        if changes.is_empty() {
            return;
        }
        let what = format!("Changed {thing} of {}", self.called(&self.picked));
        self.change(what, |draft, _| update_all(draft, &changes));
    }

    /// Shows what everything that is selected would look like with other
    /// keys. The design only changes with [`Self::keep_tried`], and until
    /// then each try takes the place of the last.
    pub fn try_set(&mut self, thing: &str, keys: &JsonMap) {
        if self.drag.is_some() {
            return;
        }
        let paths = match &self.typing {
            Some(typing) => vec![typing.path.clone()],
            None => self.picked.clone(),
        };
        let trying = self.trying.take().unwrap_or_else(|| Trying {
            base: self.base(),
            what: format!("Changed {thing} of {}", self.called(&paths)),
        });
        let changes = if self.typing.is_some() {
            self.styled(keys).into_iter().collect()
        } else {
            self.dressed(keys)
        };
        let made = self.attempt(&trying.base, |draft, _| update_all(draft, &changes));
        if let Err(why) = made {
            self.refuse(&why);
            return;
        }
        self.trying = Some(trying);
    }

    /// Makes the change that was tried last.
    pub fn keep_tried(&mut self) {
        if let Some(trying) = self.trying.take() {
            self.keep(trying.what, None);
        }
    }

    /// The keys that each selected layer gets. Stretches of a text with a
    /// style of their own lose what the whole text gets now.
    fn dressed(&self, keys: &JsonMap) -> Vec<(Path, JsonMap)> {
        let letters: JsonMap = keys
            .keys()
            .filter(|key| is_style(key))
            .map(|key| (key.clone(), Json::Null))
            .collect();
        let own = |path: &Path| {
            let mut own = keys.clone();
            let layer = self.layer_keys(path);
            if layer.contains_key("runs") && !letters.is_empty() {
                let shown = Words::plain("".into(), TextStyle::default());
                let mut rich = Rich::of(&layer, &shown);
                let all = rich.len();
                rich.restyle(0..all, &letters, &JsonMap::new());
                own.extend(rich.keys());
            }
            own
        };
        self.picked
            .iter()
            .map(|path| (path.clone(), own(path)))
            .collect()
    }

    /// Switches something of all selected layers on, or off when all of them
    /// have it.
    pub(super) fn switch(&mut self, key: Key, on: &str, off: &str) {
        let picked = self.picked.clone();
        if picked.is_empty() {
            return;
        }
        let is_on = self.are_all(key);
        let what = format!("{} {}", if is_on { off } else { on }, self.called(&picked));
        let keys = JsonMap::from_iter([(key.name().to_owned(), json!(!is_on))]);
        self.change(what, |draft, _| {
            picked.iter().try_for_each(|path| draft.update(path, &keys))
        });
    }

    /// The style of every stretch of the texts that are selected.
    fn all_styles(&self) -> Vec<Arc<TextStyle>> {
        let view = self.view();
        let words = self.picked.iter().filter_map(|path| {
            let laid = view.holder(path)?;
            match &laid.find(path)?.node.shape {
                Shape::Text(words) => Some(words.clone()),
                _ => None,
            }
        });
        words
            .flat_map(|words| words.runs)
            .map(|run| run.style)
            .collect()
    }

    /// Makes letters bold and so on, or takes that away when all of them are.
    pub(super) fn switch_text(&mut self, toggle: Toggle) {
        let is_on = if let Some(typing) = &self.typing {
            let layer = self.layer_keys(&typing.path);
            let own = self.text_style().unwrap_or_default();
            let value = own.get(toggle.key()).or_else(|| layer.get(toggle.key()));
            toggle.is_on(value)
        } else {
            let styles = self.all_styles();
            !styles.is_empty() && styles.iter().all(|style| toggle.is_in(style))
        };
        let keys = JsonMap::from_iter([(toggle.key().to_owned(), toggle.value(!is_on))]);
        self.set_words("the style", &keys);
    }

    pub(super) fn align_text(&mut self, to: &str) {
        let keys = JsonMap::from_iter([("textAlign".to_owned(), json!(to))]);
        self.set_words("the alignment", &keys);
    }

    /// Changes keys of only the texts that are selected.
    fn set_words(&mut self, thing: &str, keys: &JsonMap) {
        let picked = self.picked.clone();
        if !self.is_typing() {
            let words = picked.iter().filter(|path| self.is_words(path));
            self.picked = words.cloned().collect();
        }
        self.set(thing, keys);
        self.picked = picked;
        self.forget_the_gone();
    }

    /// Makes letters larger or smaller, each as they are.
    pub(super) fn size_text(&mut self, by: f64) {
        let sized = |size: f64| json!((size + by).max(1.0));
        if self.is_typing() {
            let size = self.size_here();
            let keys = JsonMap::from_iter([("size".to_owned(), sized(size))]);
            self.set("the text size", &keys);
            return;
        }
        let paths: Vec<Path> = {
            let words = self.picked.iter().filter(|path| self.is_words(path));
            words.cloned().collect()
        };
        if paths.is_empty() {
            return;
        }
        let view = Arc::clone(self.view());
        let changes: Vec<(Path, JsonMap)> = paths
            .iter()
            .filter_map(|path| {
                let layer = self.layer_keys(path);
                let laid = view.holder(path)?;
                let Shape::Text(words) = &laid.find(path)?.node.shape else {
                    return None;
                };
                let mut rich = Rich::of(&layer, words);
                // What the layer says, or what a variable makes of it.
                let own = rich.styles().position(|style| !style.contains_key("size"));
                let shown = own.and_then(|at| words.runs.get(at)).or(words.runs.first());
                let whole = shown.map_or(16.0, |run| f64::from(run.style.size));
                for (style, run) in rich.styles_mut().zip(&words.runs) {
                    if style.contains_key("size") {
                        style.insert("size".into(), sized(f64::from(run.style.size)));
                    }
                }
                let mut keys = JsonMap::from_iter([("size".to_owned(), sized(whole))]);
                if layer.contains_key("runs") {
                    keys.extend(rich.keys());
                }
                Some((path.clone(), keys))
            })
            .collect();
        let what = format!("Changed the text size of {}", self.called(&paths));
        self.change(what, |draft, _| update_all(draft, &changes));
    }

    /// Gives each selected layer the paint of its border as its fill, and the
    /// other way round.
    pub(super) fn swap_paints(&mut self) {
        let changes: Vec<(Path, JsonMap)> = self
            .picked
            .iter()
            .filter_map(|path| {
                let kind = self.kind_of(path)?;
                let layer = self.layer_keys(path);
                // Of several borders, the first is the one that is seen most.
                let border = borders_of(&layer).into_iter().next();
                let paint = border.as_ref().map(paint_of);
                let paint = paint.filter(|paint| !paint.is_null());
                let mut keys = JsonMap::new();
                keys.insert("fill".into(), paint.unwrap_or_else(|| no_paint(&kind)));
                let stroke = fill_of(&kind, &layer).map(|fill| {
                    let mut border = match border {
                        Some(Json::Object(border)) => border,
                        _ => JsonMap::from_iter([
                            ("width".to_owned(), json!(1)),
                            ("align".to_owned(), json!("inside")),
                        ]),
                    };
                    border.insert("paint".into(), fill);
                    Json::Object(border)
                });
                keys.insert("stroke".into(), stroke.unwrap_or_default());
                Some((path.clone(), keys))
            })
            .collect();
        if changes.is_empty() {
            return;
        }
        let called = self.called(&self.picked);
        let what = format!("Swapped the fill and border of {called}");
        self.change(what, |draft, _| update_all(draft, &changes));
    }

    pub(super) fn no_fill(&mut self) {
        let changes: Vec<(Path, JsonMap)> = self
            .picked
            .iter()
            .filter_map(|path| {
                let none = no_paint(&self.kind_of(path)?);
                Some((
                    path.clone(),
                    JsonMap::from_iter([("fill".to_owned(), none)]),
                ))
            })
            .collect();
        if changes.is_empty() {
            return;
        }
        let what = format!("Removed the fill of {}", self.called(&self.picked));
        self.change(what, |draft, _| update_all(draft, &changes));
    }

    pub(super) fn no_border(&mut self) {
        let picked = self.picked.clone();
        if picked.is_empty() {
            return;
        }
        let what = format!("Removed the border of {}", self.called(&picked));
        let keys = JsonMap::from_iter([("stroke".to_owned(), Json::Null)]);
        self.change(what, |draft, _| {
            picked.iter().try_for_each(|path| draft.update(path, &keys))
        });
    }

    /// What the first selected layer looks like, to give to others with
    /// [`Self::wear`]. It is a small design of its own, so that it works in
    /// other designs too.
    #[must_use]
    pub fn look(&self) -> Option<String> {
        let path = self.picked.first()?;
        let kind = self.kind_of(path)?;
        let layer = self.layer_keys(path);
        let mut own = JsonMap::new();
        let is_text = kind == Kind::Text;
        let kind_word = match kind {
            Kind::Text => "text",
            Kind::Icon => "icon",
            _ => "rect",
        };
        own.insert("type".into(), kind_word.into());
        let letters = LETTERS.iter().filter(|_| is_text);
        for key in LOOK.iter().chain(letters) {
            if let Some(value) = layer.get(key.name()) {
                own.insert(key.name().into(), value.clone());
            }
        }
        if is_inked(&kind) {
            own.entry("fill").or_insert_with(|| json!("#000000"));
        }
        let mut draft = Draft::new(self.view().doc());
        let page = Path::from(self.page);
        let id = draft.insert_json(&page, At::End, &Json::Object(own)).ok()?;
        let clip = draft.doc().clip(&[id.into()]);
        Some(zoba_file::write(&clip.to_file(|_| true)))
    }

    /// Makes everything that is selected look like a layer that was copied
    /// with [`Self::look`]. Says whether it was such a look at all.
    pub fn wear(&mut self, look: &str) -> bool {
        let Ok(read) = zoba_file::read(look) else {
            return false;
        };
        let clip = Document::from_file(read.file);
        let top = clip.pages().first().and_then(|page| {
            let tops = clip.children(&page.id.into());
            clip.layer(*tops.first()?).cloned()
        });
        let Some(top) = top else { return false };
        let picked = self.picked.clone();
        if picked.is_empty() {
            return true;
        }
        let is_text = top.kind == Kind::Text;
        let texts: Vec<bool> = picked.iter().map(|path| self.is_words(path)).collect();
        let bare: Vec<JsonMap> = {
            let names = LETTERS
                .iter()
                .map(|key| (key.name().to_owned(), Json::Null));
            let letters: JsonMap = names.collect();
            let all = self.dressed(&letters);
            all.into_iter()
                .map(|(_, mut keys)| {
                    keys.retain(|key, _| key == "text" || key == "runs");
                    keys
                })
                .collect()
        };
        let page = Path::from(self.page);
        let is_own = clip.id() == self.view().doc().id();
        let what = format!("Changed the look of {}", self.called(&picked));
        self.change(what, |draft, _| {
            let mut layer = top.to_json();
            if !is_own {
                // Taking it in brings the variables and pictures it needs.
                for id in draft.paste(&clip, &page, At::End)? {
                    let own = draft.doc().layer(id).map(|layer| layer.to_json());
                    layer = own.unwrap_or(layer);
                    draft.remove(&id.into(), Users::Detach)?;
                }
            }
            for ((path, is_words), bare) in picked.iter().zip(&texts).zip(&bare) {
                let letters = LETTERS.iter().filter(|_| is_text && *is_words);
                let mut keys = JsonMap::new();
                if is_text && *is_words {
                    keys.clone_from(bare);
                }
                for key in LOOK.iter().chain(letters) {
                    let value = layer.get(key.name()).cloned().unwrap_or_default();
                    keys.insert(key.name().into(), value);
                }
                draft.update(path, &keys)?;
            }
            Ok(())
        });
        true
    }
}

/// Changes several layers, each in its own way.
fn update_all(draft: &mut Draft, changes: &[(Path, JsonMap)]) -> Result<(), EditError> {
    changes
        .iter()
        .try_for_each(|(path, keys)| draft.update(path, keys))
}

#[cfg(test)]
#[path = "style_tests.rs"]
mod tests;
