//
//  Zoba
//  cells.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The cells most things are made of: numbers, words, colours, switches and
//! picks. Each is for something in a layer, whatever that is.

use std::{rc::Rc, sync::Arc};

use serde_json::{Value as Json, json};
use zoba_doc::{Document, EditError, Fill, FillKind, VarTable, Why};
use zoba_file::{Color, Id, JsonMap, Key, Name, Theme, Value, VarValue};

use super::{
    Button, Cell, Change, Did, Field, Links, Offer, Offers, Opens, Room, Shows, Swatch, capital,
    chosen::{Chosen, One},
    pot::{Dab, Shade},
    way::Way,
};
use crate::{
    number,
    search::{Wanted, best},
};

/// What a field says when the layers differ.
pub(super) const MIXED: &str = "Mixed";

/// What a cell is about.
#[derive(Clone, Debug)]
pub(super) struct Topic {
    /// The layers it is for.
    pub chosen: Chosen,
    /// What it is of them.
    pub way: Way,
    /// What stands in front of it.
    pub label: Arc<str>,
    /// What it is in a sentence, such as "width".
    pub about: Arc<str>,
    /// The type of variable it can follow.
    pub kind: Option<&'static str>,
    /// Whether it stands for all that the key holds, though it is inside it.
    pub is_whole: bool,
}

/// What a number can be.
#[derive(Clone, Copy, Debug)]
pub(super) struct Number {
    /// What it is when nobody says.
    pub usual: f64,
    /// How many of what is shown make one of what is kept.
    pub per: f64,
    /// What stands after it.
    pub unit: &'static str,
    /// The least it can be, as it is kept.
    pub least: f64,
    /// The most.
    pub most: f64,
    /// How much one press of an arrow key is, as it is shown.
    pub step: f64,
    /// Whether it is an angle, which goes on from the start after the end.
    pub turns: bool,
    /// Whether it counts something, so that it has no fraction.
    pub is_whole: bool,
}

impl Default for Number {
    fn default() -> Self {
        Self {
            usual: 0.0,
            per: 1.0,
            unit: "",
            least: f64::NEG_INFINITY,
            most: f64::INFINITY,
            step: 1.0,
            turns: false,
            is_whole: false,
        }
    }
}

impl Number {
    /// A length, which is never less than nothing.
    pub const LENGTH: Self = Self {
        usual: 0.0,
        per: 1.0,
        unit: "",
        least: 0.0,
        most: f64::INFINITY,
        step: 1.0,
        turns: false,
        is_whole: false,
    };

    /// How many of something there are: at least one.
    pub const COUNT: Self = Self {
        usual: 1.0,
        least: 1.0,
        most: 200.0,
        is_whole: true,
        ..Self::LENGTH
    };

    /// A share of something, in percent.
    pub const SHARE: Self = Self {
        usual: 1.0,
        per: 100.0,
        unit: "%",
        least: 0.0,
        most: 1.0,
        step: 1.0,
        turns: false,
        is_whole: false,
    };

    /// The same, with something else when nobody says.
    pub const fn usually(self, usual: f64) -> Self {
        Self { usual, ..self }
    }

    pub fn show(&self, value: f64) -> String {
        format!("{}{}", number::show(value * self.per), self.unit)
    }

    /// A field with this in it. `None` when the layers differ.
    pub fn field(&self, now: Option<String>) -> Field {
        let is_mixed = now.is_none();
        let text: Arc<str> = now.unwrap_or_else(|| MIXED.to_owned()).into();
        Field {
            typed: if is_mixed {
                "".into()
            } else {
                Arc::clone(&text)
            },
            text,
            is_mixed,
            step: Some(self.step),
            ..Field::default()
        }
    }

    /// What somebody typed, when it was `now`.
    pub fn read(&self, words: &str, now: Option<f64>) -> Option<f64> {
        let value = number::read(words, now.map(|now| now * self.per))?;
        Some(self.fit(value / self.per))
    }

    /// The nearest it can be.
    pub fn fit(&self, value: f64) -> f64 {
        if self.turns {
            // From just past the left half round to all of the right.
            let turn = value.rem_euclid(360.0);
            return if turn > 180.0 { turn - 360.0 } else { turn };
        }
        let value = if self.is_whole { value.round() } else { value };
        value.max(self.least).min(self.most)
    }
}

/// How a number is written down: without a fraction when it has none.
#[expect(
    clippy::cast_possible_truncation,
    reason = "only numbers this small are written this way"
)]
pub(super) fn plain(value: f64) -> Json {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        json!(value as i64)
    } else {
        json!(value)
    }
}

/// A colour that is so solid, from 0 to 1.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "kept between nothing and all of it first"
)]
pub(super) fn solid(color: Color, share: f64) -> Color {
    color.with_alpha((share.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// How solid a colour is, in whole hundredths. Its 255 steps don't fit those.
pub(super) fn share_of(color: Color) -> f64 {
    (f64::from(color.alpha()) * 100.0).round() / 100.0
}

/// A swatch of one colour.
pub(super) fn swatch(color: Color) -> Swatch {
    Swatch(vec![Fill {
        kind: FillKind::Solid(color),
        opacity: 1.0,
        blend: zoba_file::Blend::Normal,
    }])
}

/// A colour somebody typed.
pub(super) fn read_color(words: &str) -> Option<Color> {
    words.trim().parse().ok()
}

pub(super) fn color_of(value: &Json) -> Option<Color> {
    value.as_str()?.parse().ok()
}

/// What a variable's value looks like in a list.
fn described(value: &VarValue) -> (String, Option<Swatch>) {
    let json = value.to_json();
    match value {
        VarValue::Color(_) => {
            let color = color_of(&json);
            let words = color.map(|color| color.to_string());
            (words.unwrap_or_default(), color.map(swatch))
        }
        VarValue::Number(_) => (json.as_f64().map_or_default(number::show), None),
        VarValue::Toggle(_) => {
            let is_on = json.as_bool().unwrap_or_default();
            (if is_on { "On" } else { "Off" }.to_owned(), None)
        }
        VarValue::Text(_) => (json.as_str().unwrap_or_default().to_owned(), None),
    }
}

/// Words as they are, also those that had to be marked as such.
pub(super) fn literal(value: &Json) -> String {
    let own = value.get("text").unwrap_or(value);
    own.as_str().unwrap_or_default().to_owned()
}

/// The words of the file that something can be, each with what it is called.
pub(super) type Options = Rc<[(Arc<str>, Arc<str>)]>;

/// Those that are always the same.
pub(super) fn options(all: &[(&str, &str)]) -> Options {
    let own = all.iter();
    own.map(|(word, title)| (Arc::from(*word), Arc::from(*title)))
        .collect()
}

/// The offers whose names fit what somebody types, best first.
pub(super) fn fitting(all: Vec<Offer>, words: &str) -> Vec<Offer> {
    let wanted = Wanted::new(words.trim().trim_start_matches('$'));
    if wanted.is_anything() {
        return all;
    }
    let fits = best(&wanted, all, |offer| {
        (offer.title.to_string(), String::new())
    });
    fits.into_iter().map(|(offer, _)| offer).collect()
}

/// The variables of a type, as they are for the first of some layers.
pub(super) fn variables(chosen: &Chosen, kind: &str) -> Vec<Offer> {
    variables_in(chosen.doc(), &chosen.theme(chosen.first()), kind)
}

/// The variables of a type in a theme, the design's own first.
pub(super) fn variables_in(doc: &Document, theme: &Theme, kind: &str) -> Vec<Offer> {
    let table = VarTable::new(doc);
    let own = doc.vars().iter().map(|var| var.name.to_string());
    let borrowed = doc.linked().iter().flat_map(|(library, linked)| {
        let vars = linked.vars().iter();
        vars.map(move |var| format!("{library}:{}", var.name))
    });
    own.chain(borrowed)
        .filter_map(|name| {
            let value = table.value(&name, theme)?;
            if value.type_name() != kind {
                return None;
            }
            let (note, swatch) = described(value);
            Some(Offer {
                words: format!("${name}").into(),
                title: name.into(),
                note: note.into(),
                swatch,
            })
        })
        .collect()
}

impl Chosen {
    /// Something of all of them.
    pub fn topic(
        &self,
        way: impl Into<Way>,
        label: impl Into<Arc<str>>,
        about: impl Into<Arc<str>>,
    ) -> Topic {
        Topic {
            chosen: self.clone(),
            way: way.into(),
            label: label.into(),
            about: about.into(),
            kind: None,
            is_whole: false,
        }
    }

    /// Something of those of them that have it. `None` when none do.
    pub fn fitting(
        &self,
        key: Key,
        label: impl Into<Arc<str>>,
        about: impl Into<Arc<str>>,
    ) -> Option<Topic> {
        let own = self.only(|one| one.fits(key))?;
        Some(own.topic(key, label, about))
    }
}

impl Topic {
    /// The same, for something that can follow variables of a type. Not all
    /// that is a number can.
    pub fn following(mut self, kind: &'static str) -> Self {
        let value = self.chosen.value(self.chosen.first(), self.way.key);
        self.kind = self.way.can_follow(value).then_some(kind);
        self
    }

    /// Whether there is a variable of the right type by this name.
    fn knows(&self, name: &str) -> bool {
        let one = self.chosen.first();
        let theme = self.chosen.theme(one);
        let table = VarTable::new(self.chosen.doc());
        let found = table.value(name, &theme);
        found.is_some_and(|value| Some(value.type_name()) == self.kind)
    }

    /// The variable somebody typed, such as `$ink`. One that is gone counts
    /// where it is followed already.
    pub fn named(&self, words: &str) -> Option<Name> {
        let name = words.trim().strip_prefix('$')?.trim();
        let follows = |one: &One| {
            let now = self.chosen.at(one, &self.way);
            now.and_then(|now| self.way.follows(&now)).as_deref() == Some(name)
        };
        let is_known = self.knows(name) || self.chosen.ones.iter().any(follows);
        is_known.then(|| name.into())
    }

    /// The change that puts something there.
    pub fn put(&self, value: impl Fn(&One) -> Option<Json>) -> Option<Change> {
        let thing = format!("the {}", self.about);
        self.chosen.put(&thing, &self.way, value)
    }

    /// The change that gives each of them some keys.
    pub fn keys(&self, keys: impl Fn(&One) -> Option<JsonMap>) -> Option<Change> {
        let own = self.chosen.ones.iter();
        let each = own.map(|one| Some((one.path.clone(), keys(one)?)));
        Some(Change::Keys {
            thing: format!("the {}", self.about).into(),
            each: each.collect::<Option<_>>()?,
        })
    }

    /// The same for something that is the same for all of them.
    pub fn put_all(&self, value: &Json) -> Option<Change> {
        self.put(|_| Some(value.clone()))
    }

    /// Goes back to what the component says, or to what it is when nobody
    /// says.
    fn reset(&self) -> Change {
        let key = self.way.key;
        let own = self.chosen.ones.iter();
        let changed = own.filter(|one| self.chosen.is_changed(one, key));
        let keys = JsonMap::from_iter([(key.name().to_owned(), Json::Null)]);
        Change::Keys {
            thing: format!("the {}", self.about).into(),
            each: changed
                .map(|one| (one.path.clone(), keys.clone()))
                .collect(),
        }
    }

    /// Makes a variable that has what is there now, and follows it.
    fn name(&self, name: &str) -> Option<Change> {
        let name: Name = name.trim().trim_start_matches('$').trim().into();
        let kind = self.kind?;
        let one = self.chosen.first();
        let value = self
            .chosen
            .plain(one, &self.way, &self.chosen.at(one, &self.way)?)?;
        let Some(Change::Keys { each, .. }) = self.put_all(&self.way.follow(&name)) else {
            return None;
        };
        if name.is_empty() {
            return None;
        }
        let what = format!("Made the variable {name}");
        Some(Change::edit(what, move |draft| {
            if draft.doc().var(&name).is_some() {
                let what = format!("There is a variable called {name} already");
                return Err(EditError::new(Why::Taken, what));
            }
            let var = json!({"type": kind, "value": value});
            draft.set_vars(&JsonMap::from_iter([(name.to_string(), var)]))?;
            each.iter()
                .try_for_each(|(path, keys)| draft.update(path, keys))
        }))
    }

    /// The component around the only layer there is.
    fn component(&self) -> Option<Id> {
        let one = self.chosen.single()?;
        let doc = self.chosen.doc();
        let own = doc.layer(one.path.first())?;
        std::iter::once(own)
            .chain(doc.above(own.id))
            .find(|layer| layer.is_component())
            .map(|layer| layer.id)
    }

    /// Lets each use of the component say this for itself.
    fn promise(&self, name: &str) -> Option<Change> {
        let component = self.component()?;
        let one = self.chosen.single()?;
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        let def = json!({"layer": one.path.to_string(), "key": self.way.key.name()});
        let props = json!({ name: def });
        let keys = JsonMap::from_iter([("props".to_owned(), props)]);
        let what = format!("Let each use change {name}");
        Some(Change::edit(what, move |draft| {
            draft.update(&component.into(), &keys)
        }))
    }

    /// What an answer about variables and components comes to, which is the
    /// same for every kind of cell.
    fn linked(&self, did: &Did) -> Option<Change> {
        match did {
            Did::Follow(name) => self.put_all(&self.way.follow(name)),
            Did::Unfollow => self.put(|one| {
                let value = self.chosen.at(one, &self.way)?;
                self.chosen.plain(one, &self.way, &value)
            }),
            Did::Reset => Some(self.reset()),
            Did::Named(name) => self.name(name),
            Did::Promised(name) => self.promise(name),
            _ => None,
        }
    }

    /// What this has to do with variables and components.
    fn links(&self) -> Links {
        let key = self.way.key;
        let one = self.chosen.first();
        let is_all = self.way.is_key() || self.is_whole;
        let component = self.component().filter(|_| is_all);
        let is_promised = component.is_some_and(|component| {
            let layer = self.chosen.doc().layer(component);
            matches!(layer.and_then(|layer| layer.get(Key::Props)), Some(Value::PropDefs(props))
                if props.0.iter().any(|(_, def)| def.layer == one.path && def.key == key))
        });
        let own = self.chosen.at(one, &self.way);
        let is_plain = own.is_some_and(|own| self.way.follows(&own).is_none());
        let mut all = self.chosen.ones.iter();
        Links {
            can_name: is_plain && self.kind.is_some(),
            can_reset: all.any(|one| self.chosen.is_changed(one, key)),
            can_promise: component.is_some() && !is_promised,
            ..Links::default()
        }
    }

    /// What a field shows for a value, `show` being for one that isn't a
    /// variable's.
    pub fn field(&self, now: Option<&Json>, show: impl Fn(&Json) -> String) -> Field {
        let Some(now) = now else {
            return Field {
                text: MIXED.into(),
                is_mixed: true,
                ..Field::default()
            };
        };
        let Some(name) = self.way.follows(now) else {
            let text: Arc<str> = show(now).into();
            return Field {
                typed: Arc::clone(&text),
                text,
                ..Field::default()
            };
        };
        let value = self.chosen.follow(self.chosen.first(), &name);
        let hint = value.as_ref().map(show);
        Field {
            typed: format!("${name}").into(),
            hint: hint.unwrap_or_else(|| "not found".to_owned()).into(),
            text: name,
            ..Field::default()
        }
    }

    /// Puts a cell together.
    pub fn cell(
        self,
        shows: Shows,
        now: Option<&Json>,
        write: impl Fn(&Self, &Did) -> Option<Change> + 'static,
    ) -> Cell {
        let topic = Rc::new(self);
        let variables = topic.kind.map(|kind| {
            let topic = Rc::clone(&topic);
            Rc::new(move |words: &str| fitting(variables(&topic.chosen, kind), words)) as Offers
        });
        Cell {
            id: topic.way.id(),
            label: Arc::clone(&topic.label),
            about: capital(&topic.about).into(),
            room: Room::Half,
            shows,
            follows: now.and_then(|now| topic.way.follows(now)),
            offers: None,
            variables,
            opens: None,
            can_go: false,
            goes: None,
            note: None,
            links: {
                let topic = Rc::clone(&topic);
                Rc::new(move || topic.links())
            },
            write: Rc::new(move |did| {
                if did.is_link() {
                    topic.linked(did)
                } else {
                    write(&topic, did)
                }
            }),
        }
    }

    /// Only its label, to read.
    pub fn note(self) -> Cell {
        let mut cell = self.cell(Shows::Note, None, |_, _| None);
        cell.id = format!("{}.note", cell.id).into();
        cell.room = Room::Whole;
        cell
    }

    /// Changes a number of each layer by itself, and of each stretch of a
    /// text that has its own.
    fn shift(&self, usual: f64, change: impl Fn(f64) -> Option<f64>) -> Option<Change> {
        let key = self.way.key;
        let name = key.name();
        let differs = |one: &One| self.chosen.differs_inside(one, key);
        let own = |one: &One| {
            let now = self.chosen.number(one, &self.way, usual)?;
            Some(plain(change(now)?))
        };
        if !self.chosen.ones.iter().any(differs) {
            return self.put(own);
        }
        if self.chosen.are_letters() {
            return None;
        }
        self.keys(|one| {
            let mut keys = JsonMap::from_iter([(name.to_owned(), own(one)?)]);
            if differs(one) {
                let mut runs = one.layer.get(Key::Runs)?.to_json();
                let all = runs.as_array_mut().into_iter().flatten();
                for value in all.filter_map(|run| run.get_mut(name)) {
                    let now = self.chosen.plain(one, &self.way, value)?.as_f64()?;
                    *value = plain(change(now)?);
                }
                keys.insert("runs".into(), runs);
            }
            Some(keys)
        })
    }

    /// A number.
    pub fn number(self, number: Number) -> Cell {
        let own = self.following("number");
        let now = own.chosen.same(&own.way, &plain(number.usual));
        let show = |value: &Json| {
            let own = value.as_f64();
            own.map_or_default(|own| number.show(own))
        };
        let field = Field {
            step: Some(number.step),
            ..own.field(now.as_ref(), show)
        };
        own.cell(
            Shows::Field(field),
            now.as_ref(),
            move |topic, did| match did {
                Did::Typed(words) if words.trim().is_empty() => topic.put_all(&Json::Null),
                Did::Typed(words) => {
                    if let Some(name) = topic.named(words) {
                        return topic.put_all(&topic.way.follow(&name));
                    }
                    if let Some(value) = number.read(words, None) {
                        return topic.put_all(&plain(value));
                    }
                    topic.shift(number.usual, |now| number.read(words, Some(now)))
                }
                Did::By(by) => {
                    topic.shift(number.usual, |now| Some(number.fit(now + by / number.per)))
                }
                _ => None,
            },
        )
    }

    /// One of a few words, each with what it is called.
    pub fn pick(self, usual: &str, options: Options) -> Cell {
        let now = self.chosen.same(&self.way, &json!(usual));
        let at = now.as_ref().and_then(|now| {
            let now = now.as_str()?;
            options.iter().position(|(word, _)| **word == *now)
        });
        let shows = Shows::Pick {
            now: at,
            options: options.iter().map(|(_, title)| Arc::clone(title)).collect(),
        };
        self.cell(shows, now.as_ref(), move |topic, did| {
            let Did::Chose(at) = did else { return None };
            topic.put_all(&json!(*options.get(*at)?.0))
        })
    }

    /// The same, as small buttons beside each other.
    pub fn buttons(
        self,
        usual: &str,
        options: &'static [(&'static str, &'static str, &'static str)],
    ) -> Cell {
        let now = self.chosen.same(&self.way, &json!(usual));
        let is_now = |word: &str| now.as_ref().and_then(Json::as_str) == Some(word);
        let buttons = options.iter().map(|(word, icon, title)| Button {
            icon,
            title,
            is_on: is_now(word),
        });
        let shows = Shows::Buttons(buttons.collect());
        self.cell(shows, now.as_ref(), move |topic, did| {
            let Did::Chose(at) = did else { return None };
            topic.put_all(&json!(options.get(*at)?.0))
        })
    }

    /// On or off.
    pub fn switch(self, usual: bool) -> Cell {
        let own = self.following("toggle");
        let now = own.chosen.same(&own.way, &json!(usual));
        let one = own.chosen.first();
        let is_on = now.as_ref().and_then(|now| {
            let value = own.chosen.plain(one, &own.way, now)?;
            value.as_bool()
        });
        let mut cell = own.cell(Shows::Switch(is_on), now.as_ref(), |topic, did| {
            let Did::Switched(on) = did else { return None };
            topic.put_all(&json!(on))
        });
        cell.room = Room::Whole;
        cell
    }

    /// Words.
    pub fn words(self, usual: &str) -> Cell {
        let own = self.following("text");
        let now = own.chosen.same(&own.way, &json!(usual));
        let field = own.field(now.as_ref(), literal);
        let mut cell = own.cell(Shows::Field(field), now.as_ref(), |topic, did| {
            let Did::Typed(words) = did else { return None };
            if words.is_empty() {
                return topic.put_all(&Json::Null);
            }
            match topic.named(words) {
                Some(name) => topic.put_all(&topic.way.follow(&name)),
                None => topic.put_all(&topic.way.say(words)),
            }
        });
        cell.room = Room::Whole;
        cell
    }

    /// A colour.
    pub fn color(self, usual: Color) -> Cell {
        let own = self.following("color");
        let now = own.chosen.same(&own.way, &json!(usual.to_string()));
        let show = |value: &Json| value.as_str().unwrap_or_default().to_owned();
        let color = now.as_ref().and_then(|now| {
            let one = own.chosen.first();
            color_of(&own.chosen.plain(one, &own.way, now)?)
        });
        let field = Field {
            swatch: Some(color.map_or_else(Swatch::default, swatch)),
            ..own.field(now.as_ref(), show)
        };
        let topic = own.clone();
        let mut cell = own.cell(Shows::Field(field), now.as_ref(), |topic, did| {
            let words = match did {
                Did::Typed(words) => words,
                Did::Dyed(color) => return topic.put_all(&json!(color.to_string())),
                _ => return None,
            };
            if words.trim().is_empty() {
                return topic.put_all(&Json::Null);
            }
            match topic.named(words) {
                Some(name) => topic.put_all(&topic.way.follow(&name)),
                None => topic.put_all(&json!(read_color(words)?.to_string())),
            }
        });
        cell.opens = Some(Opens::Dab(Rc::new(move || topic.dab(usual))));
        cell.room = Room::Whole;
        cell
    }

    /// The colour a layer has there, or the one its variable has.
    fn color_in(&self, one: &One, usual: Color) -> Option<Color> {
        match self.chosen.at(one, &self.way) {
            None => Some(usual),
            Some(value) => color_of(&self.chosen.plain(one, &self.way, &value)?),
        }
    }

    /// A colour in two cells: which one it is, and how solid.
    pub fn tint(self, usual: Color) -> [Cell; 2] {
        let solid = self.clone().how_solid(usual);
        let mut tint = self.clone().color(usual);
        if let Shows::Field(field) = &mut tint.shows {
            field.swatch = None;
            if let Some(color) = read_color(&field.text) {
                field.text = color.with_alpha(255).to_string().into();
                field.typed = Arc::clone(&field.text);
            }
        }
        let write = Rc::clone(&tint.write);
        tint.write = Rc::new(move |did| {
            let Did::Typed(words) = did else {
                return write(did);
            };
            match read_color(words) {
                // It stays as solid as it was, unless it says so itself.
                Some(color) if color.a == 255 => self.put(|one| {
                    let old = self.color_in(one, usual)?;
                    Some(json!(color.with_alpha(old.a).to_string()))
                }),
                None if words.trim().is_empty() => None,
                _ => write(did),
            }
        });
        tint.room = Room::Half;
        tint.opens = None;
        [tint, solid]
    }

    fn how_solid(self, usual: Color) -> Cell {
        let share = |one: &One| Some(share_of(self.color_in(one, usual)?));
        let now = self.chosen.agree(share).flatten();
        let shows = Shows::Field(Number::SHARE.field(now.map(|now| Number::SHARE.show(now))));
        let own = Self {
            label: "Solid".into(),
            about: "how solid it is".into(),
            kind: None,
            ..self
        };
        let mut cell = own.cell(shows, None, move |topic, did| {
            topic.put(|one| {
                let own = topic.color_in(one, usual)?;
                let now = share_of(own);
                let new = match did {
                    Did::Typed(words) => Number::SHARE.read(words, Some(now))?,
                    Did::By(by) => Number::SHARE.fit(now + by / 100.0),
                    _ => return None,
                };
                Some(json!(solid(own, new).to_string()))
            })
        });
        cell.links = Rc::new(Links::default);
        cell
    }

    /// The colour, for the box in which somebody picks one.
    fn dab(&self, usual: Color) -> Option<Dab> {
        let one = self.chosen.first();
        let own = self.chosen.at(one, &self.way);
        let shade = Shade {
            color: self.color_in(one, usual)?,
            follows: own.and_then(|own| self.way.follows(&own)),
            at: (0.0, 0.0),
        };
        Some(Dab::new(shade, self.clone().tint(usual)))
    }
}

#[cfg(test)]
#[path = "cells_tests.rs"]
mod tests;
