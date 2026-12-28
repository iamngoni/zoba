//
//  Zoba
//  cards.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What the window does with the designs on the start screen, whether they are
//! open or not.

use std::path::{Path as FilePath, PathBuf};

use gpui_kit::{
    AppContext as _, AsyncApp, ClipboardItem, Context, Entity, SharedString, WeakEntity, Window,
};
use zoba_engine::{EngineError, Thrown};

use super::{
    Offer, Shell,
    files::{name_of, sentence},
};
use crate::{
    covers,
    home::{Home, Wish},
    keys::TRASH,
};

/// Something that went from the start screen, and can come back.
#[derive(Clone, Debug)]
pub(super) enum Gone {
    /// A file that was thrown away.
    Thrown(Thrown),
    /// A design that somebody only didn't want to see there any more.
    LeftOut(PathBuf),
}

/// Why something wasn't done with a file, in as few words as it takes. Whoever
/// reads this has just seen which file it is.
fn why(error: &EngineError) -> String {
    match error {
        EngineError::Taken(there) => format!("there is another {} already", name_of(there)),
        EngineError::Missing(_) => "its file isn't there any more".to_owned(),
        EngineError::Disk(_, error) => error.to_string(),
        EngineError::Unsaved(_, trouble) => trouble.to_string(),
        other => other.to_string(),
    }
}

impl Shell {
    /// Somebody wants something of a design on the start screen.
    pub(super) fn home_wish(
        &mut self,
        _: &Entity<Home>,
        wish: &Wish,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match wish.clone() {
            Wish::Open(path) => self.open_design(path, window, cx),
            Wish::Rename(path, name) => self.rename_file(path, name, cx),
            Wish::Copy(path) => self.copy_file(path, cx),
            Wish::Show(path) => cx.reveal_path(&path),
            Wish::CopyPath(path) => {
                let words = path.to_string_lossy().into_owned();
                cx.write_to_clipboard(ClipboardItem::new_string(words));
                self.say(format!("Copied the path of {}.", name_of(&path)), false, cx);
            }
            Wish::LeaveOut(path) => self.leave_out(&path, cx),
            Wish::Throw(path) => self.throw_away(path, window, cx),
            Wish::Leave => self.go_home(window, cx),
        }
    }

    /// Does something with files that may take a moment, and says then what
    /// came of it.
    fn file<T: Send + 'static>(
        work: impl FnOnce() -> T + Send + 'static,
        then: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let done = cx.background_spawn(async move { work() });
        cx.spawn(async move |shell: WeakEntity<Self>, cx: &mut AsyncApp| {
            let done = done.await;
            let told = shell.update(cx, |shell, cx| {
                then(shell, done, cx);
                shell.look_home(cx);
            });
            // The window may be gone by now.
            told.ok();
        })
        .detach();
    }

    /// Which tab has the design in a file.
    fn tab_of(&self, path: &FilePath, cx: &Context<Self>) -> Option<usize> {
        let is_it = |(board, _): &super::Tab| board.read(cx).design().path() == path;
        self.boards.iter().position(is_it)
    }

    /// What somebody only tries in a tab becomes a part of the design.
    fn keep_tried(&self, path: &FilePath, cx: &mut Context<Self>) {
        if let Some(at) = self.tab_of(path, cx) {
            self.boards[at].0.update(cx, |board, cx| {
                board.with(cx, zoba_hand::Hand::keep_tried);
            });
        }
    }

    fn rename_file(&self, path: PathBuf, name: SharedString, cx: &mut Context<Self>) {
        self.keep_tried(&path, cx);
        let (engine, from) = (self.desk.engine().clone(), path.clone());
        let work = move || {
            let to = engine.rename(&from, &name)?;
            // Without one, the start screen shows an icon.
            let _ = covers::follow(&covers::folder(engine.places()), &from, &to);
            Ok(to)
        };
        Self::file(
            work,
            move |shell, renamed: Result<PathBuf, EngineError>, cx| match renamed {
                Ok(to) => shell.home.update(cx, |home, cx| {
                    home.renamed(&path, &to, cx);
                }),
                Err(error) => {
                    let words = format!("{} keeps its name: {}.", name_of(&path), why(&error));
                    shell.say(words, true, cx);
                }
            },
            cx,
        );
    }

    fn copy_file(&self, path: PathBuf, cx: &mut Context<Self>) {
        self.keep_tried(&path, cx);
        let (engine, from) = (self.desk.engine().clone(), path.clone());
        let work = move || {
            let to = engine.duplicate(&from)?;
            let _ = covers::copy(&covers::folder(engine.places()), &from, &to);
            Ok(to)
        };
        Self::file(
            work,
            move |shell, copied: Result<PathBuf, EngineError>, cx| match copied {
                Ok(to) => {
                    let words = format!("Copied to {}.", name_of(&to));
                    let own = cx.entity();
                    let open = Offer::new("Open", move |window, cx| {
                        own.update(cx, |shell, cx| shell.open_design(to.clone(), window, cx));
                    });
                    shell.say_with(words, open, cx);
                }
                Err(error) => {
                    let words = format!("{} wasn't copied: {}.", name_of(&path), why(&error));
                    shell.say(words, true, cx);
                }
            },
            cx,
        );
    }

    fn leave_out(&mut self, path: &FilePath, cx: &mut Context<Self>) {
        self.home.update(cx, |home, cx| home.take_away(path, cx));
        if let Err(error) = self.desk.engine().leave_out(path) {
            self.say(sentence(&error.to_string()), true, cx);
        } else {
            self.gone.push(Gone::LeftOut(path.to_owned()));
            let words = format!(
                "{} is off this list. The file is still where it was.",
                name_of(path)
            );
            self.say_gone(words, cx);
        }
        self.look_home(cx);
    }

    fn throw_away(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        // It says itself why it stays open.
        if let Some(at) = self.tab_of(&path, cx)
            && !self.close_tab(at, window, cx)
        {
            return;
        }
        self.home.update(cx, |home, cx| home.take_away(&path, cx));
        let (engine, from) = (self.desk.engine().clone(), path.clone());
        Self::file(
            move || engine.throw_away(&from),
            move |shell, thrown, cx| match thrown {
                Ok(thrown) => {
                    shell.gone.push(Gone::Thrown(thrown));
                    shell.say_gone(format!("{} is in {TRASH}.", name_of(&path)), cx);
                }
                Err(error) => {
                    let words = format!("{} stays: {}.", name_of(&path), why(&error));
                    shell.say(words, true, cx);
                }
            },
            cx,
        );
    }

    /// Says that something went, and offers to bring it back.
    fn say_gone(&mut self, words: String, cx: &mut Context<Self>) {
        let own = cx.entity();
        let undo = Offer::new("Undo", move |_, cx| {
            own.update(cx, Self::bring_back);
        });
        self.say_with(words, undo, cx);
    }

    /// Brings back what went from the start screen last.
    pub(super) fn bring_back(&mut self, cx: &mut Context<Self>) {
        let Some(gone) = self.gone.pop() else { return };
        self.hush(cx);
        let engine = self.desk.engine().clone();
        let (path, again) = match &gone {
            Gone::Thrown(thrown) => (thrown.path.clone(), gone.clone()),
            Gone::LeftOut(path) => (path.clone(), gone.clone()),
        };
        let work = move || match gone {
            Gone::Thrown(thrown) => engine.put_back(&thrown),
            Gone::LeftOut(path) => engine.take_back_in(&path),
        };
        Self::file(
            work,
            move |shell, done, cx| {
                let name = name_of(&path);
                match done {
                    Ok(()) => shell.say(format!("{name} is back."), false, cx),
                    Err(EngineError::Missing(_)) => {
                        shell.say(format!("{name} isn't in {TRASH} any more."), true, cx);
                    }
                    Err(error) => {
                        // It can be tried again, after that is out of the way.
                        shell.gone.push(again);
                        let words = format!("{name} can't come back: {}.", why(&error));
                        shell.say(words, true, cx);
                    }
                }
            },
            cx,
        );
    }
}

#[cfg(test)]
#[path = "cards_tests.rs"]
mod tests;
