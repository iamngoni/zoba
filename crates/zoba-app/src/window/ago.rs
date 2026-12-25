//
//  Zoba
//  ago.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The history in the window, and the ways back from it.

use std::path::{Path as FilePath, PathBuf};

use gpui_kit::{AppContext as _, Context, Window};
use jiff::{Timestamp, tz::TimeZone};
use zoba_engine::{Author, Design, EngineError, Lost, NotMade, Reverted};
use zoba_file::Id;
use zoba_panel::past::Step;

use super::{Shell, files::sentence};
use crate::{
    history::{History, Wish},
    keys::shown,
    ui::floats::Place,
};

/// What went wrong, for people.
fn why(error: &NotMade<Lost>) -> String {
    match error {
        NotMade::Failed(lost) => sentence(&lost.to_string()),
        NotMade::Stopped(stopped) => sentence(&stopped.to_string()),
    }
}

/// How to take back what was just done.
fn undoes() -> String {
    format!("{} undoes that.", shown("cmd-z"))
}

/// What to say of taking back a change.
fn said(done: &Reverted) -> (String, bool) {
    let kept = match done.kept.len() {
        0 => String::new(),
        1 => " One thing stayed, because it was changed since.".to_owned(),
        count => format!(" {count} things stayed, because they were changed since."),
    };
    match (&done.made, kept.is_empty()) {
        (Some(made), _) => (format!("{}.{kept} {}", made.note.what, undoes()), false),
        (None, true) => ("Nothing is left of that to take back.".to_owned(), false),
        (None, false) => (
            "All of that was changed since, so it stays as it is.".to_owned(),
            true,
        ),
    }
}

/// What a copy of an old version is called: the design's name, and when that
/// version was made. A name that is taken gets a number.
fn copy_of(design: &FilePath, step: &Step, number: usize) -> PathBuf {
    let stem = design.file_stem().unwrap_or_default().to_string_lossy();
    let what = step.name.as_ref().map(|name| {
        // A name can have what no file can.
        name.replace(['/', ':'], "-")
    });
    let at = Timestamp::from_second(step.at).unwrap_or_default();
    let at = at.to_zoned_datetime(TimeZone::system());
    let what = what.unwrap_or_else(|| at.strftime("%-d %B %H.%M").to_string());
    let number = match number {
        1 => String::new(),
        _ => format!(" {number}"),
    };
    design.with_file_name(format!("{stem}, {what}{number}.zob"))
}

fn copy(design: &Design, step: &Step, engine: &zoba_engine::Engine) -> Result<Design, String> {
    let mut doc = design
        .version(step.version())
        .map_err(|lost| lost.to_string())?;
    doc.link(design.now().doc.linked().clone().into());
    let path = design.path();
    for number in 1..1_000 {
        match engine.add(&copy_of(&path, step, number), &doc, &Author::User) {
            Err(EngineError::Taken(_)) => {}
            made => return made.map_err(|error| error.to_string()),
        }
    }
    Err("there are too many copies of it already".to_owned())
}

impl Shell {
    /// Shows everything that was done to the design, or closes that. `at` is
    /// the version to look at first.
    pub(super) fn open_history(
        &mut self,
        at: Option<u64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(board) = self.board().cloned() else {
            return;
        };
        board.update(cx, |board, cx| {
            board.with(cx, zoba_hand::Hand::keep_tried);
        });
        let view = cx.new(|cx| History::new(&board, &self.floats, at, window, cx));
        cx.subscribe_in(&view, window, |_, _, wish: &Wish, window, cx| {
            let wish = wish.clone();
            // Once the dialog has gone.
            cx.defer_in(window, move |shell, window, cx| match wish {
                Wish::GoBack(step) => shell.go_back(step, cx),
                Wish::TakeBack(step) => shell.take_back_only(step, cx),
                Wish::Copy(step) => shell.open_copy(step, window, cx),
            });
        })
        .detach();
        self.floats.update(cx, |floats, cx| {
            floats.show("history", Place::Middle, &view, window, cx);
        });
    }

    /// Makes the design as it was after a step.
    fn go_back(&mut self, step: Step, cx: &mut Context<Self>) {
        self.work_on_history(cx, move |design| {
            let done = design.restore(&Author::User, step.version());
            let done = done.map_err(|error| why(&error))?;
            let words = match (&done.made, &step.name) {
                (None, _) => "The design is like that already.".to_owned(),
                (_, Some(name)) => format!("This is “{name}” again. {}", undoes()),
                (_, None) => format!("This is how it was after “{}”. {}", step.what, undoes()),
            };
            Ok((words, false))
        });
    }

    /// Takes back a step, and leaves everything that was done since.
    fn take_back_only(&mut self, step: Step, cx: &mut Context<Self>) {
        self.work_on_history(cx, move |design| {
            let done = design.revert(&Author::User, step.versions.clone());
            done.map(|done| said(&done)).map_err(|error| why(&error))
        });
    }

    /// Reads something from the history and changes the design, beside the
    /// window, and says how it went.
    fn work_on_history(
        &mut self,
        cx: &mut Context<Self>,
        work: impl FnOnce(&Design) -> Result<(String, bool), String> + Send + 'static,
    ) {
        let Some(board) = self.board().cloned() else {
            return;
        };
        let design = board.read(cx).design().clone();
        let before = design.now().doc;
        let done = cx.background_spawn({
            let design = design.clone();
            async move { work(&design) }
        });
        cx.spawn(async move |shell, cx| {
            let done = done.await;
            let told = shell.update(cx, |shell, cx| {
                board.update(cx, |board, cx| {
                    board.catch_up(cx);
                    show_change(board, &before, cx);
                });
                let (words, is_bad) = done.unwrap_or_else(|why| (why, true));
                shell.say(words, is_bad, cx);
            });
            told.ok();
        })
        .detach();
    }

    /// Opens the design as it was after a step, as a file of its own.
    fn open_copy(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        let Some(board) = self.board() else { return };
        let design = board.read(cx).design().clone();
        let engine = self.desk.engine().clone();
        let made = cx.background_spawn(async move { copy(&design, &step, &engine) });
        cx.spawn_in(window, async move |shell, cx| {
            let made = made.await;
            let done = shell.update_in(cx, |shell, window, cx| match made {
                Ok(design) => shell.show(design, window, cx),
                Err(why) => shell.say(sentence(&why), true, cx),
            });
            done.ok();
        })
        .detach();
    }
}

/// Goes where a change can be seen, unless that is in view already.
fn show_change(
    board: &mut crate::board::Board,
    before: &zoba_doc::Document,
    cx: &mut Context<crate::board::Board>,
) {
    let doc = board.doc().clone();
    let delta = zoba_doc::Delta::between(before, &doc);
    let touched = delta.touched(before, &doc);
    let tops: Vec<Id> = touched.tops.union(&touched.moved).copied().collect();
    let there = |top: &&Id| doc.page_of(**top).is_some();
    let here = board.hand().page();
    let mut found = tops.iter().filter(there);
    let own = found
        .clone()
        .find(|top| doc.page_of(**top) == Some(here))
        .or_else(|| found.next());
    let Some(top) = own else { return };
    if let Some(page) = doc.page_of(*top) {
        board.turn_to(page, cx);
    }
    board.with(cx, |hand| hand.bring_into_view(&(*top).into()));
}

#[cfg(test)]
#[path = "ago_tests.rs"]
mod tests;
