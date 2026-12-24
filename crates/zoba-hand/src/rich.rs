//
//  Zoba
//  rich.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Text in stretches that each have a style, while it is being changed.

use std::ops::Range;

use serde_json::{Map, Value as Json, json};
use zoba_doc::Words;
use zoba_file::{JsonMap, Run};

/// Text in stretches that share a style. A place in it is a byte.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Rich {
    runs: Vec<(String, JsonMap)>,
}

/// Whether one stretch of a text can have this key by itself.
pub(crate) fn is_style(key: &str) -> bool {
    Run::KEYS.iter().any(|own| own.name() == key)
}

impl Rich {
    /// The text of a layer. `shown` is what it says when a variable supplies
    /// the words.
    pub fn of(layer: &JsonMap, shown: &Words) -> Self {
        let plain = |text: String| Self {
            runs: vec![(text, JsonMap::new())],
        };
        if let Some(runs) = layer.get("runs").and_then(Json::as_array) {
            let runs = runs.iter().filter_map(|run| {
                let mut style = run.as_object()?.clone();
                let text = style.shift_remove("text")?;
                Some((text.as_str()?.to_owned(), style))
            });
            return Self {
                runs: runs.collect(),
            };
        }
        match layer.get("text") {
            Some(Json::String(text)) => plain(text.clone()),
            Some(_) => plain(shown.text()),
            None => plain(String::new()),
        }
    }

    pub fn text(&self) -> String {
        self.runs.iter().map(|(text, _)| text.as_str()).collect()
    }

    pub fn len(&self) -> usize {
        self.runs.iter().map(|(text, _)| text.len()).sum()
    }

    /// The run a place is in, and where in it. Between two, it is in the first.
    fn find(&self, place: usize) -> Option<(usize, usize)> {
        let mut start = 0;
        for (at, (text, _)) in self.runs.iter().enumerate() {
            if place <= start + text.len() {
                return Some((at, place - start));
            }
            start += text.len();
        }
        None
    }

    /// The style of what is before a place, which is what is typed there too.
    pub fn style_at(&self, place: usize) -> JsonMap {
        let found = self.find(place).or_else(|| self.find(self.len()));
        // At the very start, that of what comes after it.
        let found = found.map(|(at, inner)| {
            let is_start = inner == 0 && self.runs[at].0.is_empty();
            if is_start && at + 1 < self.runs.len() {
                at + 1
            } else {
                at
            }
        });
        found.map_or_else(JsonMap::new, |at| self.runs[at].1.clone())
    }

    /// Makes sure that a run starts here, and says which.
    fn cut(&mut self, place: usize) -> usize {
        let Some((at, inner)) = self.find(place) else {
            return self.runs.len();
        };
        let (text, style) = &mut self.runs[at];
        if inner == 0 {
            return at;
        }
        if inner == text.len() || !text.is_char_boundary(inner) {
            return at + 1;
        }
        let rest = text.split_off(inner);
        let style = style.clone();
        self.runs.insert(at + 1, (rest, style));
        at + 1
    }

    /// Puts words where others were. Without a style they get that of what is
    /// before them.
    pub fn replace(&mut self, range: Range<usize>, text: &str, style: Option<&JsonMap>) {
        // What replaces selected words looks like the first of them.
        let near = if range.is_empty() {
            range.start
        } else {
            let first = self.text()[range.start..].chars().next();
            range.start + first.map_or(0, char::len_utf8)
        };
        let style = style.cloned().unwrap_or_else(|| self.style_at(near));
        let from = self.cut(range.start);
        let to = self.cut(range.end).max(from);
        self.runs.splice(from..to, [(text.to_owned(), style)]);
        self.tidy();
    }

    /// Changes the style of some of it. `own` is what the whole layer says,
    /// which needs no saying again. `null` goes back to that.
    pub fn restyle(&mut self, range: Range<usize>, keys: &JsonMap, own: &JsonMap) {
        let from = self.cut(range.start);
        let to = self.cut(range.end).max(from);
        for (_, style) in &mut self.runs[from..to] {
            for (key, value) in keys {
                if value.is_null() || own.get(key) == Some(value) {
                    style.shift_remove(key);
                } else {
                    style.insert(key.clone(), value.clone());
                }
            }
        }
        self.tidy();
    }

    /// The style of each stretch.
    pub fn styles(&self) -> impl Iterator<Item = &JsonMap> {
        self.runs.iter().map(|(_, style)| style)
    }

    /// The same, to change them.
    pub fn styles_mut(&mut self) -> impl Iterator<Item = &mut JsonMap> {
        self.runs.iter_mut().map(|(_, style)| style)
    }

    /// Joins neighbours that look the same, and leaves out those without
    /// words.
    fn tidy(&mut self) {
        let last = self.runs.last().map(|(_, style)| style.clone());
        self.runs.retain(|(text, _)| !text.is_empty());
        self.runs.dedup_by(|next, first| {
            let is_same = next.1 == first.1;
            if is_same {
                first.0.push_str(&next.0);
            }
            is_same
        });
        if self.runs.is_empty() {
            self.runs.push((String::new(), last.unwrap_or_default()));
        }
    }

    /// What the style of some of it has in common. A key in which it differs
    /// is `null`.
    pub fn shared(&self, range: &Range<usize>) -> JsonMap {
        if range.is_empty() {
            return self.style_at(range.start);
        }
        let mut start = 0;
        let mut shared: Option<JsonMap> = None;
        for (text, style) in &self.runs {
            let own = start..start + text.len();
            start = own.end;
            if own.end <= range.start || own.start >= range.end {
                continue;
            }
            let Some(shared) = &mut shared else {
                shared = Some(style.clone());
                continue;
            };
            for (key, value) in shared.iter_mut() {
                if style.get(key) != Some(value) {
                    *value = Json::Null;
                }
            }
            for key in style.keys() {
                shared.entry(key).or_insert(Json::Null);
            }
        }
        shared.unwrap_or_default()
    }

    /// The keys a layer has with this text.
    pub fn keys(&self) -> JsonMap {
        let mut map = JsonMap::new();
        match &self.runs[..] {
            [] => {
                map.insert("text".into(), json!(""));
            }
            [(text, style)] if style.is_empty() => {
                map.insert("text".into(), json!(text));
            }
            runs => {
                let runs = runs.iter().map(|(text, style)| {
                    let mut run = Map::new();
                    run.insert("text".into(), json!(text));
                    run.extend(style.clone());
                    Json::Object(run)
                });
                map.insert("runs".into(), runs.collect());
            }
        }
        map
    }

    /// Where a place in this text is in the text that is shown, which can be
    /// longer when it is in capitals.
    pub fn shown(&self, place: usize, words: &Words) -> usize {
        let mut start = 0;
        let mut there = 0;
        for ((text, _), run) in self.runs.iter().zip(&words.runs) {
            if place <= start + text.len() {
                let letters = text
                    .get(..place - start)
                    .map_or(0, |own| own.chars().count());
                return there + letters_in(&run.text, letters);
            }
            start += text.len();
            there += run.text.len();
        }
        there
    }

    /// The other way: a place in what is shown, in this text.
    pub fn stored(&self, place: usize, words: &Words) -> usize {
        let mut start = 0;
        let mut there = 0;
        for ((text, _), run) in self.runs.iter().zip(&words.runs) {
            if place <= there + run.text.len() {
                let own = run.text.get(..place - there);
                let letters = own.map_or(0, |own| own.chars().count());
                return start + letters_in(text, letters);
            }
            start += text.len();
            there += run.text.len();
        }
        start
    }
}

/// How many bytes this many letters of a text take.
fn letters_in(text: &str, letters: usize) -> usize {
    text.char_indices()
        .nth(letters)
        .map_or(text.len(), |(at, _)| at)
}

#[cfg(test)]
#[path = "rich_tests.rs"]
mod tests;
