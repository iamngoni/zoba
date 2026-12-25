//
//  Zoba
//  lists.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Edits to everything that isn't a layer: pages, variables, themes,
//! comments, pictures, libraries and the design's name.

use std::{
    collections::{BTreeSet, HashSet},
    sync::Arc,
};

use serde_json::{Value as Json, json};
use zoba_file::{
    Asset, AssetId, Axis, Bind, Color, Comment, Expected, Guides, Id, JsonMap, Key, Layer, Library,
    Name, Page, Real, Ref, Refs, Reply, Theme, Value, Var, VarValue,
};

use super::{Draft, Users};
use crate::{EditError, LibraryDocs, VarTable, Why, names::did_you_mean};

/// A variable's name without what marks it as one.
fn bare(name: &str) -> &str {
    name.trim().trim_start_matches('$')
}

/// The variables a value follows, by name.
fn follows(json: &Json) -> Vec<&str> {
    match json {
        Json::String(text) => text.strip_prefix('$').into_iter().collect(),
        Json::Array(all) => all.iter().flat_map(follows).collect(),
        Json::Object(map) => map.values().flat_map(follows).collect(),
        _ => Vec::new(),
    }
}

/// A remark to leave on a layer or page.
#[derive(Clone, Debug)]
pub struct NewComment {
    /// The layer or page.
    pub on: Id,
    /// How far right of its top-left corner.
    pub x: f64,
    /// How far down.
    pub y: f64,
    /// Who is writing, when, and what.
    pub first: Reply,
}

/// Gives every variable called one thing another name.
struct Rename<'a> {
    from: &'a str,
    to: &'a Name,
}

impl Refs for Rename<'_> {
    fn var(&mut self, name: &Name) -> Option<Name> {
        (**name == *self.from).then(|| self.to.clone())
    }
}

/// Gives what comes from a library the library's new name.
struct Relabel<'a> {
    from: &'a str,
    to: &'a str,
}

impl Relabel<'_> {
    fn name(&self, name: &str) -> Option<Name> {
        let rest = name.strip_prefix(self.from)?;
        let is_all = rest.is_empty() || rest.starts_with(':');
        is_all.then(|| format!("{}{rest}", self.to).into())
    }
}

impl Refs for Relabel<'_> {
    fn var(&mut self, name: &Name) -> Option<Name> {
        name.contains(':').then(|| self.name(name))?
    }

    fn component(&mut self, of: &Ref) -> Option<Ref> {
        Some(Ref {
            library: Some(self.name(of.library.as_ref()?)?),
            id: of.id,
        })
    }
}

/// Puts one asset in another's place.
struct Swap<'a> {
    from: &'a AssetId,
    to: &'a AssetId,
}

impl Refs for Swap<'_> {
    fn asset(&mut self, id: &AssetId) -> Option<AssetId> {
        (id == self.from).then(|| self.to.clone())
    }
}

/// Gives an axis, or one of its values, another name in every theme.
struct Recall<'a> {
    axis: &'a str,
    /// The value, or the axis itself when there is none.
    value: Option<&'a str>,
    to: &'a Name,
}

impl Refs for Recall<'_> {
    fn theme(&mut self, theme: &Theme) -> Option<Theme> {
        let own = theme.0.get(self.axis)?;
        let mut new = theme.clone();
        match self.value {
            Some(value) if **own != *value => return None,
            Some(_) => {
                new.0.insert(self.axis.into(), self.to.clone());
            }
            None => {
                new.0.remove(self.axis);
                new.0.insert(self.to.clone(), own.clone());
            }
        }
        Some(new)
    }
}

impl Draft {
    /// Changes the design's name.
    pub fn rename(&mut self, name: &str) {
        self.doc.header.name = name.into();
    }

    /// Adds a page, after the others unless `at` says where.
    pub fn add_page(&mut self, name: &str, at: Option<usize>) -> Id {
        let doc = &self.doc;
        let id = self.ids.next(|id| doc.knows(id));
        let pages = Arc::make_mut(&mut self.doc.pages);
        pages.insert(
            at.unwrap_or(usize::MAX).min(pages.len()),
            Page::new(id, name),
        );
        id
    }

    pub(super) fn put_page(&mut self, page: Page) {
        if let Some(old) = Arc::make_mut(&mut self.doc.pages)
            .iter_mut()
            .find(|old| old.id == page.id)
        {
            *old = page;
        }
    }

    /// Changes a page's name, background or guides.
    ///
    /// # Errors
    ///
    /// Says when the page isn't there, or a value doesn't fit.
    pub fn update_page(&mut self, id: Id, map: &JsonMap) -> Result<(), EditError> {
        let mut page = self
            .doc
            .page(id)
            .cloned()
            .ok_or_else(|| EditError::not_found(format!("there is no page {id}")))?;
        for (name, json) in map {
            match name.as_str() {
                "name" => page.name = json.as_str().filter(|name| !name.is_empty()).ok_or_else(|| Expected::new("a name", json).at(name))?.into(),
                "background" | "fill" | "backgroundColor" | "color" => {
                    page.background = if json.is_null() { None } else { Some(read_color(json).map_err(|error| error.at(name))?) };
                }
                "guides" => {
                    page.guides = if json.is_null() { Guides::default() } else { Guides::from_json(json).map_err(|error| error.at(name))? };
                }
                _ => self.warn(format!("page \"{}\": `{name}` isn't something a page has, so it was left out. A page has a `name`, a `background` and `guides`", page.name)),
            }
        }
        self.put_page(page);
        Ok(())
    }

    /// Moves a page to a place among the others, counting from 0.
    ///
    /// # Errors
    ///
    /// Says when the page isn't there.
    pub fn move_page(&mut self, id: Id, to: usize) -> Result<(), EditError> {
        let pages = Arc::make_mut(&mut self.doc.pages);
        let from = pages
            .iter()
            .position(|page| page.id == id)
            .ok_or_else(|| EditError::not_found(format!("there is no page {id}")))?;
        let page = pages.remove(from);
        pages.insert(to.min(pages.len()), page);
        Ok(())
    }

    /// Removes a page with everything on it.
    ///
    /// # Errors
    ///
    /// Refuses the last page, and components that are in use.
    pub fn remove_page(&mut self, id: Id, users: Users) -> Result<(), EditError> {
        if self.doc.page(id).is_none() {
            return Err(EditError::not_found(format!("there is no page {id}")));
        }
        if self.doc.pages().len() < 2 {
            return Err(EditError::new(
                Why::Place,
                "a design needs at least one page, so the last one can't be removed",
            ));
        }
        for child in self.doc.children(&id.into()).to_vec() {
            if self.doc.layer(child).is_some() {
                self.remove(&child.into(), users)?;
            }
        }
        let comments: Vec<Id> = self
            .doc
            .comments()
            .filter(|comment| comment.on == id)
            .map(|comment| comment.id)
            .collect();
        for comment in comments {
            self.doc.comments.remove(&comment);
        }
        Arc::make_mut(&mut self.doc.pages).retain(|page| page.id != id);
        Ok(())
    }

    /// Adds or changes variables, by name. `null` removes one.
    ///
    /// A plain value sets what the variable is when no theme says otherwise.
    /// `{"light": …, "dark": …}` gives a value for each value of an axis.
    ///
    /// # Errors
    ///
    /// Says which variable has a value that doesn't fit.
    pub fn set_vars(&mut self, map: &JsonMap) -> Result<(), EditError> {
        let old: HashSet<Name> = self.doc.vars.iter().map(|var| var.name.clone()).collect();
        // Those that follow others given with them wait until those are there.
        let mut waiting: Vec<(&str, &Json)> =
            map.iter().map(|(name, json)| (bare(name), json)).collect();
        while !waiting.is_empty() {
            let names: HashSet<&str> = waiting.iter().map(|(name, _)| *name).collect();
            let has_to_wait = |(name, json): &(&str, &Json)| {
                follows(json)
                    .iter()
                    .any(|other| other != name && names.contains(other))
            };
            let (later, now): (Vec<_>, Vec<_>) = waiting.iter().copied().partition(has_to_wait);
            if now.is_empty() {
                // They follow each other in a ring, which can't be read.
                self.set_var(later[0].0, later[0].1)?;
                waiting.remove(0);
                continue;
            }
            for (name, json) in now {
                self.set_var(name, json)?;
            }
            waiting = later;
        }
        for name in map.keys() {
            self.refuse_ring(bare(name))?;
        }
        // They are listed in the order they were given in.
        let vars = Arc::make_mut(&mut self.doc.vars);
        if let Some(first) = vars.iter().position(|var| !old.contains(&var.name)) {
            vars[first..].sort_by_key(|var| map.keys().position(|name| bare(name) == &*var.name));
        }
        Ok(())
    }

    /// Refuses a variable that follows one that isn't there, or that is
    /// something else than it is.
    fn follows_well(&self, var: &Var) -> Result<(), EditError> {
        let own = var.value.type_name();
        let all = std::iter::once(&var.value).chain(var.when.iter().map(|(_, value)| value));
        for name in all.filter_map(VarValue::follows) {
            let kind = self.followed(name)?.type_name();
            if kind != own {
                return Err(EditError::new(
                    Why::Value,
                    format!("`{name}` is a {kind}, so a {own} can't follow it"),
                ));
            }
        }
        Ok(())
    }

    /// Refuses a variable that follows itself in the end, in any theme.
    fn refuse_ring(&self, name: &str) -> Result<(), EditError> {
        let table = VarTable::new(&self.doc);
        let vars = self.doc.vars().iter();
        let said = vars.flat_map(|var| var.when.iter().map(|(theme, _)| theme));
        let usual = Theme::default();
        let mut themes = std::iter::once(&usual)
            .chain(said)
            .map(|theme| table.theme(theme));
        if themes.any(|theme| table.is_ring(name, &theme)) {
            return Err(EditError::new(
                Why::Loop,
                format!("variable `{name}` would follow itself, and come to nothing"),
            ));
        }
        Ok(())
    }

    /// Says what a variable is in one theme. The empty theme is for when no
    /// other one applies. `None` takes that back, so that the variable is what
    /// it is otherwise.
    ///
    /// # Errors
    ///
    /// Says when it isn't there, or when the value isn't of its type.
    pub fn set_value(
        &mut self,
        name: &str,
        theme: &Theme,
        value: Option<&Json>,
    ) -> Result<(), EditError> {
        let name = bare(name);
        let old = self.doc.var(name).cloned();
        let old = old.ok_or_else(|| self.no_var(name))?;
        let mut var = (*old).clone();
        let at = var.when.iter().position(|(when, _)| when == theme);
        let Some(json) = value else {
            // What it usually is can only become something else.
            if let Some(at) = at {
                var.when.remove(at);
                self.put_var(var);
            }
            return Ok(());
        };
        let new = self
            .value_as(old.value.type_name(), json)
            .map_err(|error| error.on(&format!("variable `{name}`")))?;
        match at {
            _ if theme.0.is_empty() => var.value = new,
            Some(at) => var.when[at].1 = new,
            None => {
                // What is said for this and something else as well goes on
                // counting more.
                let closer = var.when.iter().position(|(when, _)| theme.holds_in(when));
                let at = closer.unwrap_or(var.when.len());
                var.when.insert(at, (theme.clone(), new));
            }
        }
        self.follows_well(&var)
            .map_err(|error| error.on(&format!("variable `{name}`")))?;
        self.put_var(var);
        self.refuse_ring(name)
    }

    fn set_var(&mut self, name: &str, json: &Json) -> Result<(), EditError> {
        if name.is_empty() || name.contains(':') {
            return Err(EditError::new(
                Why::Value,
                format!(
                    "`{name}` can't be a variable's name. Names can't be empty or have `:` in them"
                ),
            ));
        }
        if json.is_null() {
            return self.remove_var(name);
        }
        let old = self.doc.var(name).cloned();
        let var = self
            .var_from(name, json, old.as_deref())
            .and_then(|var| self.follows_well(&var).map(|()| var))
            .map_err(|error| error.on(&format!("variable `{name}`")))?;
        if let Some(old) = &old
            && old.value.type_name() != var.value.type_name()
        {
            self.warn(format!("variable `{name}` was a {} and is now a {}. Layers that used it as a {} will show nothing for it", old.value.type_name(), var.value.type_name(), old.value.type_name()));
        }
        self.put_var(var);
        Ok(())
    }

    /// Puts a variable in, in its old place if it had one.
    pub fn put_var(&mut self, var: Var) {
        let vars = Arc::make_mut(&mut self.doc.vars);
        match vars.iter_mut().find(|old| old.name == var.name) {
            Some(old) => *old = var.into(),
            None => vars.push(var.into()),
        }
    }

    fn var_from(&mut self, name: &str, json: &Json, old: Option<&Var>) -> Result<Var, EditError> {
        let Some(map) = json.as_object() else {
            let value = self.value_from(json, old.map(|old| old.value.type_name()))?;
            let mut var = old
                .cloned()
                .unwrap_or_else(|| Var::new(name, value.clone()));
            // Values for other themes only make sense in the same type.
            if var.value.type_name() != value.type_name() {
                var.when.clear();
            }
            var.value = value;
            return Ok(var);
        };
        if map.contains_key("value") {
            let mut line = map.clone();
            if !line.contains_key("type") {
                let kind = self.value_from(&map["value"], old.map(|old| old.value.type_name()))?;
                line.insert("type".into(), json!(kind.type_name()));
            }
            if let (Some(old), false) = (old, line.contains_key("when")) {
                let was = old.to_json();
                line.extend(
                    was.get("when")
                        .cloned()
                        .map(|when| ("when".to_owned(), when)),
                );
            }
            line.insert("var".into(), json!(name));
            self.add_axes_for(&line);
            return Ok(Var::from_json(&line)?);
        }
        // Each key is a value of some axis, such as light and dark.
        let values: Vec<&str> = map
            .keys()
            .map(String::as_str)
            .filter(|key| !matches!(*key, "about" | "type"))
            .collect();
        if values.is_empty() {
            let mut var = old
                .cloned()
                .ok_or_else(|| Expected::missing("a value").at("value"))?;
            var.about = map
                .get("about")
                .and_then(Json::as_str)
                .filter(|about| !about.is_empty())
                .map(Into::into);
            return Ok(var);
        }
        let axis = self.axis_with(&values)?;
        let given: Vec<(&Name, &Json)> = axis
            .values
            .iter()
            .filter_map(|value| Some((value, map.get(&**value)?)))
            .collect();
        let base = given
            .first()
            .filter(|(value, _)| axis.values.first() == Some(*value))
            .map(|(_, json)| *json);
        // It stays the type it was when everything given can be that.
        let was = old.map(|old| old.value.type_name());
        let kind = match map.get("type").and_then(Json::as_str) {
            Some(kind) => kind,
            None => match was.filter(|was| {
                base.is_none()
                    || given
                        .iter()
                        .all(|(_, json)| self.value_as(was, json).is_ok())
            }) {
                Some(was) => was,
                None => self
                    .value_from(given.first().map_or(&Json::Null, |(_, json)| json), None)?
                    .type_name(),
            },
        };
        let read = |(value, json): (&Name, &Json)| {
            self.value_as(kind, json).map_err(|error| error.on(value))
        };
        let mut var = match old.filter(|_| base.is_none()) {
            Some(old) => old.clone(),
            None => Var::new(name, read(given[0])?),
        };
        if let Some(old) = old.filter(|_| was == Some(kind)) {
            var.when.clone_from(&old.when);
            var.about.clone_from(&old.about);
        }
        for (value, json) in given.iter().skip(usize::from(base.is_some())) {
            let theme = Theme([(axis.name.clone(), (*value).clone())].into());
            let new = read((value, json))?;
            match var.when.iter_mut().find(|(when, _)| *when == theme) {
                Some((_, old)) => *old = new,
                None => var.when.push((theme, new)),
            }
        }
        if let Some(about) = map.get("about").and_then(Json::as_str) {
            var.about = Some(about.into());
        }
        Ok(var)
    }

    /// Reads a variable's value as one type and no other.
    fn value_as(&self, kind: &str, json: &Json) -> Result<VarValue, EditError> {
        match self.value_from(json, Some(kind)) {
            Ok(value) if value.type_name() == kind => Ok(value),
            _ => Ok(VarValue::read(kind, json)?),
        }
    }

    /// Reads a variable's value, working out its type unless one is wanted.
    fn value_from(&self, json: &Json, wanted: Option<&str>) -> Result<VarValue, EditError> {
        if let Some(value) = wanted.and_then(|wanted| VarValue::read(wanted, json).ok()) {
            return Ok(value);
        }
        Ok(match json {
            Json::Number(_) => VarValue::read("number", json)?,
            Json::Bool(_) => VarValue::read("toggle", json)?,
            Json::Object(_) => VarValue::read("text", json)?,
            Json::String(words) => {
                if let Some(name) = words.strip_prefix('$') {
                    let followed = self.followed(name).map_err(|mut error| {
                        // It may be a price, and not a variable at all.
                        if wanted.is_none() {
                            let line = json!({"type": "text", "value": words});
                            let hint = format!(". Words that start with `$` are written {line}");
                            error.what.push_str(&hint);
                        }
                        error
                    })?;
                    return Ok(match followed {
                        VarValue::Color(_) => VarValue::Color(Bind::Var(name.into())),
                        VarValue::Number(_) => VarValue::Number(Bind::Var(name.into())),
                        VarValue::Toggle(_) => VarValue::Toggle(Bind::Var(name.into())),
                        VarValue::Text(_) => VarValue::Text(zoba_file::TextValue::Var(name.into())),
                    });
                }
                match words.parse::<Color>() {
                    Ok(color) => VarValue::Color(color.into()),
                    Err(_) => match words
                        .strip_suffix("px")
                        .and_then(|number| number.trim().parse().ok())
                        .and_then(Real::new)
                    {
                        Some(number) => VarValue::Number(number.into()),
                        None => VarValue::Text(words.as_str().into()),
                    },
                }
            }
            _ => {
                return Err(
                    Expected::new("a colour, a number, words, or true or false", json).into(),
                );
            }
        })
    }

    /// What a variable is that something is to follow, here or in a library.
    fn followed(&self, name: &str) -> Result<&VarValue, EditError> {
        let own = self.doc.var(name).map(|var| &var.value);
        let table = VarTable::new(&self.doc);
        let found = own.or_else(|| table.value(name, &table.theme(&Theme::default())));
        found.ok_or_else(|| {
            let own = self.doc.vars().iter().map(|var| var.name.to_string());
            let borrowed = self.doc.linked().iter().flat_map(|(library, linked)| {
                let vars = linked.vars().iter();
                vars.map(move |var| format!("{library}:{}", var.name))
            });
            let names: Vec<String> = own.chain(borrowed).collect();
            EditError::not_found(format!(
                "there is no variable `{name}` to follow{}",
                did_you_mean(name, names.iter().map(String::as_str))
            ))
        })
    }

    /// The axis that has all of these values. Light and dark make a new one
    /// when there is none.
    fn axis_with(&mut self, values: &[&str]) -> Result<Axis, EditError> {
        let found = self.doc.axes().iter().find(|axis| {
            values
                .iter()
                .all(|value| axis.values.iter().any(|known| **known == **value))
        });
        if let Some(axis) = found {
            return Ok(axis.clone());
        }
        if values
            .iter()
            .all(|value| matches!(*value, "light" | "dark"))
            && !self.doc.axes().iter().any(|axis| &*axis.name == "mode")
        {
            let axis = Axis {
                name: "mode".into(),
                values: vec!["light".into(), "dark".into()],
                extra: None,
            };
            Arc::make_mut(&mut self.doc.axes).push(axis.clone());
            return Ok(axis);
        }
        let known: Vec<String> = self
            .doc
            .axes()
            .iter()
            .map(|axis| format!("{}: {}", axis.name, axis.values.join(", ")))
            .collect();
        let known = if known.is_empty() {
            "This file has none yet".to_owned()
        } else {
            format!("There is {}", known.join(". "))
        };
        Err(EditError::not_found(format!(
            "no theme axis has {}. {known}. Add one with `setAxes`, or give a plain `value`",
            values.join(" and ")
        )))
    }

    /// Adds the axes that a variable's `when` mentions and the file lacks.
    fn add_axes_for(&mut self, line: &JsonMap) {
        for entry in line
            .get("when")
            .and_then(Json::as_array)
            .into_iter()
            .flatten()
            .filter_map(Json::as_object)
        {
            for (axis, value) in entry.iter().filter(|(axis, _)| *axis != "value") {
                let Some(value) = value.as_str() else {
                    continue;
                };
                let axes = Arc::make_mut(&mut self.doc.axes);
                match axes.iter_mut().find(|known| *known.name == **axis) {
                    Some(known) => {
                        if !known.values.iter().any(|known| **known == *value) {
                            known.values.push(value.into());
                        }
                    }
                    None if value == "dark" => axes.push(Axis {
                        name: axis.as_str().into(),
                        values: vec!["light".into(), "dark".into()],
                        extra: None,
                    }),
                    None => axes.push(Axis {
                        name: axis.as_str().into(),
                        values: vec!["default".into(), value.into()],
                        extra: None,
                    }),
                }
            }
        }
    }

    /// Sets axes and their values, by name. `null` removes one, with the
    /// values variables had for it.
    ///
    /// # Errors
    ///
    /// Says which axis has a value that isn't a list of words.
    pub fn set_axes(&mut self, map: &JsonMap) -> Result<(), EditError> {
        for (name, json) in map {
            if json.is_null() {
                Arc::make_mut(&mut self.doc.axes).retain(|axis| *axis.name != **name);
                self.each_var(|var| {
                    var.when
                        .retain(|(when, _)| !when.0.contains_key(name.as_str()));
                });
                continue;
            }
            let words: Option<Vec<Name>> = json.as_array().map_or_default(|values| {
                values
                    .iter()
                    .map(|value| {
                        value
                            .as_str()
                            .filter(|value| !value.is_empty())
                            .map(Name::from)
                    })
                    .collect::<Option<_>>()
            });
            let values = words.filter(|values| !values.is_empty()).ok_or_else(|| {
                Expected::new("a list of words, such as [\"light\",\"dark\"]", json).at(name)
            })?;
            let axes = Arc::make_mut(&mut self.doc.axes);
            match axes.iter_mut().find(|axis| *axis.name == **name) {
                Some(axis) => axis.values = values,
                None => axes.push(Axis {
                    name: name.as_str().into(),
                    values,
                    extra: None,
                }),
            }
        }
        Ok(())
    }

    /// Gives an axis another name, everywhere it is used.
    ///
    /// # Errors
    ///
    /// Says when it isn't there or the new name is taken.
    pub fn rename_axis(&mut self, from: &str, to: &str) -> Result<(), EditError> {
        self.recall(from, None, to)
    }

    /// Gives one of the values of an axis another name, everywhere it is used.
    ///
    /// # Errors
    ///
    /// Says when it isn't there or the new name is taken.
    pub fn rename_axis_value(&mut self, axis: &str, from: &str, to: &str) -> Result<(), EditError> {
        self.recall(axis, Some(from), to)
    }

    fn recall(&mut self, axis: &str, value: Option<&str>, to: &str) -> Result<(), EditError> {
        let to = to.trim();
        let axes = Arc::make_mut(&mut self.doc.axes);
        let is_taken = value.is_none() && axes.iter().any(|own| &*own.name == to);
        let known: Vec<Name> = axes.iter().map(|own| own.name.clone()).collect();
        let Some(own) = axes.iter_mut().find(|own| &*own.name == axis) else {
            let names = known.iter().map(|name| &**name);
            return Err(EditError::not_found(format!(
                "there is no theme axis `{axis}`{}",
                did_you_mean(axis, names)
            )));
        };
        let from = value.unwrap_or(axis);
        if to == from {
            return Ok(());
        }
        // `value` is a word of its own where the file says what counts when.
        if to.is_empty() || (value.is_none() && to == "value") {
            let what = format!("`{to}` can't be the name of a theme");
            return Err(EditError::new(Why::Value, what));
        }
        if is_taken || (value.is_some() && own.values.iter().any(|own| &**own == to)) {
            let what = format!("there is already a theme `{to}`");
            return Err(EditError::new(Why::Taken, what));
        }
        let to: Name = to.into();
        match value {
            None => own.name = to.clone(),
            Some(value) => {
                let place = own.values.iter_mut().find(|own| &***own == value);
                let place = place.ok_or_else(|| {
                    EditError::not_found(format!("`{axis}` has no value `{value}`"))
                })?;
                *place = to.clone();
            }
        }
        let mut recall = Recall {
            axis,
            value,
            to: &to,
        };
        self.map_refs(&mut recall);
        Ok(())
    }

    fn each_var(&mut self, change: impl Fn(&mut Var)) {
        for var in Arc::make_mut(&mut self.doc.vars) {
            let mut new = (**var).clone();
            change(&mut new);
            if new != **var {
                *var = new.into();
            }
        }
    }

    /// Changes everything that refers to something.
    fn map_refs(&mut self, refs: &mut dyn Refs) -> usize {
        let changed: Vec<Layer> = self
            .doc
            .layers()
            .filter_map(|layer| layer.map_refs(refs))
            .collect();
        let count = changed.len();
        for layer in changed {
            self.doc.put(layer);
        }
        let vars = Arc::make_mut(&mut self.doc.vars);
        for var in vars.iter_mut() {
            let mut new = (**var).clone();
            for value in
                std::iter::once(&mut new.value).chain(new.when.iter_mut().map(|(_, value)| value))
            {
                if let Some(changed) = value.map_refs(refs) {
                    *value = changed;
                }
            }
            for (theme, _) in &mut new.when {
                if let Some(changed) = refs.theme(theme) {
                    *theme = changed;
                }
            }
            if new != **var {
                *var = new.into();
            }
        }
        let renamed: Vec<Page> = self
            .doc
            .pages()
            .iter()
            .filter_map(|page| {
                let name = refs.var(page.background.as_ref()?.variable()?)?;
                Some(Page {
                    background: Some(Bind::Var(name)),
                    ..page.clone()
                })
            })
            .collect();
        for page in renamed {
            self.put_page(page);
        }
        count
    }

    /// Renames a variable, everywhere it is used.
    ///
    /// # Errors
    ///
    /// Says when it isn't there or the new name is taken.
    pub fn rename_var(&mut self, from: &str, to: &str) -> Result<(), EditError> {
        let to = to.trim().trim_start_matches('$');
        if to.is_empty() || to.contains(':') {
            return Err(EditError::new(
                Why::Value,
                format!("`{to}` can't be a variable's name"),
            ));
        }
        let old = self
            .doc
            .var(from)
            .cloned()
            .ok_or_else(|| self.no_var(from))?;
        if from == to {
            return Ok(());
        }
        if self.doc.var(to).is_some() {
            return Err(EditError::new(
                Why::Taken,
                format!("there is already a variable `{to}`"),
            ));
        }
        let to: Name = to.into();
        if let Some(var) = Arc::make_mut(&mut self.doc.vars)
            .iter_mut()
            .find(|var| var.name == old.name)
        {
            *var = Var {
                name: to.clone(),
                ..(*old).clone()
            }
            .into();
        }
        self.map_refs(&mut Rename { from, to: &to });
        Ok(())
    }

    fn no_var(&self, name: &str) -> EditError {
        let names = self.doc.vars().iter().map(|var| &*var.name);
        EditError::not_found(format!(
            "there is no variable `{name}`{}",
            did_you_mean(name, names)
        ))
    }

    /// Removes a variable. Whatever used it gets its value, so the design
    /// looks the same in the theme it normally shows.
    ///
    /// # Errors
    ///
    /// Says when it isn't there.
    pub fn remove_var(&mut self, name: &str) -> Result<(), EditError> {
        let var = self
            .doc
            .var(name)
            .cloned()
            .ok_or_else(|| self.no_var(name))?;
        let value = var.value.to_json();
        let users = self.doc.followers(name).into_iter();
        let users: Vec<Layer> = users
            .filter_map(|id| Some((**self.doc.layer(id)?).clone()))
            .collect();
        let count = users.len();
        for mut layer in users {
            let changed: Vec<(Key, Value)> = layer
                .props()
                .iter()
                .filter_map(|(key, old)| {
                    let json = inlined(&old.to_json(), name, &value, key == Key::Text)?;
                    Some((key, key.read(&json).ok()?))
                })
                .collect();
            for (key, value) in changed {
                layer.set(key, value);
            }
            self.doc.put(layer);
        }
        Arc::make_mut(&mut self.doc.vars).retain(|other| *other.name != *name);
        let base = var.value.clone();
        self.each_var(|other| {
            for value in std::iter::once(&mut other.value)
                .chain(other.when.iter_mut().map(|(_, value)| value))
            {
                if value.follows().is_some_and(|followed| **followed == *name) {
                    *value = base.clone();
                }
            }
        });
        let pages: Vec<Page> = self
            .doc
            .pages()
            .iter()
            .filter(|page| {
                page.background
                    .as_ref()
                    .and_then(Bind::variable)
                    .is_some_and(|used| **used == *name)
            })
            .cloned()
            .collect();
        for page in pages {
            let background = match &var.value {
                VarValue::Color(color) => Some(color.clone()),
                _ => None,
            };
            self.put_page(Page { background, ..page });
        }
        if count > 0 {
            let (layers, they) = if count == 1 {
                ("layer", "it now has")
            } else {
                ("layers", "they now have")
            };
            self.warn(format!(
                "{count} {layers} used `${name}`, so {they} its value, {value}"
            ));
        }
        Ok(())
    }

    /// Moves a variable to a place among the others, counting from 0.
    ///
    /// # Errors
    ///
    /// Says when it isn't there.
    pub fn move_var(&mut self, name: &str, to: usize) -> Result<(), EditError> {
        let from = self
            .doc
            .vars()
            .iter()
            .position(|var| &*var.name == name)
            .ok_or_else(|| self.no_var(name))?;
        let vars = Arc::make_mut(&mut self.doc.vars);
        let var = vars.remove(from);
        vars.insert(to.min(vars.len()), var);
        Ok(())
    }

    /// Leaves a comment.
    ///
    /// # Errors
    ///
    /// Says when what it is on isn't there.
    pub fn add_comment(&mut self, new: NewComment) -> Result<Id, EditError> {
        if self.doc.page_of(new.on).is_none() {
            return Err(EditError::not_found(format!(
                "there is no layer or page {}",
                new.on
            )));
        }
        let doc = &self.doc;
        let id = self.ids.next(|id| doc.knows(id));
        let comment = Comment {
            id,
            on: new.on,
            x: Real::clamped(new.x),
            y: Real::clamped(new.y),
            first: new.first,
            replies: Vec::new(),
            resolved: false,
            extra: None,
        };
        self.doc.comments.insert(id, comment.into());
        Ok(id)
    }

    fn comment(&mut self, id: Id, change: impl FnOnce(&mut Comment)) -> Result<(), EditError> {
        let mut comment = self
            .doc
            .comment(id)
            .map(|comment| (**comment).clone())
            .ok_or_else(|| EditError::not_found(format!("there is no comment {id}")))?;
        change(&mut comment);
        self.doc.comments.insert(id, comment.into());
        Ok(())
    }

    /// Answers a comment.
    ///
    /// # Errors
    ///
    /// Says when the comment isn't there.
    pub fn reply(&mut self, id: Id, reply: Reply) -> Result<(), EditError> {
        self.comment(id, |comment| comment.replies.push(reply))
    }

    /// Marks a comment as dealt with, or not.
    ///
    /// # Errors
    ///
    /// Says when the comment isn't there.
    pub fn resolve(&mut self, id: Id, resolved: bool) -> Result<(), EditError> {
        self.comment(id, |comment| comment.resolved = resolved)
    }

    /// Changes what a comment says.
    ///
    /// # Errors
    ///
    /// Says when the comment isn't there.
    pub fn reword(&mut self, id: Id, text: &str) -> Result<(), EditError> {
        self.comment(id, |comment| comment.first.text = text.into())
    }

    /// Moves a comment to another place, on the same layer or another one.
    ///
    /// # Errors
    ///
    /// Says when the comment, or what it should be on, isn't there.
    pub fn move_comment(&mut self, id: Id, on: Id, x: f64, y: f64) -> Result<(), EditError> {
        if self.doc.page_of(on).is_none() {
            return Err(EditError::not_found(format!(
                "there is no layer or page {on}"
            )));
        }
        self.comment(id, |comment| {
            (comment.on, comment.x, comment.y) = (on, Real::clamped(x), Real::clamped(y));
        })
    }

    /// Removes a comment and its answers.
    ///
    /// # Errors
    ///
    /// Says when the comment isn't there.
    pub fn remove_comment(&mut self, id: Id) -> Result<(), EditError> {
        self.doc
            .comments
            .remove(&id)
            .map(|_| ())
            .ok_or_else(|| EditError::not_found(format!("there is no comment {id}")))
    }

    /// Keeps a picture, script or shader in the file. The same content is
    /// only kept once.
    pub fn add_asset(&mut self, asset: Asset) -> AssetId {
        let asset = asset.among(|id| self.doc.asset(id).map(Arc::as_ref));
        let id = asset.id.clone();
        if self.doc.asset(&id).is_none() {
            self.doc.assets.insert(id.clone(), asset.into());
        }
        id
    }

    /// Keeps what a layer needs that isn't in the design yet, and has the
    /// layer name it as it is called here.
    pub fn stock(&mut self, layer: &mut Json, assets: impl IntoIterator<Item = Asset>) {
        for asset in assets {
            let asked = asset.id.clone();
            let here = self.add_asset(asset);
            if here != asked {
                rename(layer, asked.as_str(), here.as_str());
            }
        }
    }

    /// Takes over what a layer refers to and only a library has, such as the
    /// picture of a component's part that got another look here.
    pub fn bring_assets(&mut self, id: Id) {
        #[derive(Default)]
        struct Seen(Vec<AssetId>);
        impl Refs for Seen {
            fn asset(&mut self, id: &AssetId) -> Option<AssetId> {
                self.0.push(id.clone());
                None
            }
        }
        if self.doc.linked().is_empty() {
            return;
        }
        let mut seen = Seen::default();
        if let Some(layer) = self.doc.layer(id) {
            layer.map_refs(&mut seen);
        }
        for id in seen.0 {
            if self.doc.asset(&id).is_none()
                && let Some(asset) = self.doc.asset_anywhere(&id).cloned()
            {
                self.doc.assets.insert(id, asset);
            }
        }
    }

    /// Puts a new version of an asset in the old one's place, everywhere it
    /// is used. Gives back how many layers that changed.
    ///
    /// # Errors
    ///
    /// Says when the old one isn't there.
    pub fn swap_asset(&mut self, old: &AssetId, new: Asset) -> Result<(AssetId, usize), EditError> {
        if self.doc.asset(old).is_none() {
            return Err(self.no_asset(old));
        }
        let id = self.add_asset(new);
        if id == *old {
            return Ok((id, 0));
        }
        let count = self.map_refs(&mut Swap { from: old, to: &id });
        self.doc.assets.remove(old);
        Ok((id, count))
    }

    /// Takes an asset away that nothing uses. Says whether it is gone.
    pub fn drop_asset(&mut self, id: &AssetId) -> bool {
        if self.doc.references().assets.contains(id) {
            return false;
        }
        self.doc.assets.remove(id).is_some()
    }

    /// An asset's ID changes with its content, so one that isn't there may
    /// have a newer version.
    pub(crate) fn no_asset(&self, id: &AssetId) -> EditError {
        let stem = |id: &str| id.rsplit_once('-').map_or(id, |(stem, _)| stem).to_owned();
        let names: Vec<&str> = self.doc.assets().map(|asset| asset.id.as_str()).collect();
        let versions: Vec<&str> = names
            .iter()
            .copied()
            .filter(|name| stem(name) == stem(id.as_str()))
            .collect();
        let hint = match versions.as_slice() {
            [one] => format!(". There is a `{one}`, which may be a newer version of it"),
            _ => did_you_mean(id.as_str(), names),
        };
        EditError::not_found(format!("there is no asset `{id}`{hint}"))
    }

    /// Uses another file's components and variables under a name.
    ///
    /// # Errors
    ///
    /// Says when the name is taken or can't be used.
    pub fn add_library(&mut self, name: &str, file: &str) -> Result<(), EditError> {
        if name.is_empty() || name.contains([':', '/']) {
            return Err(EditError::new(
                Why::Value,
                format!(
                    "`{name}` can't be a library's name. Names can't be empty or have `:` or `/` in them"
                ),
            ));
        }
        if self
            .doc
            .libraries()
            .iter()
            .any(|library| &*library.name == name)
        {
            return Err(EditError::new(
                Why::Taken,
                format!("there is already a library `{name}`"),
            ));
        }
        Arc::make_mut(&mut self.doc.libraries).push(Library {
            name: name.into(),
            file: file.into(),
            extra: None,
        });
        self.named = None;
        Ok(())
    }

    /// Says where the file of a library is now.
    ///
    /// # Errors
    ///
    /// Says when there is no such library.
    pub fn move_library(&mut self, name: &str, file: &str) -> Result<(), EditError> {
        let libraries = Arc::make_mut(&mut self.doc.libraries);
        let own = libraries.iter_mut().find(|own| &*own.name == name);
        let own =
            own.ok_or_else(|| EditError::not_found(format!("there is no library `{name}`")))?;
        own.file = file.into();
        Ok(())
    }

    /// Calls a library something else, everywhere something of it is used.
    ///
    /// # Errors
    ///
    /// Says when it isn't there, or the new name is taken or can't be used.
    pub fn rename_library(&mut self, from: &str, to: &str) -> Result<(), EditError> {
        let to = to.trim();
        let libraries = Arc::make_mut(&mut self.doc.libraries);
        let is_taken = libraries.iter().any(|own| &*own.name == to);
        let own = libraries.iter_mut().find(|own| &*own.name == from);
        let own =
            own.ok_or_else(|| EditError::not_found(format!("there is no library `{from}`")))?;
        if from == to {
            return Ok(());
        }
        if to.is_empty() || to.contains([':', '/']) {
            let what = format!("`{to}` can't be a library's name");
            return Err(EditError::new(Why::Value, what));
        }
        if is_taken {
            let what = format!("there is already a library `{to}`");
            return Err(EditError::new(Why::Taken, what));
        }
        own.name = to.into();
        let mut linked = self.doc.linked().clone();
        if let Some(design) = linked.remove(from) {
            linked.insert(to.into(), design);
        }
        self.doc.link(linked.into());
        self.named = None;
        self.map_refs(&mut Relabel { from, to });
        Ok(())
    }

    /// Tells it which designs are behind its libraries, so that one that was
    /// just added can be used at once.
    pub fn link(&mut self, linked: Arc<LibraryDocs>) {
        self.doc.link(linked);
        self.named = None;
    }

    /// Stops using a library.
    ///
    /// # Errors
    ///
    /// Refuses while its components are in use, unless `users` says what to do.
    pub fn remove_library(&mut self, name: &str, users: Users) -> Result<(), EditError> {
        if !self
            .doc
            .libraries()
            .iter()
            .any(|library| &*library.name == name)
        {
            let names = self.doc.libraries().iter().map(|library| &*library.name);
            return Err(EditError::not_found(format!(
                "there is no library `{name}`{}",
                did_you_mean(name, names)
            )));
        }
        self.let_go_of_library(name, users)?;
        Arc::make_mut(&mut self.doc.libraries).retain(|library| &*library.name != name);
        self.named = None;
        Ok(())
    }

    /// Looks over what changed for things that work but show nothing: missing
    /// variables, pictures and components. Adds a warning for each.
    pub fn review(&mut self) {
        let delta = crate::Delta::between(&self.before, &self.doc);
        let mut resolver = crate::Resolver::new(&self.doc);
        let mut tops: Vec<Id> = delta
            .layers()
            .filter(|(_, change)| change.after.is_some())
            .filter_map(|(id, _)| self.doc.top_of(id))
            .collect();
        tops.sort_by_cached_key(|top| self.doc.place_in_order(*top));
        tops.dedup();
        let changed: BTreeSet<Id> = delta.layers().map(|(id, _)| id).collect();
        for top in tops {
            resolver.resolve(top);
        }
        let mut found: Vec<String> = Vec::new();
        for (id, change) in delta.layers() {
            let own = change.after.as_ref().and_then(|layer| layer.theme());
            let old = change.before.as_ref().and_then(|layer| layer.theme());
            let trouble = own.filter(|own| Some(*own) != old);
            let trouble = trouble.and_then(|theme| self.theme_trouble(theme));
            found.extend(trouble.map(|what| format!("{}: {what}", self.called(&id.into()))));
        }
        for trouble in resolver.troubles.iter().filter(|trouble| {
            trouble
                .path
                .steps()
                .iter()
                .any(|step| changed.contains(step))
        }) {
            let what = match &trouble.kind {
                crate::TroubleKind::Variable { name, key } => {
                    let names = self.doc.vars().iter().map(|var| &*var.name);
                    let why = if self.doc.var(name).is_some() {
                        "isn't the right type for it".to_owned()
                    } else {
                        format!("isn't there{}", did_you_mean(name, names))
                    };
                    format!("`{key}` uses `${name}`, which {why}")
                }
                crate::TroubleKind::Asset(id) => format!("the asset `{id}` isn't in the file"),
                crate::TroubleKind::Use(problem) => match problem {
                    crate::UseProblem::NoComponent(of) => format!("its component {of} isn't there"),
                    crate::UseProblem::Loop(of) => format!("its component {of} contains itself"),
                    crate::UseProblem::Set { name, why } => format!("`{name}` can't be set: {why}"),
                },
            };
            let line = format!("{}: {what}", self.called(&trouble.path));
            if !found.contains(&line) {
                found.push(line);
            }
        }
        let more = found.len().saturating_sub(20);
        found.truncate(20);
        if more > 0 {
            found.push(format!("and {more} more like these"));
        }
        self.warnings.extend(found);
    }
}

/// Changes an asset's ID wherever a layer has it, but never what it says.
fn rename(json: &mut Json, from: &str, to: &str) {
    match json {
        Json::String(word) if word == from => to.clone_into(word),
        Json::Array(items) => items.iter_mut().for_each(|item| rename(item, from, to)),
        Json::Object(map) => {
            let items = map
                .iter_mut()
                .filter(|(key, _)| !matches!(&***key, "text" | "name"));
            items.for_each(|(_, item)| rename(item, from, to));
        }
        _ => {}
    }
}

fn read_color(json: &Json) -> Result<Bind<Color>, Expected> {
    match VarValue::read("color", json)? {
        VarValue::Color(color) => Ok(color),
        _ => Err(Expected::new("a colour", json)),
    }
}

/// `json` with a variable's value in the place of its name. `words` is for
/// text, where only `{"var": …}` is a variable.
fn inlined(json: &Json, name: &str, value: &Json, words: bool) -> Option<Json> {
    match json {
        Json::String(text) if !words && text.strip_prefix('$') == Some(name) => Some(value.clone()),
        Json::Array(items) => {
            let new: Vec<Option<Json>> = items
                .iter()
                .map(|item| inlined(item, name, value, words))
                .collect();
            new.iter().any(Option::is_some).then(|| {
                items
                    .iter()
                    .zip(new)
                    .map(|(old, new)| new.unwrap_or_else(|| old.clone()))
                    .collect()
            })
        }
        Json::Object(map) => {
            if map.len() == 1 && map.get("var").and_then(Json::as_str) == Some(name) {
                return Some(value.clone());
            }
            let mut new = None;
            for (key, item) in map {
                if let Some(item) = inlined(item, name, value, key == "text") {
                    new.get_or_insert_with(|| map.clone())[key] = item;
                }
            }
            new.map(Json::Object)
        }
        _ => None,
    }
}
