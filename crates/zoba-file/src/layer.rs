//
//  Zoba
//  layer.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A layer, as one line of the file describes it.

use std::sync::Arc;

use serde_json::{Value as Json, json};

use crate::{
    Bind, Color, Expected, Id, JsonMap, Key, LayoutMode, Name, Overrides, Path, Real, Size, Theme,
    Value,
};

/// Where a use keeps those changes to its parts that Zoba 0.2.3 and older
/// don't know. Those show a use without any of its changes when they find such
/// a key in `override`, and keep a key that they don't know on the use itself.
const PARTS: &str = "parts";

/// The keys that belong there.
const NEWER: [Key; 2] = [Key::Go, Key::Stay];

/// What a layer is.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A box that can hold and arrange other layers.
    Frame,
    /// Layers moved together.
    Group,
    /// A rectangle.
    Rect,
    /// An ellipse, ring or arc.
    Ellipse,
    /// A regular polygon.
    Polygon,
    /// Any outline.
    Path,
    /// Words.
    Text,
    /// An icon from a collection.
    Icon,
    /// A component, used.
    Use,
    /// Layers drawn by a script.
    Script,
    /// A live web page.
    Web,
    /// A sticky note.
    Note,
    /// A kind this version doesn't know. It is kept, but not drawn.
    Other(Name),
}

impl Kind {
    /// Every kind this version knows.
    pub const ALL: &[Self] = &[
        Self::Frame,
        Self::Group,
        Self::Rect,
        Self::Ellipse,
        Self::Polygon,
        Self::Path,
        Self::Text,
        Self::Icon,
        Self::Use,
        Self::Script,
        Self::Web,
        Self::Note,
    ];

    /// Its name in the file.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Frame => "frame",
            Self::Group => "group",
            Self::Rect => "rect",
            Self::Ellipse => "ellipse",
            Self::Polygon => "polygon",
            Self::Path => "path",
            Self::Text => "text",
            Self::Icon => "icon",
            Self::Use => "use",
            Self::Script => "script",
            Self::Web => "web",
            Self::Note => "note",
            Self::Other(name) => name,
        }
    }

    /// The kind a name stands for.
    #[must_use]
    pub fn from_name(name: &str) -> Self {
        Self::ALL
            .iter()
            .find(|kind| kind.name() == name)
            .cloned()
            .unwrap_or_else(|| Self::Other(name.into()))
    }

    /// Whether layers can go inside it.
    #[must_use]
    pub const fn holds_layers(&self) -> bool {
        matches!(self, Self::Frame | Self::Group)
    }
}

/// The keys a layer sets, in file order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Props(Vec<(Key, Value)>);

impl Props {
    /// Reads known keys only.
    ///
    /// # Errors
    ///
    /// Names the first key that isn't one, or whose value doesn't fit.
    pub fn from_json(map: &JsonMap) -> Result<Self, Expected> {
        let mut props = Self::default();
        for (name, json) in map {
            let key: Key = name
                .parse()
                .map_err(|()| Expected::new("a key a layer can have", &json!(name)))?;
            props.set(key, key.read(json)?);
        }
        Ok(props)
    }

    /// The keys and values as the file writes them.
    #[must_use]
    pub fn to_json(&self) -> JsonMap {
        self.0
            .iter()
            .map(|(key, value)| (key.name().to_owned(), value.to_json()))
            .collect()
    }

    /// What a key is set to.
    #[must_use]
    pub fn get(&self, key: Key) -> Option<&Value> {
        self.0
            .binary_search_by_key(&key, |(key, _)| *key)
            .ok()
            .map(|at| &self.0[at].1)
    }

    /// Sets a key.
    pub fn set(&mut self, key: Key, value: Value) {
        match self.0.binary_search_by_key(&key, |(key, _)| *key) {
            Ok(at) => self.0[at].1 = value,
            Err(at) => self.0.insert(at, (key, value)),
        }
    }

    /// Clears a key, and gives back what it was.
    pub fn remove(&mut self, key: Key) -> Option<Value> {
        self.0
            .binary_search_by_key(&key, |(key, _)| *key)
            .ok()
            .map(|at| self.0.remove(at).1)
    }

    /// Every key that is set.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (Key, &Value)> {
        self.0.iter().map(|(key, value)| (*key, value))
    }

    /// Whether nothing is set.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// How many keys are set.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.0.len()
    }

    /// Sets everything `other` sets.
    pub fn extend(&mut self, other: &Self) {
        for (key, value) in other.iter() {
            self.set(key, value.clone());
        }
    }
}

impl FromIterator<(Key, Value)> for Props {
    fn from_iter<T: IntoIterator<Item = (Key, Value)>>(items: T) -> Self {
        let mut props = Self::default();
        for (key, value) in items {
            props.set(key, value);
        }
        props
    }
}

/// One layer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layer {
    /// Its ID.
    pub id: Id,
    /// The page or layer it is in, or the slot of a use.
    pub parent: Path,
    /// What it is.
    pub kind: Kind,
    /// What it sets. Values that change nothing are left out.
    props: Props,
    /// Keys this version doesn't know, kept as they came.
    pub extra: Option<Arc<JsonMap>>,
}

impl Layer {
    /// A layer with nothing set.
    #[must_use]
    pub fn new(id: Id, parent: impl Into<Path>, kind: Kind) -> Self {
        Self {
            id,
            parent: parent.into(),
            kind,
            props: Props::default(),
            extra: None,
        }
    }

    /// Reads a layer's line. Keys this version doesn't know are kept, and so
    /// is a known key whose value doesn't fit, which `odd` is told about.
    ///
    /// # Errors
    ///
    /// Fails without a proper ID, parent and type, which leave nothing to keep.
    pub fn from_json(map: &JsonMap, mut odd: impl FnMut(Expected)) -> Result<Self, Expected> {
        let text = |key: &'static str| match map.get(key) {
            Some(json) => json
                .as_str()
                .ok_or_else(|| Expected::new("text", json).at(key)),
            None => Err(Expected::missing("text").at(key)),
        };
        let id = text("layer")?;
        let parent = text("in")?;
        let mut layer = Self::new(
            id.parse().map_err(|_| {
                Expected::new("an ID of 8 letters and digits", &json!(id)).at("layer")
            })?,
            parent
                .parse::<Path>()
                .map_err(|_| Expected::new("a page's or layer's ID", &json!(parent)).at("in"))?,
            Kind::from_name(text("type")?),
        );
        let mut extra = JsonMap::new();
        for (name, json) in map {
            if matches!(name.as_str(), "layer" | "in" | "type") {
                continue;
            }
            if (name == Key::Override.name() || name == PARTS)
                && let Ok((known, rest)) =
                    Overrides::read_known(json, &mut |error| odd(error.at(name)))
            {
                // One key from a later version is no reason to show a use
                // without all the others.
                let mut all = match layer.get(Key::Override) {
                    Some(Value::Overrides(all)) => (**all).clone(),
                    _ => Overrides::default(),
                };
                all.extend(known);
                layer.set(Key::Override, Value::Overrides(all.into()));
                if !rest.is_empty() {
                    extra.insert(name.clone(), Json::Object(rest));
                }
                continue;
            }
            match name.parse::<Key>().map(|key| (key, key.read(json))) {
                Ok((key, Ok(value))) => layer.set(key, value),
                Ok((_, Err(error))) => {
                    odd(error);
                    extra.insert(name.clone(), json.clone());
                }
                Err(()) => {
                    extra.insert(name.clone(), json.clone());
                }
            }
        }
        if !extra.is_empty() {
            extra.sort_keys();
            layer.extra = Some(extra.into());
        }
        Ok(layer)
    }

    /// The layer's line.
    #[must_use]
    pub fn to_json(&self) -> JsonMap {
        let mut map = JsonMap::new();
        map.insert("layer".into(), json!(self.id.as_str()));
        map.insert("in".into(), json!(self.parent.to_string()));
        map.insert("type".into(), json!(self.kind.name()));
        for (key, value) in self.props.iter() {
            map.insert(key.name().into(), value.to_json());
        }
        if let Some(newer) = map.get_mut(Key::Override.name()).and_then(take_newer) {
            let own = map.get(Key::Override.name()).and_then(Json::as_object);
            if own.is_some_and(JsonMap::is_empty) {
                map.shift_remove(Key::Override.name());
            }
            map.insert(PARTS.into(), newer);
        }
        if let Some(extra) = &self.extra {
            for (name, json) in extra.iter() {
                match map.get_mut(name) {
                    None => {
                        map.insert(name.clone(), json.clone());
                    }
                    Some(known) if name == Key::Override.name() || name == PARTS => {
                        add_unknown(known, json);
                    }
                    Some(_) => {}
                }
            }
        }
        map
    }

    /// What it sets.
    #[must_use]
    pub const fn props(&self) -> &Props {
        &self.props
    }

    /// What a key is set to.
    #[must_use]
    pub fn get(&self, key: Key) -> Option<&Value> {
        self.props.get(key)
    }

    /// Sets a key, or clears it when the value is what the layer does anyway.
    pub fn set(&mut self, key: Key, value: Value) {
        if key.is_default(&self.kind, &value) {
            self.props.remove(key);
        } else {
            self.props.set(key, value);
        }
    }

    /// Sets a key, and gives the layer back.
    #[must_use]
    pub fn with(mut self, key: Key, value: Value) -> Self {
        self.set(key, value);
        self
    }

    /// Clears a key.
    pub fn remove(&mut self, key: Key) -> Option<Value> {
        self.props.remove(key)
    }

    /// Its name, or its kind when it has none.
    #[must_use]
    pub fn name(&self) -> &str {
        match self.get(Key::Name) {
            Some(Value::Words(name)) => name,
            _ => self.kind.name(),
        }
    }

    /// Whether a toggle is on, taking one that follows a variable as off.
    #[must_use]
    pub fn is_on(&self, key: Key) -> bool {
        self.get(key) == Some(&Value::Toggle(Bind::Is(true)))
    }

    /// Whether others can use it.
    #[must_use]
    pub fn is_component(&self) -> bool {
        self.is_on(Key::Component)
    }

    /// Whether what is in it are the variants of one component.
    #[must_use]
    pub fn has_variants(&self) -> bool {
        self.get(Key::Variants).is_some()
    }

    /// How it places its children.
    #[must_use]
    pub fn layout(&self) -> LayoutMode {
        match self.get(Key::Layout) {
            Some(Value::Layout(mode)) => *mode,
            _ => LayoutMode::Free,
        }
    }

    /// The axis values it sets for itself and everything inside.
    #[must_use]
    pub fn theme(&self) -> Option<&Theme> {
        match self.get(Key::Theme) {
            Some(Value::Theme(theme)) => Some(theme),
            _ => None,
        }
    }

    /// A plain number, when the key holds one that doesn't follow a variable.
    #[must_use]
    pub fn number(&self, key: Key) -> Option<f64> {
        match self.get(key) {
            Some(Value::Number(Bind::Is(value)) | Value::Size(Size::Is(Bind::Is(value)))) => {
                Some(value.get())
            }
            _ => None,
        }
    }

    /// Moves it to a plain place.
    pub fn place(&mut self, x: f64, y: f64) {
        self.set(Key::X, Value::Number(Bind::Is(Real::clamped(x))));
        self.set(Key::Y, Value::Number(Bind::Is(Real::clamped(y))));
    }
}

/// Takes out of the changes to parts of a use what older versions don't know.
fn take_newer(known: &mut Json) -> Option<Json> {
    let parts = known.as_object_mut()?;
    let mut newer = JsonMap::new();
    for (part, keys) in parts.iter_mut() {
        let Some(keys) = keys.as_object_mut() else {
            continue;
        };
        let own: JsonMap = NEWER
            .iter()
            .filter_map(|key| Some((key.name().to_owned(), keys.shift_remove(key.name())?)))
            .collect();
        if !own.is_empty() {
            newer.insert(part.clone(), own.into());
        }
    }
    parts.retain(|part, keys| {
        !newer.contains_key(part) || keys.as_object().is_none_or(|keys| !keys.is_empty())
    });
    (!newer.is_empty()).then(|| newer.into())
}

/// Puts back what a later version said about parts of a use, beside what this
/// one knows of them.
fn add_unknown(known: &mut Json, unknown: &Json) {
    let (Some(parts), Some(others)) = (known.as_object_mut(), unknown.as_object()) else {
        return;
    };
    for (part, others) in others {
        let Some(keys) = parts.get_mut(part).and_then(Json::as_object_mut) else {
            parts.insert(part.clone(), others.clone());
            continue;
        };
        for (key, value) in others.as_object().into_iter().flatten() {
            keys.entry(key.clone()).or_insert_with(|| value.clone());
        }
    }
    parts.sort_keys();
}

/// A canvas of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    /// Its ID.
    pub id: Id,
    /// Its name.
    pub name: Name,
    /// The colour behind everything on it.
    pub background: Option<Bind<Color>>,
    /// Lines that layers catch on.
    pub guides: Guides,
    /// Keys this version doesn't know.
    pub extra: Option<Arc<JsonMap>>,
}

/// The guides of a page: lines from one end of it to the other.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Guides {
    /// How far right those are that go down.
    pub x: Vec<Real>,
    /// How far down those are that go across.
    pub y: Vec<Real>,
}

impl Guides {
    /// Whether there are none.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.x.is_empty() && self.y.is_empty()
    }

    /// Reads `{"x": [120], "y": [80]}`.
    ///
    /// # Errors
    ///
    /// Says what else there is instead.
    pub fn from_json(json: &Json) -> Result<Self, Expected> {
        let what = "guides, such as {\"x\": [120], \"y\": [80]}";
        let map = json.as_object().ok_or_else(|| Expected::new(what, json))?;
        let mut guides = Self::default();
        for (name, json) in map {
            let list = match name.as_str() {
                "x" => &mut guides.x,
                "y" => &mut guides.y,
                _ => return Err(Expected::new("`x` or `y`", &json!(name))),
            };
            let all = json
                .as_array()
                .map_or(std::slice::from_ref(json), Vec::as_slice);
            for json in all {
                let at = json.as_f64().and_then(Real::new);
                let at = at.ok_or_else(|| Expected::new("a number", json).at(name))?;
                if !list.contains(&at) {
                    list.push(at);
                }
            }
        }
        Ok(guides)
    }

    /// Writes them the way they are read.
    #[must_use]
    pub fn to_json(&self) -> Json {
        let mut map = JsonMap::new();
        for (name, list) in [("x", &self.x), ("y", &self.y)] {
            if !list.is_empty() {
                let all = list.iter().map(|at| at.to_json()).collect();
                map.insert(name.into(), Json::Array(all));
            }
        }
        Json::Object(map)
    }
}

impl Page {
    /// An empty page.
    #[must_use]
    pub fn new(id: Id, name: &str) -> Self {
        Self {
            id,
            name: name.into(),
            background: None,
            guides: Guides::default(),
            extra: None,
        }
    }

    pub(crate) fn from_json(map: &JsonMap) -> Result<Self, Expected> {
        let id = &map["page"];
        Ok(Self {
            id: id
                .as_str()
                .and_then(|id| id.parse().ok())
                .ok_or_else(|| Expected::new("an ID of 8 letters and digits", id).at("page"))?,
            name: map
                .get("name")
                .and_then(Json::as_str)
                .unwrap_or("Page")
                .into(),
            background: map
                .get("background")
                .map(Bind::color)
                .transpose()
                .map_err(|error| error.at("background"))?,
            guides: map
                .get("guides")
                .map(Guides::from_json)
                .transpose()
                .map_err(|error| error.at("guides"))?
                .unwrap_or_default(),
            extra: crate::file::extra(map, &["page", "name", "background", "guides"]),
        })
    }

    pub(crate) fn to_json(&self) -> JsonMap {
        let mut map = JsonMap::new();
        map.insert("page".into(), json!(self.id.as_str()));
        map.insert("name".into(), json!(*self.name));
        if let Some(background) = &self.background {
            map.insert("background".into(), background.to_json());
        }
        if !self.guides.is_empty() {
            map.insert("guides".into(), self.guides.to_json());
        }
        crate::file::put_extra(&mut map, self.extra.as_ref());
        map
    }
}

#[cfg(test)]
#[path = "layer_tests.rs"]
mod tests;
