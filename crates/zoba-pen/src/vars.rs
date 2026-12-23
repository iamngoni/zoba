//
//  Zoba
//  vars.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Variables, and the themes that change them.
//!
//! Pen measures a few things that variables can supply in another way: an
//! opacity is a percentage, and a font's weight is text. A variable used like
//! that gets a second one beside it, with the values Zoba needs.

use std::collections::BTreeMap;

use serde_json::{Value as Json, json};
use zoba_file::{Axis, Bind, Color, JsonMap, Key, Value, Var};

use crate::{Report, world::World};

/// The most variables may follow each other before it must be a circle.
const FURTHEST: usize = 24;

/// The most states of a design to go through when tidying a variable.
const MOST_STATES: usize = 2_048;

/// What is chosen on each axis.
type State = BTreeMap<String, String>;

/// A value, and the state it is for.
type Entry = (State, Json);

/// How a variable's values have to change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Turn {
    /// From a percentage to a fraction.
    Fraction,
    /// To half as much.
    Half,
    /// From on to off, and back.
    Not,
    /// From the words for a font's weight to a number.
    Weight,
    /// From the words for a font's style to a toggle.
    Italic,
}

impl Turn {
    const fn suffix(self) -> &'static str {
        match self {
            Self::Fraction => "fraction",
            Self::Half => "half",
            Self::Not => "off",
            Self::Weight => "weight",
            Self::Italic => "italic",
        }
    }

    const fn kind(self) -> &'static str {
        match self {
            Self::Fraction | Self::Half | Self::Weight => "number",
            Self::Not | Self::Italic => "toggle",
        }
    }

    /// The new value for an old one that isn't a variable.
    pub fn turn(self, json: &Json) -> Option<Json> {
        Some(match self {
            Self::Fraction => json!(json.as_f64()? / 100.0),
            Self::Half => json!(json.as_f64()? / 2.0),
            Self::Not => json!(!json.as_bool()?),
            Self::Weight => match Key::Weight.read(json).ok()? {
                weight @ Value::Number(Bind::Is(_)) => weight.to_json(),
                _ => return None,
            },
            Self::Italic => json!(matches!(json.as_str()?, "italic" | "oblique")),
        })
    }
}

/// The variables that exist because Zoba measures something differently.
#[derive(Debug, Default)]
pub(crate) struct Derived(Vec<(usize, String, Turn)>);

impl Derived {
    /// What a value becomes: another value, or the variable that has it.
    pub fn turned(&mut self, world: &World, file: usize, json: &Json, turn: Turn) -> Option<Json> {
        let Some((source, name)) = world.variable(file, json) else {
            return turn.turn(json);
        };
        let own = (source, name.to_owned(), turn);
        if !self.0.contains(&own) {
            self.0.push(own);
        }
        let whole = json.as_str()?;
        let before = &whole[..whole.len() - name.len()];
        Some(json!(format!(
            "{before}{}",
            new_name(world, source, name, turn)
        )))
    }
}

fn new_name(world: &World, file: usize, name: &str, turn: Turn) -> String {
    let mut new = format!("{name}/{}", turn.suffix());
    while world.sources[file].pen.variables.contains_key(&new) {
        new.push('*');
    }
    new
}

impl World {
    /// The variable a value follows: the file it is in, and its name there.
    pub fn variable<'j>(&self, file: usize, json: &'j Json) -> Option<(usize, &'j str)> {
        let name = json.as_str()?.strip_prefix('$')?;
        let has = |file: usize, name: &str| self.sources[file].pen.variables.contains_key(name);
        if has(file, name) {
            return Some((file, name));
        }
        let (library, name) = name.split_once(':')?;
        let library = self.library(file, library)?;
        has(library, name).then_some((library, name))
    }

    /// What a value is where no theme is set.
    pub fn literal(&self, file: usize, json: &Json) -> Json {
        let (mut file, mut json) = (file, json.clone());
        for _ in 0..FURTHEST {
            let Some((source, name)) = self.variable(file, &json) else {
                return json;
            };
            let pen = &self.sources[source].pen;
            let var = &pen.variables[name];
            let usual = usual(&pen.themes);
            let found = entries(var)
                .into_iter()
                .rev()
                .find(|(state, _)| holds(state, &usual));
            json = found.map_or_else(|| nothing(var), |(_, value)| value);
            file = source;
        }
        Json::Null
    }

    /// A number, or what the variable it follows is where no theme is set.
    pub fn number(&self, file: usize, json: Option<&Json>) -> Option<f64> {
        self.literal(file, json?).as_f64()
    }

    /// The axes of one of the files.
    pub fn axes(&self, file: usize) -> Vec<Axis> {
        let themes = self.sources[file].pen.themes.iter();
        themes
            .map(|(axis, values)| Axis {
                name: axis.as_str().into(),
                values: words(values).map(Into::into).collect(),
                extra: None,
            })
            .filter(|axis| !axis.values.is_empty())
            .collect()
    }

    /// The variables of each file, with the ones that Zoba needs beside them.
    pub fn vars(&self, derived: &mut Derived, report: &mut Report) -> Vec<Vec<Var>> {
        let mut vars: Vec<Vec<Var>> = Vec::with_capacity(self.sources.len());
        for (file, source) in self.sources.iter().enumerate() {
            let own = source.pen.variables.iter();
            vars.push(
                own.filter_map(|(name, var)| self.var(file, name, var, None, derived, report))
                    .collect(),
            );
        }
        // Working one out can ask for more.
        let mut next = 0;
        while let Some((file, name, turn)) = derived.0.get(next).cloned() {
            next += 1;
            let var = &self.sources[file].pen.variables[&name];
            if let Some(var) = self.var(file, &name, var, Some(turn), derived, report) {
                let after = vars[file].iter().position(|own| *own.name == *name);
                let at = after.map_or(vars[file].len(), |at| at + 1);
                vars[file].insert(at, var);
            }
        }
        vars
    }

    fn var(
        &self,
        file: usize,
        name: &str,
        var: &Json,
        turn: Option<Turn>,
        derived: &mut Derived,
        report: &mut Report,
    ) -> Option<Var> {
        let kind = match (turn, var["type"].as_str()) {
            (Some(turn), _) => turn.kind(),
            (None, Some("color")) => "color",
            (None, Some("number")) => "number",
            (None, Some("string")) => "text",
            (None, Some("boolean")) => "toggle",
            _ => {
                report.variable("A variable is of a kind Zoba doesn't know", name);
                return None;
            }
        };
        let themes = &self.sources[file].pen.themes;
        let (value, when) = simplest(entries(var), themes, nothing(var));
        let mut read = |json: &Json| {
            let found = match turn {
                Some(turn) => derived.turned(self, file, json, turn),
                None => self.value(file, kind, json),
            };
            found.unwrap_or_else(|| {
                report.variable("A variable's value doesn't fit its kind", name);
                match kind {
                    "color" => json!("#000000"),
                    "number" => json!(0),
                    "text" => json!(""),
                    _ => json!(false),
                }
            })
        };
        let mut map = JsonMap::new();
        let new = turn.map_or_else(|| name.to_owned(), |turn| new_name(self, file, name, turn));
        map.insert("var".into(), json!(new));
        map.insert("type".into(), json!(kind));
        map.insert("value".into(), read(&value));
        let when: Vec<Json> = when
            .iter()
            .map(|(state, value)| {
                let mut entry = json!(state);
                entry["value"] = read(value);
                entry
            })
            .collect();
        map.insert("when".into(), Json::Array(when));
        Var::from_json(&map).ok()
    }

    /// A variable's value as Zoba writes it.
    fn value(&self, file: usize, kind: &str, json: &Json) -> Option<Json> {
        if self.variable(file, json).is_some() {
            let name = json.as_str()?;
            return Some(match kind {
                "text" => json!({"var": &name[1..]}),
                _ => json!(name),
            });
        }
        match kind {
            "color" => colour(json).map(|color| json!(color)),
            "number" => json.as_f64().map(|_| json.clone()),
            "text" => json.as_str().map(|_| json.clone()),
            _ => json.as_bool().map(|_| json.clone()),
        }
    }
}

/// A colour however it is written, as Zoba writes it. A space inside one, as
/// in `#E65100 20`, is a slip.
pub(crate) fn colour(json: &Json) -> Option<String> {
    let words = json.as_str()?;
    let color = words
        .parse::<Color>()
        .or_else(|_| words.replace(char::is_whitespace, "").parse());
    color.ok().map(|color| color.to_string())
}

/// What a variable is when none of its values apply.
fn nothing(var: &Json) -> Json {
    match var["type"].as_str() {
        Some("color") => json!("#000000"),
        Some("number") => json!(0),
        Some("string") => json!(""),
        _ => json!(false),
    }
}

fn words(json: &Json) -> impl Iterator<Item = &str> {
    json.as_array()
        .into_iter()
        .flatten()
        .filter_map(Json::as_str)
}

/// The state of a design that sets nothing: the first value of each axis.
fn usual(themes: &JsonMap) -> State {
    themes
        .iter()
        .filter_map(|(axis, values)| Some((axis.clone(), words(values).next()?.to_owned())))
        .collect()
}

fn holds(state: &State, now: &State) -> bool {
    state
        .iter()
        .all(|(axis, value)| now.get(axis) == Some(value))
}

/// A variable's values in order. The last one that holds is the one it has.
fn entries(var: &Json) -> Vec<Entry> {
    let state = |json: Option<&Json>| {
        let axes = json.and_then(Json::as_object).into_iter().flatten();
        axes.filter_map(|(axis, value)| Some((axis.clone(), value.as_str()?.to_owned())))
            .collect()
    };
    match &var["value"] {
        Json::Array(all) => all
            .iter()
            .filter_map(|entry| Some((state(entry.get("theme")), entry.get("value")?.clone())))
            .collect(),
        value => vec![(State::new(), value.clone())],
    }
}

fn picked<'e>(entries: &'e [Entry], otherwise: &'e Json, now: &State) -> &'e Json {
    entries
        .iter()
        .rev()
        .find(|(state, _)| holds(state, now))
        .map_or(otherwise, |(_, value)| value)
}

/// The same values as one that always holds and as few others as possible.
fn simplest(mut entries: Vec<Entry>, themes: &JsonMap, nothing: Json) -> (Json, Vec<Entry>) {
    // One without a theme hides everything before it.
    if let Some(at) = entries.iter().rposition(|(state, _)| state.is_empty()) {
        let when = entries.split_off(at + 1);
        return (entries.swap_remove(at).1, when);
    }
    let mut states = vec![State::new()];
    let mut axes: Vec<&String> = entries.iter().flat_map(|(state, _)| state.keys()).collect();
    axes.sort();
    axes.dedup();
    for axis in axes {
        let known: Vec<&str> = themes.get(axis).into_iter().flat_map(words).collect();
        // An axis the file doesn't have never holds.
        if known.is_empty() || states.len() * known.len() > MOST_STATES {
            return (nothing, entries);
        }
        states = states
            .iter()
            .flat_map(|state| {
                known.iter().map(|value| {
                    let mut state = state.clone();
                    state.insert(axis.clone(), (*value).to_owned());
                    state
                })
            })
            .collect();
    }
    // The first state's value can be the one that always holds, unless there
    // are states that have none.
    let is_covered = |now: &State| entries.iter().any(|(state, _)| holds(state, now));
    let usual = if states.iter().all(is_covered) {
        picked(&entries, &nothing, &states[0]).clone()
    } else {
        nothing.clone()
    };
    let wanted: Vec<Json> = states
        .iter()
        .map(|state| picked(&entries, &nothing, state).clone())
        .collect();
    let mut at = 0;
    while at < entries.len() {
        let entry = entries.remove(at);
        let same = states
            .iter()
            .zip(&wanted)
            .all(|(state, wanted)| picked(&entries, &usual, state) == wanted);
        if !same {
            entries.insert(at, entry);
            at += 1;
        }
    }
    (usual, entries)
}

#[cfg(test)]
#[path = "vars_tests.rs"]
mod tests;
