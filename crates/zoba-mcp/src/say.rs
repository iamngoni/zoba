//
//  Zoba
//  say.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Puts layers into words and into JSON, the way agents read and write them.

use std::collections::HashMap;

use serde_json::{Value as Json, json};
use zoba_doc::{Document, Part, Rect, VarTable, expand};
use zoba_file::{Id, JsonMap, Kind, Path, Theme};
use zoba_view::{Laid, View};

use crate::args::Answer;

/// Keys whose values are names or words, and never follow a variable the way
/// others do.
const WORDS: &[&str] = &[
    "id", "type", "name", "text", "about", "of", "set", "override", "props", "variants", "variant",
    "theme", "replaces", "link", "url", "d", "icon", "go", "stay",
];

/// How much of a layer to show.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Show {
    /// How many levels of what is inside. All of them without this.
    pub depth: Option<usize>,
    /// Whether uses show what their components have.
    pub inside: bool,
    /// Whether variables are what they stand for.
    pub values: bool,
}

impl Show {
    /// A page or layer as an object with its children in it. Of what is too
    /// deep only the IDs are given.
    pub fn read(&self, doc: &Document, path: &Path) -> Answer<JsonMap> {
        if let Some(page) = path.as_id().and_then(|id| doc.page(id)) {
            let mut map = JsonMap::new();
            map.insert("id".into(), json!(page.id.to_string()));
            map.insert("type".into(), json!("page"));
            map.insert("name".into(), json!(&*page.name));
            if let Some(background) = &page.background {
                map.insert("background".into(), background_json(background));
            }
            self.children(doc, path, &Theme::default(), 0, &mut map);
            return Ok(map);
        }
        let theme = around(doc, path.first());
        if self.inside || path.as_id().is_none() {
            let whole = expand(doc, path.first());
            let part = whole.as_ref().and_then(|whole| whole.find(path));
            let part = part.ok_or_else(|| format!("`{path}` isn't there"))?;
            return Ok(self.part(part, &theme, 0));
        }
        self.layer(doc, path.first(), &theme, 0)
            .ok_or_else(|| format!("`{path}` isn't there"))
    }

    fn layer(&self, doc: &Document, id: Id, theme: &Theme, depth: usize) -> Option<JsonMap> {
        if self.inside {
            let whole = expand(doc, id)?;
            return Some(self.part(&whole, theme, depth));
        }
        let layer = doc.layer(id)?;
        let mut map = JsonMap::new();
        map.insert("id".into(), json!(id.to_string()));
        map.insert("type".into(), json!(layer.kind.name()));
        let theme = with(theme, layer.theme());
        self.keys(doc, layer.props().to_json(), &theme, &mut map);
        map.extend(layer.extra.iter().flat_map(|extra| (**extra).clone()));
        self.children(doc, &id.into(), &theme, depth, &mut map);
        Some(map)
    }

    fn keys(&self, doc: &Document, keys: JsonMap, theme: &Theme, map: &mut JsonMap) {
        if !self.values {
            map.extend(keys);
            return;
        }
        let table = VarTable::new(doc);
        let theme = table.theme(theme);
        for (key, value) in keys {
            let value = if key == "text" && value.is_object() || !WORDS.contains(&key.as_str()) {
                settled(value, &table, &theme)
            } else {
                value
            };
            map.insert(key, value);
        }
    }

    fn children(
        &self,
        doc: &Document,
        parent: &Path,
        theme: &Theme,
        depth: usize,
        map: &mut JsonMap,
    ) {
        // What fills the slots of a use is in its parts.
        let mut inside: Vec<(Id, Option<String>)> = Vec::new();
        let use_id = parent
            .as_id()
            .filter(|id| doc.layer(*id).is_some_and(|layer| layer.kind == Kind::Use));
        if let Some(id) = use_id {
            doc.walk_in(id, &mut |layer, _| {
                let is_own = layer.parent.first() == id;
                if is_own {
                    let slot = layer.parent.as_id().is_none();
                    inside.push((layer.id, slot.then(|| layer.parent.to_string())));
                }
                !is_own
            });
        } else {
            inside.extend(doc.children(parent).iter().map(|id| (*id, None)));
        }
        if inside.is_empty() {
            return;
        }
        if self.depth.is_some_and(|most| depth >= most) {
            let ids = inside.iter().map(|(id, _)| json!(id.to_string()));
            map.insert("children".into(), ids.collect());
            return;
        }
        let children = inside.into_iter().filter_map(|(id, slot)| {
            let mut child = self.layer(doc, id, theme, depth + 1)?;
            if let Some(slot) = slot {
                child.insert("in".into(), json!(slot));
            }
            Some(Json::Object(child))
        });
        map.insert("children".into(), children.collect());
    }

    fn part(&self, part: &Part<'_>, theme: &Theme, depth: usize) -> JsonMap {
        let mut map = JsonMap::new();
        map.insert("id".into(), json!(part.path.to_string()));
        map.insert("type".into(), json!(part.layer.kind.name()));
        if let Some(of) = &part.of {
            map.insert("of".into(), json!(of.to_string()));
        }
        let theme = with(theme, part.layer.theme());
        self.keys(part.doc, part.layer.props().to_json(), &theme, &mut map);
        if !part.children.is_empty() {
            let is_deep = self.depth.is_some_and(|most| depth >= most);
            let children = part.children.iter().map(|child| {
                if is_deep {
                    json!(child.path.to_string())
                } else {
                    Json::Object(self.part(child, &theme, depth + 1))
                }
            });
            let children = children.collect();
            map.insert("children".into(), children);
        }
        map
    }
}

fn background_json(background: &zoba_file::Bind<zoba_file::Color>) -> Json {
    match background {
        zoba_file::Bind::Is(color) => json!(color.to_string()),
        zoba_file::Bind::Var(name) => json!(format!("${name}")),
    }
}

/// The theme that the layers around a layer set.
fn around(doc: &Document, id: Id) -> Theme {
    let mut above: Vec<_> = doc.above(id).cloned().collect();
    above.reverse();
    let none = Theme::default();
    above
        .iter()
        .fold(none, |theme, layer| with(&theme, layer.theme()))
}

fn with(theme: &Theme, own: Option<&Theme>) -> Theme {
    own.map_or_else(|| theme.clone(), |own| theme.with(own))
}

/// A value with its variables replaced by what they stand for.
fn settled(value: Json, table: &VarTable<'_>, theme: &Theme) -> Json {
    let find = |name: &str| table.value(name, theme).map(zoba_file::VarValue::to_json);
    match value {
        Json::String(text) => {
            let found = text.strip_prefix('$').and_then(find);
            found.unwrap_or(Json::String(text))
        }
        Json::Array(all) => {
            let all = all.into_iter().map(|one| settled(one, table, theme));
            all.collect()
        }
        Json::Object(map) => {
            if let (1, Some(name)) = (map.len(), map.get("var").and_then(Json::as_str))
                && let Some(value) = find(name)
            {
                return value;
            }
            let map = map
                .into_iter()
                .map(|(key, value)| (key, settled(value, table, theme)));
            Json::Object(map.collect())
        }
        other => other,
    }
}

/// Where layers ended up, by path.
#[derive(Debug, Default)]
pub(crate) struct Boxes(HashMap<Path, Boxed>);

/// Where a layer ended up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Boxed {
    /// In the space of the layer it is in, before it is turned.
    pub own: Rect,
    /// The upright box around it on the page.
    pub page: Rect,
}

impl Boxes {
    pub fn of(laid: &Laid) -> Self {
        let mut boxes = HashMap::new();
        laid.walk(&mut |placed| {
            let boxed = Boxed {
                own: placed.node.rect,
                page: placed.bounds(),
            };
            boxes.insert(placed.node.path.clone(), boxed);
            true
        });
        Self(boxes)
    }

    /// The boxes of everything in these layers.
    pub fn in_view(view: &View, paths: &[Path]) -> Self {
        let mut tops: Vec<Id> = Vec::new();
        for path in paths {
            let doc = view.doc();
            let first = path.first();
            let own = match doc.page(first) {
                Some(_) => doc.children(&first.into()).to_vec(),
                None => doc.top_of(first).into_iter().collect(),
            };
            tops.extend(own);
        }
        tops.sort();
        tops.dedup();
        let mut all = HashMap::new();
        for laid in view.tops(&tops) {
            all.extend(Self::of(&laid).0);
        }
        Self(all)
    }

    pub fn get(&self, path: &Path) -> Option<Boxed> {
        self.0.get(path).copied()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Path, &Boxed)> {
        self.0.iter()
    }
}

/// A box as an object. Lengths have at most two decimals.
pub(crate) fn box_json(boxed: &Boxed) -> Json {
    let near = |value: f64| (value * 100.0).round() / 100.0 + 0.0;
    json!({
        "x": near(boxed.own.x),
        "y": near(boxed.own.y),
        "w": near(boxed.own.w),
        "h": near(boxed.own.h),
        "pageX": near(boxed.page.x),
        "pageY": near(boxed.page.y),
    })
}

/// A box in as few letters as it takes.
pub(crate) fn box_text(rect: &Rect) -> String {
    let near = |value: f64| (value * 10.0).round() / 10.0 + 0.0;
    format!(
        "at {},{} size {}×{}",
        near(rect.x),
        near(rect.y),
        near(rect.w),
        near(rect.h)
    )
}

/// What `read` answers: each layer on a line of its own, inside the one it is
/// in.
#[derive(Debug)]
pub(crate) struct Lines<'a> {
    pub doc: &'a Document,
    pub boxes: Option<&'a Boxes>,
    /// The most lines there can be.
    pub most: usize,
    /// Each with how deep it is.
    written: Vec<(usize, String)>,
    lost: usize,
}

impl<'a> Lines<'a> {
    pub const fn new(doc: &'a Document, boxes: Option<&'a Boxes>, most: usize) -> Self {
        Self {
            doc,
            boxes,
            most,
            written: Vec::new(),
            lost: 0,
        }
    }

    pub fn add(&mut self, mut map: JsonMap, depth: usize) {
        let children = map.shift_remove("children");
        if self.written.len() < self.most {
            let notes = self.notes(&map, children.as_ref());
            let indent = "  ".repeat(depth);
            let line = format!("{indent}{}{notes}", Json::Object(map));
            self.written.push((depth, line));
        } else {
            self.lost += 1;
        }
        if let Some(Json::Array(children)) = children {
            for child in children {
                if let Json::Object(child) = child {
                    self.add(child, depth + 1);
                }
            }
        }
    }

    /// What isn't in a layer's own keys, but helps to know.
    fn notes(&self, map: &JsonMap, children: Option<&Json>) -> String {
        let text = |key: &str| map.get(key).and_then(Json::as_str);
        let mut notes = Vec::new();
        let path = text("id").and_then(|id| id.parse::<Path>().ok());
        let boxed = path.and_then(|path| self.boxes?.get(&path));
        notes.extend(boxed.map(|boxed| box_text(&boxed.own)));
        if text("type") == Some("use")
            && let Some(of) = text("of").and_then(|of| of.parse().ok())
            && let Some(component) = self.doc.component(&of)
        {
            notes.push(format!("shows \"{}\"", component.layer.name()));
        }
        let children = children.and_then(Json::as_array);
        let hidden = children.map_or(0, |all| all.iter().filter(|one| one.is_string()).count());
        match hidden {
            0 => {}
            1 => notes.push("1 layer in it, not shown".to_owned()),
            count => notes.push(format!("{count} layers in it, not shown")),
        }
        if notes.is_empty() {
            return String::new();
        }
        format!("  // {}", notes.join(", "))
    }

    pub fn letters(&self) -> usize {
        self.written.iter().map(|(_, line)| line.len() + 1).sum()
    }

    /// How many levels there is room for in this many letters.
    pub fn levels_within(&self, letters: usize) -> usize {
        let mut levels: Vec<usize> = Vec::new();
        for (depth, line) in &self.written {
            if levels.len() <= *depth {
                levels.resize(depth + 1, 0);
            }
            levels[*depth] += line.len() + 1;
        }
        let mut sum = 0;
        let fit = levels.iter().take_while(|level| {
            sum += **level;
            sum <= letters
        });
        fit.count()
    }

    pub fn finish(self) -> Vec<String> {
        let mut lines: Vec<String> = self.written.into_iter().map(|(_, line)| line).collect();
        if self.lost > 0 {
            lines.push(format!("… {} more layers were left out", self.lost));
        }
        lines
    }
}

#[cfg(test)]
#[path = "say_tests.rs"]
mod tests;
