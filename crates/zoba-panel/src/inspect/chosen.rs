//
//  Zoba
//  chosen.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The layers a panel is about, and what they have in common.

use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::Arc};

use serde_json::{Value as Json, json};
use zoba_doc::{Document, Node, Part, Rect, UNSHARED, VarTable, expand};
use zoba_file::{
    Id, JsonMap, Key, Kind, Layer, LayoutMode, Name, Path, Ref, Refs, Run, Size, Theme, Value,
};
use zoba_hand::Hand;
use zoba_view::View;

use super::{
    change::Change,
    way::{Way, whole},
};
use crate::rows::chain;

/// The paper of a note that has no colour of its own.
const PAPER: &str = "#FEE79A";

/// Libraries of libraries are followed this far.
const DEEPEST: usize = 4;

/// One of the layers.
#[derive(Clone, Debug)]
pub(super) struct One {
    pub path: Path,
    /// What it shows: for a use, its component's outermost layer.
    pub kind: Kind,
    /// Its keys, with what a component says.
    pub layer: Arc<Layer>,
    /// The component it is a use of.
    pub of: Option<Ref>,
}

/// The layers a field is for.
#[derive(Clone, Debug)]
pub(super) struct Chosen {
    view: Arc<View>,
    pub ones: Rc<[One]>,
    /// The style of the letters that are selected, while somebody types.
    letters: Option<Rc<JsonMap>>,
    /// The themes layers are shown in, once somebody asked.
    themes: Rc<RefCell<HashMap<Path, Theme>>>,
}

/// Says the names of a library the way a design that uses it does.
struct Abroad(String);

impl Refs for Abroad {
    fn var(&mut self, name: &Name) -> Option<Name> {
        Some(format!("{}:{name}", self.0).into())
    }

    fn component(&mut self, of: &Ref) -> Option<Ref> {
        let name = format!("{}:{of}", self.0);
        name.parse().ok()
    }
}

/// What a design calls another one that it gets something from.
fn library(doc: &Document, wanted: &Document, depth: usize) -> Option<String> {
    let linked = doc.linked();
    let own = linked
        .iter()
        .find(|(_, own)| std::ptr::eq(own.as_ref(), wanted))
        .map(|(name, _)| name.to_string());
    if own.is_some() || depth == 0 {
        return own;
    }
    linked.iter().find_map(|(name, own)| {
        let inner = library(own, wanted, depth - 1)?;
        Some(format!("{name}:{inner}"))
    })
}

impl One {
    fn plain(layer: &Arc<Layer>) -> Self {
        Self {
            path: layer.id.into(),
            kind: layer.kind.clone(),
            layer: Arc::clone(layer),
            of: None,
        }
    }

    fn part(doc: &Document, part: &Part<'_>) -> Self {
        let mut layer = Arc::clone(&part.layer);
        if !std::ptr::eq(doc, part.doc) || !part.outer.is_empty() {
            for (key, value) in part.layer.props().iter() {
                let home = part.doc_for(key);
                if std::ptr::eq(doc, home) {
                    continue;
                }
                let name = library(doc, home, DEEPEST);
                let here = name.and_then(|name| value.map_refs(&mut Abroad(name)));
                if let Some(here) = here {
                    Arc::make_mut(&mut layer).set(key, here);
                }
            }
        }
        let of = part.of.clone().map(|of| {
            let home = part.shows.first().map(|shown| shown.doc);
            let name = home.and_then(|home| library(doc, home, DEEPEST));
            // It may have been named from here already.
            let is_known = doc.component(&of).is_some();
            let here = name.filter(|_| !is_known);
            here.and_then(|name| Abroad(name).component(&of))
                .unwrap_or(of)
        });
        Self {
            path: part.path.clone(),
            kind: layer.kind.clone(),
            layer,
            of,
        }
    }

    /// Whether a key means anything here.
    pub fn fits(&self, key: Key) -> bool {
        key.fits(&self.kind)
    }

    /// Its width or height, the way it says it.
    pub fn size(&self, key: Key) -> Option<&Size> {
        match self.layer.get(key) {
            Some(Value::Size(size)) => Some(size),
            _ => None,
        }
    }

    pub fn layout(&self) -> LayoutMode {
        match self.layer.get(Key::Layout) {
            Some(Value::Layout(mode)) => *mode,
            _ => LayoutMode::Free,
        }
    }
}

impl Chosen {
    /// What is selected.
    pub fn of(hand: &Hand, letters: Option<JsonMap>) -> Self {
        let mut chosen = Self::these(hand, hand.picked());
        let is_one = chosen.ones.len() == 1;
        chosen.letters = letters.filter(|_| is_one).map(Rc::new);
        chosen
    }

    /// Certain layers or parts.
    pub fn these(hand: &Hand, paths: &[Path]) -> Self {
        let view = Arc::clone(hand.view());
        let ones = {
            let doc = view.doc();
            let mut uses: HashMap<Id, Option<Part<'_>>> = HashMap::new();
            let ones = paths.iter().filter_map(|path| {
                let layer = doc.layer(path.first())?;
                if path.as_id().is_some() && layer.kind != Kind::Use {
                    return Some(One::plain(layer));
                }
                let whole = uses
                    .entry(path.first())
                    .or_insert_with(|| expand(doc, path.first()));
                Some(One::part(doc, whole.as_ref()?.find(path)?))
            });
            ones.collect()
        };
        Self {
            view,
            ones,
            letters: None,
            themes: Rc::default(),
        }
    }

    /// Other layers or parts of the same design.
    pub fn others(&self, paths: &[Path]) -> Self {
        let doc = self.doc();
        let ones = paths.iter().filter_map(|path| {
            let whole = expand(doc, path.first())?;
            Some(One::part(doc, whole.find(path)?))
        });
        let ones = ones.collect();
        Self {
            ones,
            letters: None,
            ..self.clone()
        }
    }

    /// Those of them that pass a test. `None` when none do.
    pub fn only(&self, test: impl Fn(&One) -> bool) -> Option<Self> {
        let ones: Rc<[One]> = self.ones.iter().filter(|one| test(one)).cloned().collect();
        let chosen = Self {
            ones,
            ..self.clone()
        };
        (!chosen.ones.is_empty()).then_some(chosen)
    }

    pub fn doc(&self) -> &Document {
        self.view.doc()
    }

    pub const fn view(&self) -> &Arc<View> {
        &self.view
    }

    pub fn first(&self) -> &One {
        &self.ones[0]
    }

    /// The only one there is.
    pub fn single(&self) -> Option<&One> {
        match &*self.ones {
            [one] => Some(one),
            _ => None,
        }
    }

    /// Looks at a layer the way it is shown, and at what it is in. `None`
    /// when it is hidden.
    pub fn look<T>(&self, one: &One, look: impl FnOnce(&Node, Option<&Node>) -> T) -> Option<T> {
        let laid = self.view.holder(&one.path)?;
        let placed = laid.find(&one.path)?;
        Some(look(placed.node, placed.parent))
    }

    /// The box of a layer in what it is in, before it is turned.
    pub fn rect(&self, one: &One) -> Option<Rect> {
        self.look(one, |node, _| node.rect)
    }

    /// The layout of what a layer is in. `None` when it is on the page.
    pub fn around(&self, one: &One) -> Option<LayoutMode> {
        self.look(one, |_, parent| parent.map(|own| own.layout.mode))
            .flatten()
    }

    /// Whether a layout says where it is.
    pub fn flows(&self, one: &One) -> bool {
        let is_free = self.look(one, |node, _| node.free).unwrap_or(true);
        !is_free && self.around(one).is_some_and(|own| own != LayoutMode::Free)
    }

    /// What a layer says for a key, written out in full. `null` when it says
    /// nothing.
    pub fn value(&self, one: &One, key: Key) -> Json {
        let letters = self.letters.as_ref();
        let own = letters.and_then(|letters| letters.get(key.name()));
        // Where the letters differ, the text says what is usual.
        let own = own.filter(|own| !own.is_null());
        let of = || match (key, &one.of) {
            (Key::Of, Some(of)) => Some(json!(of.to_string())),
            _ => None,
        };
        let value = own
            .cloned()
            .or_else(of)
            .or_else(|| one.layer.get(key).map(Value::to_json));
        let implied = || match (key, &one.kind) {
            (Key::Fill, Kind::Text | Kind::Icon) => json!("#000000"),
            (Key::Fill, Kind::Note) => json!(PAPER),
            _ => Json::Null,
        };
        whole(key, value.unwrap_or_else(implied))
    }

    /// What a layer has somewhere.
    pub fn at(&self, one: &One, way: &Way) -> Option<Json> {
        way.get(&self.value(one, way.key)).cloned()
    }

    /// Whether the stretches of a text differ from each other here. While
    /// somebody types, it is about those that are selected.
    pub fn differs_inside(&self, one: &One, key: Key) -> bool {
        if let Some(letters) = &self.letters {
            return letters.get(key.name()).is_some_and(Json::is_null);
        }
        Run::KEYS.contains(&key)
            && matches!(one.layer.get(Key::Runs), Some(Value::Runs(runs))
                if runs.iter().any(|run| run.style.get(key).is_some()))
    }

    /// Whether they are about letters inside a text, and not about layers.
    pub const fn are_letters(&self) -> bool {
        self.letters.is_some()
    }

    /// What all of them have somewhere, `usual` standing for those that say
    /// nothing. `None` when they differ.
    pub fn same(&self, way: &Way, usual: &Json) -> Option<Json> {
        let own = |one: &One| self.at(one, way).unwrap_or_else(|| usual.clone());
        let first = self.first();
        let value = own(first);
        let is_same = |one: &One| {
            // Most are the same all through, which is quick to see.
            let is_whole =
                one.kind == first.kind && one.layer.get(way.key) == first.layer.get(way.key);
            is_whole || own(one) == value
        };
        let differs = self
            .ones
            .iter()
            .any(|one| self.differs_inside(one, way.key));
        (!differs && self.ones[1..].iter().all(is_same)).then_some(value)
    }

    /// What is so of all of them. `None` when they differ.
    pub fn agree<T: PartialEq>(&self, own: impl Fn(&One) -> T) -> Option<T> {
        let value = own(self.first());
        let mut others = self.ones[1..].iter();
        others.all(|one| own(one) == value).then_some(value)
    }

    /// The theme a layer is shown in.
    pub fn theme(&self, one: &One) -> Theme {
        if self.doc().axes().is_empty() {
            return Theme::default();
        }
        if let Some(theme) = self.themes.borrow().get(&one.path) {
            return theme.clone();
        }
        let theme = self.theme_of(one);
        self.themes
            .borrow_mut()
            .insert(one.path.clone(), theme.clone());
        theme
    }

    fn theme_of(&self, one: &One) -> Theme {
        fn own(layer: &Layer, around: &Theme) -> Theme {
            match layer.get(Key::Theme) {
                Some(Value::Theme(theme)) => around.with(theme),
                _ => around.clone(),
            }
        }
        let doc = self.doc();
        let id = one.path.first();
        let mut holders: Vec<&Arc<Layer>> = doc.above(id).collect();
        holders.reverse();
        let around = holders
            .into_iter()
            .fold(self.view.theme().clone(), |all, layer| own(layer, &all));
        let whole = expand(doc, id);
        let way = whole.as_ref().map(|whole| chain(whole, &one.path));
        let set = way
            .unwrap_or_default()
            .into_iter()
            .fold(around, |all, part| own(&part.layer, &all));
        VarTable::new(doc).theme(&set)
    }

    /// What a variable comes to for a layer.
    pub fn follow(&self, one: &One, name: &str) -> Option<Json> {
        let theme = self.theme(one);
        let table = VarTable::new(self.doc());
        Some(table.value(name, &theme)?.to_json())
    }

    /// Something that is somewhere, or what the variable there comes to.
    pub fn plain(&self, one: &One, way: &Way, value: &Json) -> Option<Json> {
        match way.follows(value) {
            Some(name) => self.follow(one, &name),
            None => Some(value.clone()),
        }
    }

    /// The number a layer has somewhere, or the one its variable has.
    pub fn number(&self, one: &One, way: &Way, usual: f64) -> Option<f64> {
        match self.at(one, way) {
            None => Some(usual),
            Some(value) => self.plain(one, way, &value)?.as_f64(),
        }
    }

    /// The change that puts something somewhere in each of them. `value` says
    /// what, and `null` goes back to what it is when nobody says. `None` when
    /// it can't be said for one of them.
    pub fn put(
        &self,
        thing: &str,
        way: &Way,
        value: impl Fn(&One) -> Option<Json>,
    ) -> Option<Change> {
        let each = self.ones.iter().map(|one| {
            let new = value(one)?;
            let new = if way.is_key() {
                new
            } else {
                way.put(self.value(one, way.key), new)
            };
            let keys = JsonMap::from_iter([(way.key.name().to_owned(), new)]);
            Some((one.path.clone(), keys))
        });
        Some(Change::Keys {
            thing: thing.into(),
            each: each.collect::<Option<_>>()?,
        })
    }

    /// Whether a use says something else for a key than its component.
    pub fn is_changed(&self, one: &One, key: Key) -> bool {
        let Some(user) = self.doc().layer(one.path.first()) else {
            return false;
        };
        if user.kind != Kind::Use {
            return false;
        }
        if UNSHARED.contains(&key) && one.path.as_id().is_some() {
            return false;
        }
        let is_said = match one.path.inner() {
            None => user.get(key).is_some(),
            Some(inner) => matches!(user.get(Key::Override), Some(Value::Overrides(all))
                if all.0.get(&inner).is_some_and(|props| props.get(key).is_some())),
        };
        let name = || self.promised(one, key);
        is_said || name().is_some_and(|name| sets(user, &name))
    }

    /// The name a component gives to a key of one of its parts.
    fn promised(&self, one: &One, key: Key) -> Option<Name> {
        let whole = expand(self.doc(), one.path.first())?;
        let shown = whole.shows.first()?;
        let inner = one.path.inner().unwrap_or_else(|| shown.layer.id.into());
        let Some(Value::PropDefs(props)) = shown.layer.get(Key::Props) else {
            return None;
        };
        let mut all = props.0.iter();
        all.find(|(_, def)| def.layer == inner && def.key == key)
            .map(|(name, _)| Name::clone(name))
    }
}

/// Whether a use says something for a name of its component.
fn sets(user: &Layer, name: &str) -> bool {
    matches!(user.get(Key::Set), Some(Value::Set(set)) if set.0.contains_key(name))
}

#[cfg(test)]
#[path = "chosen_tests.rs"]
mod tests;
