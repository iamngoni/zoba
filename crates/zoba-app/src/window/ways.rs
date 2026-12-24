//
//  Zoba
//  ways.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Where the lines of the panels lead: to all variables, a comment, the
//! design behind a library, or the choice of its file.

use std::path::Path;

use gpui_kit::{Context, PathPromptOptions, Window};
use zoba_file::{Name, absolute};
use zoba_panel::inspect::Goes;

use super::{
    Shell,
    files::{Sort, name_of},
};
use crate::variables;

impl Shell {
    /// Goes where something leads.
    pub(super) fn go(&mut self, goes: &Goes, window: &mut Window, cx: &mut Context<Self>) {
        match goes {
            Goes::Variables => self.open_variables(window, cx),
            Goes::Comment(id) => self.read_comment(*id, window, cx),
            Goes::Library(name) => self.open_library(name, window, cx),
            Goes::File(name) => Self::choose_library(name.clone(), window, cx),
            Goes::Change(version) => self.open_history(Some(*version), window, cx),
        }
    }

    /// Opens the table of all variables.
    pub(super) fn open_variables(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(board) = self.board() {
            variables::open(board, &self.floats, window, cx);
        }
    }

    /// Opens the design that a library is, in a tab of its own.
    fn open_library(&mut self, name: &Name, window: &mut Window, cx: &mut Context<Self>) {
        let Some(board) = self.board() else { return };
        let board = board.read(cx);
        let all = board.doc().libraries();
        let file = all.iter().find(|own| own.name == *name);
        let folder = board.folder().unwrap_or_default();
        if let Some(own) = file {
            let path = absolute(&folder, &own.file);
            self.open_design(path, window, cx);
        }
    }

    /// Lets somebody choose the design that a library is, or a new one.
    fn choose_library(name: Option<Name>, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Use".into()),
        });
        cx.spawn_in(window, async move |shell, cx| {
            // Nothing is chosen when somebody changes their mind.
            let Ok(Ok(Some(paths))) = chosen.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let done = shell.update_in(cx, |shell, _, cx| {
                shell.use_library(name.as_ref(), &path, cx);
            });
            done.ok();
        })
        .detach();
    }

    /// Uses the components and variables of another design from now on, under
    /// a name that is there already or a new one.
    fn use_library(&mut self, name: Option<&Name>, path: &Path, cx: &mut Context<Self>) {
        let Some(board) = self.board().cloned() else {
            return;
        };
        if Sort::of(path) != Sort::Zob {
            let words = match Sort::of(path) {
                Sort::Pen => "Import that design first, and then use what comes of it.".to_owned(),
                _ => format!(
                    "{} isn't a design, so nothing in it can be used.",
                    name_of(path)
                ),
            };
            self.say(words, true, cx);
            return;
        }
        let folder = board.read(cx).folder().unwrap_or_default();
        let own = board.read(cx).design().path();
        if *own == *path {
            self.say("That is this design itself.", true, cx);
            return;
        }
        let file = zoba_file::relative(&folder, path);
        board.update(cx, |board, cx| {
            board.with(cx, |hand| match name {
                Some(name) => hand.move_library(name, &file),
                None => hand.use_library(&file),
            })
        });
    }
}

#[cfg(test)]
#[path = "ways_tests.rs"]
mod tests;
