//
//  Zoba
//  page.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What there is to say when nothing is selected: about the page, and about
//! everything the whole design shares.

use std::{rc::Rc, sync::Arc};

use jiff::{Timestamp, tz::TimeZone};
use serde_json::{Value as Json, json};
use zoba_doc::{Document, Draft, EditError, Users, VarTable};
use zoba_file::{Axis, Comment, JsonMap, Library, Name, VarValue};
use zoba_hand::{Act, Busy, Hand, Tool};

use super::{
    Add, Cell, Change, Did, Field, Goes, Lead, Line, Links, Panel, Room, Section, Shows,
    own::Own,
    vars::{self, fresh},
};
use crate::when::when;

/// How many of the comments that are done with are listed.
const DONE: usize = 5;

/// A line that only says something, and may lead somewhere.
fn line(id: String, label: &str, about: String, line: Line) -> Cell {
    Cell {
        id: id.into(),
        label: label.into(),
        about: about.into(),
        room: Room::Whole,
        shows: Shows::Line(line),
        follows: None,
        can_go: false,
        goes: None,
        note: None,
        offers: None,
        variables: None,
        opens: None,
        links: Rc::new(Links::default),
        write: Rc::new(|_| None),
    }
}

/// A change of something by its name.
fn edit(
    what: String,
    name: &Name,
    edit: impl Fn(&mut Draft, &str) -> Result<(), EditError> + 'static,
) -> Change {
    let name = name.clone();
    Change::edit(what, move |draft| edit(draft, &name))
}

/// How the page itself looks.
fn page(hand: &Hand) -> Option<Section> {
    let view = hand.view();
    let id = hand.page();
    let page = view.doc().page(id)?;
    let background = Own {
        id: "page.background".into(),
        label: "Background".into(),
        about: "background".into(),
        what: "Changed the page's background".into(),
        kind: "color",
        now: page
            .background
            .clone()
            .map(|own| VarValue::Color(own).to_json()),
        usual: None,
        can_lapse: true,
        itself: None,
        put: Rc::new(move |draft, value| {
            let value = value.cloned().unwrap_or_default();
            let keys = JsonMap::from_iter([("background".to_owned(), value)]);
            draft.update_page(id, &keys)
        }),
        theme: VarTable::new(view.doc()).theme(view.theme()),
        view: Arc::clone(view),
    };
    let mut background = background.cell();
    background.can_go = page.background.is_some();
    let mut cells = vec![background];
    if !page.guides.is_empty() {
        let count = page.guides.x.len() + page.guides.y.len();
        let field = Field {
            text: count.to_string().into(),
            is_off: true,
            ..Field::default()
        };
        let own = Line {
            lead: Lead::Icon("ruler"),
            field: field.clone(),
            is_on: None,
            is_faint: false,
        };
        let mut cell = line("page.guides".to_owned(), "Guides", "Guides".to_owned(), own);
        cell.shows = Shows::Field(field);
        cell.can_go = true;
        cell.write =
            Rc::new(|did| matches!(did, Did::Removed).then_some(Change::Act(Act::NoGuides)));
        cells.push(cell);
    }
    // The panel is called like the page.
    Some(Section::new("page", "", cells))
}

/// The first line of what somebody wrote.
fn first_line(words: &str) -> &str {
    let mut lines = words.lines().map(str::trim);
    lines.find(|line| !line.is_empty()).unwrap_or_default()
}

fn comment(doc: &Document, hand: &Hand, own: &Comment, now: i64, zone: &TimeZone) -> Cell {
    let at = own.first.at.parse::<Timestamp>().ok();
    let mut text = at.map_or_default(|at| when(at.as_second(), now, zone));
    let page = doc.page_of(own.on).filter(|page| *page != hand.page());
    if let Some(page) = page.and_then(|page| doc.page(page)) {
        text = format!("{}, {text}", page.name);
    }
    if !own.replies.is_empty() {
        let count = own.replies.len();
        let words = if count == 1 { "answer" } else { "answers" };
        text = format!("{count} {words}, {text}");
    }
    let letter = own.first.by.chars().next().unwrap_or('?');
    let shown = Line {
        lead: if own.resolved {
            Lead::Icon("check")
        } else {
            Lead::Letter(letter, Busy::color_of(&own.first.by))
        },
        field: Field {
            text: text.into(),
            is_off: true,
            ..Field::default()
        },
        is_on: None,
        is_faint: own.resolved,
    };
    let words = first_line(&own.first.text);
    let id = format!("comment.{}", own.id);
    let mut cell = line(id, words, format!("What {} wrote", own.first.by), shown);
    cell.goes = Some(Goes::Comment(own.id));
    cell
}

/// What people and agents have written on the design. What is on this page
/// comes first, and what is new before what is old.
fn comments(hand: &Hand, now: i64, zone: &TimeZone) -> Section {
    let doc = hand.view().doc();
    let mut all: Vec<&Arc<Comment>> = doc.comments().collect();
    all.sort_by(|one, other| {
        let order = |own: &Comment| (own.resolved, doc.page_of(own.on) != Some(hand.page()));
        let newest = other.first.at.cmp(&one.first.at);
        order(one).cmp(&order(other)).then(newest)
    });
    let mut done = 0;
    all.retain(|own| {
        done += usize::from(own.resolved);
        !own.resolved || done <= DONE
    });
    let cells = all
        .into_iter()
        .map(|own| comment(doc, hand, own, now, zone));
    let add = Add::new("A comment", || Some(Change::Take(Tool::Comment)));
    let section = Section::new("comments", "Comments", cells.collect());
    section.listed().adding(vec![add])
}

/// What the values of an axis become when somebody types them anew.
#[derive(Debug, PartialEq, Eq)]
struct Retyped {
    values: Vec<Name>,
    /// Which of the old ones have only got another name.
    renamed: Vec<(Name, Name)>,
}

fn retyped(old: &[Name], words: &str) -> Option<Retyped> {
    let mut new: Vec<Name> = Vec::new();
    for word in words.split([',', ';']).map(str::trim) {
        if !word.is_empty() && !new.iter().any(|own| **own == *word) {
            new.push(word.into());
        }
    }
    if new.is_empty() {
        return None;
    }
    let is_new_name = |(one, other): &(&Name, &Name)| !new.contains(one) && !old.contains(other);
    let renamed = if new.len() == old.len() {
        let pairs = old.iter().zip(&new).filter(is_new_name);
        pairs
            .map(|(one, other)| (one.clone(), other.clone()))
            .collect()
    } else {
        Vec::new()
    };
    Some(Retyped {
        values: new,
        renamed,
    })
}

fn axis(own: &Axis) -> Cell {
    let values: Vec<&str> = own.values.iter().map(|value| &**value).collect();
    let text: Arc<str> = values.join(", ").into();
    let shown = Line {
        lead: Lead::Icon("contrast"),
        field: Field {
            typed: Arc::clone(&text),
            text,
            ..Field::default()
        },
        is_on: None,
        is_faint: false,
    };
    let id = format!("axis.{}", own.name);
    let mut cell = line(id, &own.name, format!("What {} can be", own.name), shown);
    cell.can_go = true;
    cell.links = Rc::new(|| Links {
        can_rename: true,
        ..Links::default()
    });
    let (name, old) = (own.name.clone(), own.values.clone());
    cell.write = Rc::new(move |did| match did {
        Did::Typed(words) => {
            let new = retyped(&old, words)?;
            let what = format!("Changed the theme {name}");
            Some(edit(what, &name, move |draft, name| {
                for (from, to) in &new.renamed {
                    draft.rename_axis_value(name, from, to)?;
                }
                let values: Json = new.values.iter().map(|value| json!(**value)).collect();
                draft.set_axes(&JsonMap::from_iter([(name.to_owned(), values)]))
            }))
        }
        Did::Renamed(new) if !new.trim().is_empty() => {
            let new = new.trim().to_owned();
            let what = format!("Renamed the theme {name} to {new}");
            Some(edit(what, &name, move |draft, name| {
                draft.rename_axis(name, &new)
            }))
        }
        Did::Removed => {
            let what = format!("Removed the theme {name}");
            Some(edit(what, &name, |draft, name| {
                draft.set_axes(&JsonMap::from_iter([(name.to_owned(), Json::Null)]))
            }))
        }
        _ => None,
    });
    cell
}

/// A new axis with these values.
fn new_axis(doc: &Document, title: &str, name: &str, values: &'static [&'static str]) -> Add {
    let name = fresh(name, |name| doc.axes().iter().any(|own| &*own.name == name));
    let field = format!("axis.{name}:name");
    let add = Add::new(title, move || {
        let values = JsonMap::from_iter([(name.clone(), json!(values))]);
        let what = format!("Added the theme {name}");
        Some(Change::edit(what, move |draft| draft.set_axes(&values)))
    });
    add.and_then(field)
}

/// What the design can be shown in, such as light and dark.
pub(super) fn themes(doc: &Document) -> Section {
    let has_dark = doc.axes().iter().any(|own| {
        let mut values = own.values.iter();
        values.any(|value| &**value == "dark")
    });
    let mut adds = vec![new_axis(
        doc,
        "Something else",
        "theme",
        &["first", "second"],
    )];
    if !has_dark {
        let mut dark = new_axis(doc, "Light and dark", "mode", &["light", "dark"]);
        // Everybody calls it that.
        dark.then = None;
        adds.insert(0, dark);
    }
    let cells = doc.axes().iter().map(axis).collect();
    let section = Section::new("themes", "Themes", cells);
    section.listed().adding(adds)
}

fn library(doc: &Document, own: &Library) -> Cell {
    let linked = doc.linked().get(&own.name);
    let file = own.file.rsplit('/').next().unwrap_or(&own.file);
    let text = if linked.is_some() { file } else { "not found" };
    let shown = Line {
        lead: Lead::Icon("library"),
        field: Field {
            text: text.into(),
            is_off: true,
            ..Field::default()
        },
        is_on: None,
        is_faint: linked.is_none(),
    };
    let id = format!("library.{}", own.name);
    let mut cell = line(id, &own.name, format!("The library {}", own.name), shown);
    cell.can_go = true;
    cell.note = Some(Arc::clone(&own.file));
    cell.goes = Some(Goes::Library(own.name.clone()));
    cell.links = Rc::new(|| Links {
        can_rename: true,
        ..Links::default()
    });
    let name = own.name.clone();
    cell.write = Rc::new(move |did| match did {
        Did::Renamed(new) if !new.trim().is_empty() => {
            let new = new.trim().to_owned();
            let what = format!("Renamed the library {name} to {new}");
            Some(edit(what, &name, move |draft, name| {
                draft.rename_library(name, &new)
            }))
        }
        Did::Removed => {
            let what = format!("Stopped using the library {name}");
            Some(edit(what, &name, |draft, name| {
                draft.remove_library(name, Users::Detach)
            }))
        }
        _ => None,
    });
    cell
}

/// The other designs it uses components and variables of.
fn libraries(doc: &Document) -> Section {
    let cells = doc.libraries().iter().map(|own| library(doc, own));
    let section = Section::new("libraries", "Libraries", cells.collect());
    let add = Add::going("Use another design", Goes::File(None));
    section.listed().adding(vec![add])
}

impl Panel {
    /// The panel for the page, which is there when nothing is selected. `now`
    /// is in seconds since 1970.
    #[must_use]
    pub fn of_page(hand: &Hand, now: i64, zone: &TimeZone) -> Self {
        let doc = hand.view().doc();
        let title = doc.page(hand.page()).map(|page| Arc::from(&*page.name));
        let mut sections = Vec::new();
        sections.extend(page(hand));
        sections.push(vars::section(hand));
        sections.push(themes(doc));
        sections.push(comments(hand, now, zone));
        sections.push(libraries(doc));
        Self {
            title: title.unwrap_or_default(),
            mark: None,
            of: None,
            sections,
        }
    }
}

#[cfg(test)]
#[path = "page_tests.rs"]
mod tests;
