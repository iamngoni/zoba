//
//  Zoba
//  web.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Web pages that become layers. That takes a while, so everybody goes on
//! with what they do, and hears when a page is there.

use std::path::PathBuf;

use futures::{StreamExt as _, channel::mpsc::unbounded};
use gpui_kit::{AppContext as _, Context, EntityId, SharedString, Task, Window};
use zoba_doc::EditError;
use zoba_engine::{Author, Design, NotMade};
use zoba_file::{Id, Path};
use zoba_hand::{Screen, with_screens};
use zoba_html::{CantRead, Layers};
use zoba_mcp::{CantTurn, Desk, WebPage};
use zoba_view::Camera;
use zoba_web::CantBrowse;

use super::{
    Offer, Shell,
    files::{make, sentence},
};
use crate::{
    importer::{Importer, On, Order},
    ui::floats::Place,
};

/// What the card is called among what floats.
const CARD: &str = "import";

/// Something that takes a while.
pub(super) struct Going {
    number: usize,
    /// What it is doing now.
    pub words: SharedString,
    /// This ends with it.
    _work: Task<()>,
}

/// Where somebody is in the window. When that is the same a while later, they
/// have only waited.
#[derive(Clone, Debug, PartialEq)]
struct Whereabouts {
    tab: EntityId,
    page: Id,
    camera: Camera,
    picked: Vec<Path>,
    /// Whether they are in the middle of something.
    is_busy: bool,
}

/// Pages that are in a design by now.
struct Brought {
    design: Design,
    /// Whether that was made for them.
    is_new: bool,
    layers: Vec<Id>,
    /// Where somebody was when they asked for them.
    was: Option<Whereabouts>,
    words: String,
}

/// What came of a page on each of the screens it was wanted on.
struct Came {
    screens: Vec<Screen>,
    notes: Vec<String>,
    /// What it couldn't be read on, and why.
    lost: Vec<(On, CantTurn)>,
}

impl Came {
    fn of(name: &str, all: impl Iterator<Item = (On, Result<Layers, CantTurn>)>) -> Self {
        let all: Vec<_> = all.collect();
        let is_one = all.len() == 1;
        let mut came = Self {
            screens: Vec::new(),
            notes: Vec::new(),
            lost: Vec::new(),
        };
        for (on, own) in all {
            let own = match own {
                Ok(own) => own,
                Err(why) => {
                    came.lost.push((on, why));
                    continue;
                }
            };
            let serde_json::Value::Object(mut layer) = own.layer else {
                continue;
            };
            // Whoever has several wants to know which is which.
            let name = if is_one {
                name.to_owned()
            } else {
                format!("{name} {}", on.title().to_lowercase())
            };
            layer.insert("name".to_owned(), name.into());
            came.screens.push(Screen {
                layer,
                assets: own.assets,
            });
            for note in own.notes {
                if !came.notes.contains(&note) {
                    came.notes.push(note);
                }
            }
        }
        came
    }

    /// What to say of it.
    fn words(&self, name: &str) -> String {
        let mut words = format!("{name} is in.");
        for (on, why) in &self.lost {
            let on = on.title().to_lowercase();
            words = format!("{words} But not as on a {on}: {}", reason(why));
        }
        match &self.notes[..] {
            [] => words,
            [only] => format!("{words} {}", sentence(only)),
            [first, others @ ..] => {
                let others = match others.len() {
                    1 => "And one more thing looks a little different.".to_owned(),
                    many => format!("And {many} more things look a little different."),
                };
                format!("{words} {} {others}", sentence(first))
            }
        }
    }
}

/// Why a page can't become layers, for people.
fn reason(why: &CantTurn) -> String {
    if let CantTurn::Read(CantRead::Browse(CantBrowse::Unreachable { address, why })) = why {
        let address = address.split_once("://").map_or(&**address, |own| own.1);
        let address = address.trim_end_matches('/');
        let end = if why.ends_with('?') { "" } else { "." };
        return format!("Zoba can't open {address}: {why}{end}");
    }
    sentence(&why.to_string())
}

/// Puts screens on a page of a design, or into a new one with this name.
fn put(
    desk: &Desk,
    goal: Option<(Design, Id)>,
    name: &str,
    all: &[Screen],
) -> Result<(Design, Vec<Id>), String> {
    let (design, page) = match goal {
        Some((design, page)) => (design, Some(page)),
        None => (make(desk, name).map_err(|why| why.to_string())?, None),
    };
    let mut made = Vec::new();
    let done = design.edit(&Author::User, &format!("Imported {name}"), |from| {
        let (doc, own) = with_screens(&from.doc, desk.studio(), page, all)?;
        made = own;
        Ok::<_, EditError>(doc)
    });
    match done {
        Ok(_) => Ok((design, made)),
        Err(NotMade::Failed(why)) => Err(why.to_string()),
        Err(NotMade::Stopped(why)) => Err(why.to_string()),
    }
}

impl Shell {
    /// Opens the card that asks for a web page.
    pub fn open_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (address, folder) = (self.address.clone(), self.folder(cx));
        let has_browser = self.desk.browser().name().is_some();
        let view = cx.new(|cx| Importer::new(address, folder, has_browser, window, cx));
        cx.subscribe_in(&view, window, |shell, _, order: &Order, window, cx| {
            shell.address.clone_from(&order.from);
            shell.import_page(order, window, cx);
        })
        .detach();
        self.floats.update(cx, |floats, cx| {
            floats.show(CARD, Place::Top, &view, window, cx);
        });
        if self.floats.read(cx).has(CARD) {
            view.update(cx, |card, cx| card.begin(window, cx));
        }
    }

    /// Where files are that somebody names: beside the design in front, or
    /// where new ones go.
    fn folder(&self, cx: &Context<Self>) -> PathBuf {
        let beside = self.board().and_then(|board| board.read(cx).folder());
        beside.unwrap_or_else(|| self.desk.engine().places().designs.clone())
    }

    fn whereabouts(&self, cx: &Context<Self>) -> Option<Whereabouts> {
        let own = self.board()?;
        let hand = own.read(cx).hand();
        Some(Whereabouts {
            tab: own.entity_id(),
            page: hand.page(),
            camera: hand.camera(),
            picked: hand.picked().to_vec(),
            is_busy: hand.is_busy() || hand.is_typing(),
        })
    }

    /// Makes layers of a page. They go on the page that is shown now, or into
    /// a new design when there is none.
    pub(super) fn import_page(
        &mut self,
        order: &Order,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (on, pages): (Vec<On>, Vec<_>) = order.pages(&self.folder(cx)).into_iter().unzip();
        let Some(name) = pages.first().map(WebPage::name) else {
            return;
        };
        let was = self.whereabouts(cx);
        let goal = self.board().map(|own| {
            let board = own.read(cx);
            (board.design().clone(), board.hand().page())
        });
        self.said += 1;
        let number = self.said;
        let desk = self.desk.clone();
        let (tell, mut told) = unbounded();
        let turned = cx.background_spawn(async move {
            desk.all_layers(&pages, &|| drop(tell.unbounded_send(())))
        });
        let called = name.clone();
        let work = cx.spawn_in(window, async move |shell, cx| {
            // This ends with the work, whatever comes of it.
            let mut left = on.len();
            while told.next().await.is_some() {
                left -= 1;
                if left == 0 {
                    let words = format!("Making layers of {called}…");
                    let done = shell.update(cx, |shell, cx| shell.go_on(number, words, cx));
                    // The window may be gone by now.
                    done.ok();
                }
            }
            let came = Came::of(&called, on.into_iter().zip(turned.await));
            let words = came.words(&called);
            let Ok(Some((desk, goal))) = shell.update(cx, |shell, cx| {
                // Its design may have been closed.
                let is_there = |own: &(Design, Id)| shell.has(&own.0, cx);
                let goal = goal.filter(is_there);
                if let ([], [(_, why), ..]) = (&came.screens[..], &came.lost[..]) {
                    shell.finish(number, cx);
                    shell.say(reason(why), true, cx);
                    return None;
                }
                Some((shell.desk.clone(), goal))
            }) else {
                return;
            };
            let is_new = goal.is_none();
            let put = cx.background_spawn(async move { put(&desk, goal, &called, &came.screens) });
            let put = put.await;
            let done = shell.update_in(cx, |shell, window, cx| {
                shell.finish(number, cx);
                match put {
                    Ok((design, layers)) => {
                        let own = Brought {
                            design,
                            is_new,
                            layers,
                            was,
                            words,
                        };
                        shell.brought(own, window, cx);
                    }
                    Err(why) => shell.say(sentence(&why), true, cx),
                }
            });
            done.ok();
        });
        self.going.push(Going {
            number,
            words: format!("Opening {name}…").into(),
            _work: work,
        });
        // What was said before is about something else.
        self.message = None;
        cx.notify();
    }

    /// Something that takes a while has come this far.
    fn go_on(&mut self, number: usize, words: String, cx: &mut Context<Self>) {
        let own = self.going.iter_mut().find(|own| own.number == number);
        if let Some(own) = own {
            own.words = words.into();
            cx.notify();
        }
    }

    /// It is over, or somebody has given it up.
    fn finish(&mut self, number: usize, cx: &mut Context<Self>) {
        self.going.retain(|own| own.number != number);
        cx.notify();
    }

    /// Gives up what takes a while and was asked for last.
    pub(super) fn stop_going(&mut self, cx: &mut Context<Self>) {
        self.going.pop();
        cx.notify();
    }

    /// Whether a design has a tab.
    fn has(&self, design: &Design, cx: &Context<Self>) -> bool {
        let mut all = self.boards.iter();
        all.any(|(board, _)| board.read(cx).design() == design)
    }

    /// Shows pages that have come in to whoever has waited for them. Everybody
    /// else stays where they are, and is told.
    fn brought(&mut self, new: Brought, window: &mut Window, cx: &mut Context<Self>) {
        let Brought {
            design,
            is_new,
            layers,
            was,
            words,
        } = new;
        if is_new {
            cx.add_recent_document(&design.path());
        }
        let is_front = |shell: &Self, cx: &Context<Self>| {
            let board = shell.board();
            board.is_some_and(|board| *board.read(cx).design() == design)
        };
        // A new design may be in front by itself already.
        let has_waited = self.whereabouts(cx) == was || is_new && is_front(self, cx);
        let at = self.add(design, window, cx);
        self.keep_tabs(cx);
        let board = self.boards[at].0.clone();
        board.update(cx, crate::board::Board::catch_up);
        if has_waited {
            if self.front != Some(at) {
                self.turn_to(at, window, cx);
            }
            board.update(cx, |board, cx| board.see(&layers, cx));
            self.say(words, false, cx);
            return;
        }
        let shell = cx.entity().downgrade();
        let offer = Offer::new("Show", move |window, cx| {
            let done = shell.update(cx, |shell, cx| {
                let design = board.read(cx).design().clone();
                shell.show(design, window, cx);
                if let Some(board) = shell.board().cloned() {
                    board.update(cx, |board, cx| board.see(&layers, cx));
                }
            });
            done.ok();
        });
        self.say_with(words, offer, cx);
    }
}

#[cfg(test)]
#[path = "web_tests.rs"]
mod tests;
