//
//  Zoba
//  links.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What can be done with a cell besides changing what is in it, which is the
//! menu of the right button.

use std::sync::Arc;

use gpui_kit::{
    App, ClickEvent, Entity, Pixels, Point, SharedString, Window,
    component::menu::{PopupMenu, PopupMenuItem},
};
use zoba_panel::inspect::{Cell, Did, Goes};

use super::{Cells, Wish, name_of};
use crate::ui::ask::Question;

/// One line of the menu.
enum Link {
    /// Lets somebody choose a variable.
    Follow,
    /// Lets somebody type another name.
    Rename,
    /// Does something at once.
    Answer(SharedString, Did),
    /// Asks for some words first.
    Ask(&'static str, Question, fn(String) -> Did),
    /// Goes somewhere.
    Go(&'static str, Goes),
}

/// Everything that can be done with a cell, in groups.
fn of(cell: &Cell) -> Vec<Vec<Link>> {
    let links = cell.links();
    let about = SharedString::from(cell.about.to_lowercase());
    let mut value = Vec::new();
    if cell.can_follow() {
        value.push(Link::Follow);
    }
    if links.can_name {
        let question = Question {
            title: "A new variable".into(),
            words: about.clone(),
            hint: "Its name".into(),
            yes: "Make it".into(),
            ..Question::default()
        };
        let title = "Make a variable of it…";
        value.push(Link::Ask(title, question, Did::Named));
    }
    if let Some(name) = &cell.follows {
        let title = format!("Stop following {name}");
        value.push(Link::Answer(title.into(), Did::Unfollow));
    }
    if links.can_promise {
        let question = Question {
            title: "A property of the component".into(),
            words: about,
            hint: "Its name".into(),
            yes: "Add it".into(),
            ..Question::default()
        };
        let title = "Let each use have its own…";
        value.push(Link::Ask(title, question, Did::Promised));
    }
    if links.can_reset {
        let title = "Back to what the component says";
        value.push(Link::Answer(title.into(), Did::Reset));
    }
    if let Some(same) = &links.same_as {
        let title = format!("The same as {same}");
        value.push(Link::Answer(title.into(), Did::Reset));
    }
    let mut own = Vec::new();
    if let Some(goes @ Goes::Library(name)) = &cell.goes {
        own.push(Link::Go("Open it", goes.clone()));
        let other = Goes::File(Some(name.clone()));
        own.push(Link::Go("Use another file for it…", other));
    }
    if links.can_rename {
        own.push(Link::Rename);
    }
    if links.can_describe {
        let question = Question {
            title: format!("What {} is for", cell.label).into(),
            words: SharedString::from(cell.note.clone().unwrap_or_default()),
            hint: "Everybody who looks for a variable sees this".into(),
            yes: "Save".into(),
            can_be_empty: true,
        };
        let title = "Say what it is for…";
        own.push(Link::Ask(title, question, Did::Described));
    }
    if links.can_find {
        own.push(Link::Answer("Select what uses it".into(), Did::Found));
    }
    let mut place = Vec::new();
    for (title, by) in [("Move up", 1), ("Move down", -1)] {
        // From the first place there is no way up.
        if cell.write(&Did::Moved(by)).is_some() {
            place.push(Link::Answer(title.into(), Did::Moved(by)));
        }
    }
    if cell.can_go {
        place.push(Link::Answer("Remove".into(), Did::Removed));
    }
    let mut all = vec![value, own, place];
    all.retain(|group| !group.is_empty());
    all
}

/// Whether there is anything to do with it.
pub(super) fn has_any(cell: &Cell) -> bool {
    !of(cell).is_empty()
}

/// The menu for a cell, at a place in the window.
pub(super) fn menu(
    menu: PopupMenu,
    cell: &Cell,
    cells: &Entity<Cells>,
    at: Point<Pixels>,
) -> PopupMenu {
    let mut menu = menu;
    for (number, group) in of(cell).into_iter().enumerate() {
        if number > 0 {
            menu = menu.separator();
        }
        for link in group {
            menu = menu.item(item(link, &cell.id, cells, at));
        }
    }
    menu
}

/// Does what a line of the menu says.
type Act = Box<dyn Fn(&mut Window, &mut App)>;

fn item(link: Link, id: &Arc<str>, cells: &Entity<Cells>, at: Point<Pixels>) -> PopupMenuItem {
    let (cells, id) = (cells.clone(), Arc::clone(id));
    let (title, act): (SharedString, Act) = match link {
        Link::Follow => {
            let act = move |window: &mut Window, cx: &mut App| {
                cells.update(cx, |cells, cx| cells.begin_with_variables(&id, window, cx));
            };
            ("Follow a variable…".into(), Box::new(act))
        }
        Link::Rename => {
            let act = move |window: &mut Window, cx: &mut App| {
                cells.update(cx, |cells, cx| {
                    cells.begin(name_of(&id), false, window, cx);
                });
            };
            ("Rename".into(), Box::new(act))
        }
        Link::Answer(title, did) => {
            let act = move |_: &mut Window, cx: &mut App| {
                cells.update(cx, |cells, cx| cells.answer(&id, &did, cx));
            };
            (title, Box::new(act))
        }
        Link::Ask(title, question, did) => {
            let act = move |window: &mut Window, cx: &mut App| {
                let question = question.clone();
                cells.update(cx, |cells, cx| {
                    cells.ask(&id, question, at, did, window, cx);
                });
            };
            (title.into(), Box::new(act))
        }
        Link::Go(title, goes) => {
            let act = move |_: &mut Window, cx: &mut App| {
                cells.update(cx, |_, cx| cx.emit(Wish::Go(goes.clone())));
            };
            (title.into(), Box::new(act))
        }
    };
    PopupMenuItem::new(title).on_click(move |_: &ClickEvent, window, cx| act(window, cx))
}
