//
//  Zoba
//  vars.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The variables of a design: a line for each in the panel, and a table of
//! what they are in every theme.

use std::{collections::BTreeSet, rc::Rc, sync::Arc};

use serde_json::{Value as Json, json};
use zoba_doc::{Document, VarTable};
use zoba_file::{Axis, Id, JsonMap, Name, Theme, Var, VarValue};
use zoba_hand::Hand;
use zoba_view::View;

use super::{
    Add, Cell, Change, Did, Field, Form, Goes, Lead, Line, Links, Panel, Section, Shows, own::Own,
    page,
};
use crate::search::Wanted;

/// What can be added: what that is, the name it gets, its type, and what it is
/// at first.
fn kinds() -> [(&'static str, &'static str, &'static str, Json); 4] {
    [
        ("Colour", "colour", "color", json!("#8A8F98")),
        ("Number", "number", "number", json!(8)),
        ("Words", "words", "text", json!("Words")),
        ("Switch", "switch", "toggle", json!(true)),
    ]
}

/// The name of a variable's line in code.
fn id_of(name: &str) -> String {
    format!("var.{name}")
}

/// A name that nothing has yet: `colour`, `colour-2` and so on.
pub(super) fn fresh(name: &str, is_taken: impl Fn(&str) -> bool) -> String {
    let more = (2..).map(|count| format!("{name}-{count}"));
    let mut all = std::iter::once(name.to_owned()).chain(more);
    all.find(|own| !is_taken(own)).unwrap_or_default()
}

const fn lead(value: &VarValue) -> Lead {
    Lead::Icon(match value {
        VarValue::Color(_) => "palette",
        VarValue::Number(_) => "hash",
        VarValue::Text(_) => "type",
        VarValue::Toggle(_) => "toggle-left",
    })
}

/// The words of a theme, such as `dark, large`.
fn words_of(theme: &Theme) -> String {
    let own: Vec<&str> = theme.0.values().map(|value| &**value).collect();
    own.join(", ")
}

/// What is so in a theme that isn't what is usual.
fn unusual(axes: &[Axis], theme: &Theme) -> Theme {
    let own = theme.0.iter().filter(|(axis, value)| {
        let known = axes.iter().find(|own| own.name == **axis);
        known.is_some_and(|own| own.values.first() != Some(*value) && own.values.contains(value))
    });
    Theme(
        own.map(|(axis, value)| (axis.clone(), value.clone()))
            .collect(),
    )
}

/// The theme that a change of a variable is for, while somebody looks at the
/// design in another theme than usual.
///
/// Whoever looks at the dark colours and changes one means the dark one. A
/// number is only something else in the dark when that is so for others.
fn aim(doc: &Document, var: &Var, seen: &Theme) -> Theme {
    let whole = VarTable::new(doc).theme(seen);
    if let Some((when, _)) = var.entry_in(&whole) {
        return when.clone();
    }
    let kind = var.value.type_name();
    let alike = doc
        .vars()
        .iter()
        .filter(|own| own.value.type_name() == kind);
    let said: BTreeSet<&Name> = alike
        .flat_map(|own| own.when.iter().flat_map(|(when, _)| when.0.keys()))
        .collect();
    let here = unusual(doc.axes(), seen);
    let own = here.0.iter().filter(|(axis, _)| said.contains(axis));
    let own = Theme(
        own.map(|(axis, value)| (axis.clone(), value.clone()))
            .collect(),
    );
    if own.0.is_empty() && kind == "color" {
        return here;
    }
    own
}

/// What a variable is in a theme. `aim` is where a change goes, and empty when
/// that is what it usually is.
fn value(view: &Arc<View>, var: &Var, id: String, seen: &Theme, aim: Theme) -> Own {
    let name = var.name.clone();
    let mut entries = var.when.iter();
    let said = if aim.0.is_empty() {
        Some(&var.value)
    } else {
        let own = entries.find(|(when, _)| *when == aim);
        own.map(|(_, value)| value)
    };
    let for_whom = if aim.0.is_empty() {
        String::new()
    } else {
        format!(" for {}", words_of(&aim))
    };
    let (theme, can_lapse) = (VarTable::new(view.doc()).theme(seen), !aim.0.is_empty());
    Own {
        id: id.into(),
        label: "".into(),
        about: format!("{name}{for_whom}").into(),
        what: format!("Changed the variable {name}{for_whom}").into(),
        kind: var.value.type_name(),
        now: said.map(VarValue::to_json),
        usual: Some(var.value_in(&theme).to_json()),
        can_lapse,
        itself: Some(name.clone()),
        put: Rc::new(move |draft, value| draft.set_value(&name, &aim, value)),
        view: Arc::clone(view),
        theme,
    }
}

/// The same cell for all of a variable, which has a name and can go.
fn whole(mut cell: Cell, view: &Arc<View>, var: &Var, page: Id) -> Cell {
    let name = var.name.clone();
    cell.label = name.clone();
    cell.note.clone_from(&var.about);
    cell.can_go = true;
    let (doc, own) = (Arc::clone(view), name.clone());
    let users = move || {
        let doc = doc.doc();
        let mut all = doc.followers(&own);
        all.retain(|id| doc.page_of(*id) == Some(page));
        all.sort_by_cached_key(|id| doc.place_in_order(*id));
        all
    };
    let (find, links) = (users.clone(), Rc::clone(&cell.links));
    cell.links = Rc::new(move || Links {
        can_rename: true,
        can_describe: true,
        can_find: !find().is_empty(),
        ..links()
    });
    let (view, write) = (Arc::clone(view), Rc::clone(&cell.write));
    cell.write = Rc::new(move |did| {
        let own = name.clone();
        match did {
            Did::Renamed(new) => {
                let new = new.trim().trim_start_matches('$').to_owned();
                if new.is_empty() || new == *own {
                    return None;
                }
                let what = format!("Renamed the variable {own} to {new}");
                Some(Change::edit(what, move |draft| {
                    draft.rename_var(&own, &new)
                }))
            }
            Did::Described(words) => {
                let about = json!({ &*own: {"about": words.trim()} });
                let Json::Object(about) = about else {
                    return None;
                };
                let what = format!("Said what the variable {own} is for");
                Some(Change::edit(what, move |draft| draft.set_vars(&about)))
            }
            Did::Found => Some(Change::Pick(users().into_iter().map(Into::into).collect())),
            Did::Removed => {
                let what = format!("Removed the variable {own}");
                Some(Change::edit(what, move |draft| draft.remove_var(&own)))
            }
            Did::Moved(by) => {
                let vars = view.doc().vars();
                let at = vars.iter().position(|var| var.name == own)?;
                // Further up is nearer to the start of the list.
                let to = at.checked_add_signed(-by).filter(|to| *to < vars.len())?;
                let what = format!("Moved the variable {own}");
                Some(Change::edit(what, move |draft| draft.move_var(&own, to)))
            }
            did => write(did),
        }
    });
    cell
}

/// What can be added to the variables.
fn adds(doc: &Document) -> Vec<Add> {
    let all = kinds().into_iter().map(|(title, name, kind, value)| {
        let name = fresh(name, |name| doc.var(name).is_some());
        let field = format!("{}:name", id_of(&name));
        let line = json!({"type": kind, "value": value});
        let add = Add::new(title, move || {
            let what = format!("Added the variable {name}");
            let new = JsonMap::from_iter([(name.clone(), line.clone())]);
            Some(Change::edit(what, move |draft| draft.set_vars(&new)))
        });
        add.and_then(field)
    });
    all.collect()
}

/// The variables, as they are in the theme somebody looks at.
pub(super) fn section(hand: &Hand) -> Section {
    let view = hand.view();
    let doc = view.doc();
    let cells = doc.vars().iter().map(|var| {
        let aim = aim(doc, var, view.theme());
        let own = value(view, var, id_of(&var.name), view.theme(), aim);
        whole(own.line(lead(&var.value)), view, var, hand.page())
    });
    let all = Section::new("variables", "Variables", cells.collect()).listed();
    Section {
        more: (!doc.vars().is_empty()).then(|| ("Table".into(), Goes::Variables)),
        ..all.adding(adds(doc))
    }
}

/// The themes that a variable can be something else in, each with what it is
/// called. The first is what is usual.
fn columns(doc: &Document) -> Vec<(String, Theme)> {
    let axes = doc.axes();
    let firsts = axes.iter().filter_map(|axis| axis.values.first());
    let usual: Vec<&str> = firsts.map(|value| &**value).collect();
    let usual = if usual.is_empty() {
        "Value".to_owned()
    } else {
        usual.join(", ")
    };
    let mut all = vec![(usual, Theme::default())];
    let single = axes.iter().flat_map(|axis| {
        let rest = axis.values.iter().skip(1);
        rest.map(|value| Theme([(axis.name.clone(), value.clone())].into()))
    });
    // Two at once only count where some variable says something for that.
    let said = doc.vars().iter().flat_map(|var| var.when.iter());
    let several = said.map(|(when, _)| unusual(axes, when));
    for theme in single.chain(several.filter(|when| when.0.len() > 1)) {
        if !all.iter().any(|(_, own)| *own == theme) {
            all.push((words_of(&theme), theme));
        }
    }
    all
}

impl Panel {
    /// All variables whose names or values fit some words, with what they are
    /// in every theme, and under them the themes there are.
    #[must_use]
    pub fn of_variables(hand: &Hand, words: &str) -> Self {
        let view = hand.view();
        let doc = view.doc();
        let columns = columns(doc);
        let wanted = Wanted::new(words);
        let mut cells = Vec::new();
        for var in doc.vars() {
            let name = Line {
                lead: lead(&var.value),
                // What it is stands beside it.
                field: Field {
                    is_off: true,
                    ..Field::default()
                },
                is_on: None,
                is_faint: false,
            };
            let mut values = Vec::new();
            let mut said = var.about.as_deref().unwrap_or_default().to_owned();
            for (at, (title, theme)) in columns.iter().enumerate() {
                let id = format!("{}@{title}", id_of(&var.name));
                // What is usual may be said for the first themes by name.
                let aim = if at == 0 {
                    let whole = VarTable::new(doc).theme(theme);
                    let entry = var.entry_in(&whole);
                    entry.map_or_default(|(when, _)| when.clone())
                } else {
                    theme.clone()
                };
                let mut cell = value(view, var, id, theme, aim).line(lead(&var.value));
                if let Shows::Line(line) = &cell.shows {
                    said = format!("{said} {} {}", line.field.text, line.field.hint);
                    if at > 0 && !line.is_faint {
                        let same: Arc<str> = columns[0].0.as_str().into();
                        let links = Rc::clone(&cell.links);
                        cell.links = Rc::new(move || Links {
                            same_as: Some(Arc::clone(&same)),
                            ..links()
                        });
                    }
                }
                values.push(cell);
            }
            if !wanted.is_anything() && wanted.fit(&var.name, &said).is_none() {
                continue;
            }
            let first = value(
                view,
                var,
                id_of(&var.name),
                &Theme::default(),
                Theme::default(),
            );
            let mut first = first.line(lead(&var.value));
            first.shows = Shows::Line(name);
            first.variables = None;
            first.follows = None;
            first.opens = None;
            cells.push(whole(first, view, var, hand.page()));
            cells.append(&mut values);
        }
        let titles = columns.iter().map(|(title, _)| Arc::from(title.as_str()));
        let titles = std::iter::once(Arc::from("")).chain(titles).collect();
        let section = Section {
            form: Form::Table(titles),
            ..Section::new("variables", "Variables", cells)
        };
        Self {
            title: "Variables".into(),
            mark: None,
            of: None,
            sections: vec![section.adding(adds(doc)), page::themes(doc)],
        }
    }
}

#[cfg(test)]
#[path = "vars_tests.rs"]
mod tests;
