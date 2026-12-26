//
//  Zoba
//  files.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Opening, making, bringing in and renaming designs.

use std::path::{Path as FilePath, PathBuf};

use gpui_kit::{AppContext as _, Context, PathPromptOptions, Window};
use zoba_engine::{Author, Design, EngineError};
use zoba_hand::Spot;
use zoba_mcp::{CantBring, Desk};

use super::Shell;
use crate::{
    importer::{Choice, Order},
    settings,
};

/// What the names of files with pictures end in.
const PICTURES: [&str; 13] = [
    "png", "jpg", "jpeg", "webp", "gif", "svg", "heic", "heif", "avif", "tif", "tiff", "bmp", "psd",
];

/// What a file is, by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sort {
    /// A design.
    Zob,
    /// A design of Pen's.
    Pen,
    /// A web page.
    Page,
    Picture,
    Other,
}

impl Sort {
    pub fn of(path: &FilePath) -> Self {
        let ending = path.extension().unwrap_or_default().to_string_lossy();
        match &*ending.to_lowercase() {
            "zob" => Self::Zob,
            "pen" => Self::Pen,
            "html" | "htm" | "xhtml" => Self::Page,
            own if PICTURES.contains(&own) => Self::Picture,
            _ => Self::Other,
        }
    }
}

/// The name of a file, for people.
pub(crate) fn name_of(path: &FilePath) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

/// Something that went wrong, as a sentence of its own.
pub(crate) fn sentence(words: &str) -> String {
    let mut letters = words.trim_end_matches('.').chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    let mut own: String = first.chain(letters).collect();
    own.push('.');
    own
}

/// Makes an empty design in the user's own folder for them, with this name or
/// one like it.
///
/// # Errors
///
/// Says why nothing can be there.
pub(super) fn make(desk: &Desk, name: &str) -> Result<Design, EngineError> {
    let engine = desk.engine();
    let folder = &engine.places().designs;
    let mut number = 1;
    loop {
        let own = match number {
            1 => folder.join(format!("{name}.zob")),
            _ => folder.join(format!("{name} {number}.zob")),
        };
        match engine.create(&own, None, &Author::User) {
            Err(EngineError::Taken(_)) if number < 1_000 => number += 1,
            made => return made,
        }
    }
}

impl Shell {
    /// Opens files that somebody chose, dropped, or opened with Zoba.
    pub fn open(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        let mut pictures = Vec::new();
        for path in paths {
            match Sort::of(&path) {
                Sort::Zob => self.open_design(path, window, cx),
                Sort::Pen => self.bring_in(path, window, cx),
                Sort::Page => {
                    let order = Order {
                        from: path.to_string_lossy().into_owned(),
                        choice: Choice::last(cx),
                    };
                    self.import_page(&order, window, cx);
                }
                Sort::Picture => pictures.push(path),
                Sort::Other => {
                    let words = format!("Zoba can't open {}.", name_of(&path));
                    self.say(words, true, cx);
                }
            }
        }
        if !pictures.is_empty() {
            self.place_pictures(pictures, Spot::Usual, window, cx);
        }
    }

    /// Opens a design in a tab. A big one takes a moment to read, which
    /// doesn't hold up the window.
    pub fn open_design(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let engine = self.desk.engine().clone();
        let opened = cx.background_spawn(async move { engine.open(&path, &Author::User) });
        cx.spawn_in(window, async move |shell, cx| {
            let opened = opened.await;
            let done = shell.update_in(cx, |shell, window, cx| {
                shell.opened(opened, window, cx);
            });
            // The window may be gone by now.
            done.ok();
        })
        .detach();
    }

    fn opened(
        &mut self,
        opened: Result<Design, EngineError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match opened {
            Ok(design) => {
                cx.add_recent_document(&design.path());
                self.show(design, window, cx);
            }
            Err(error) => self.say(sentence(&error.to_string()), true, cx),
        }
    }

    /// Makes a design out of one of Pen's, and opens that.
    fn bring_in(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.say(format!("Importing {}…", name_of(&path)), false, cx);
        let desk = self.desk.clone();
        let from = path.clone();
        let brought = cx.background_spawn(async move { desk.bring_in(&from, None, &Author::User) });
        cx.spawn_in(window, async move |shell, cx| {
            let brought = brought.await;
            let done = shell.update_in(cx, |shell, window, cx| match brought {
                Ok(brought) => {
                    let count = brought.report.notes.len();
                    let words = match count {
                        0 => "Everything came in as it was.".to_owned(),
                        1 => "It's in, and one thing looks a little different.".to_owned(),
                        _ => format!("It's in, and {count} things look a little different."),
                    };
                    shell.opened(Ok(brought.design), window, cx);
                    shell.say(words, false, cx);
                }
                Err(CantBring::Engine(EngineError::Taken(there))) => {
                    let words = format!(
                        "{} was imported before, so that is open. To import it again, rename that file first.",
                        name_of(&path)
                    );
                    shell.open_design(there, window, cx);
                    shell.say(words, false, cx);
                }
                Err(error) => shell.say(sentence(&error.to_string()), true, cx),
            });
            done.ok();
        })
        .detach();
    }

    /// Makes an empty design in the user's own folder for them.
    pub fn new_design(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let made = make(&self.desk, "Untitled");
        self.opened(made, window, cx);
    }

    /// Lets somebody choose files, and opens them.
    pub fn choose_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        Self::choose("Open", window, cx, Self::open);
    }

    /// The same for pictures, which go on the page.
    pub fn choose_pictures(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        Self::choose("Place", window, cx, |shell, paths, window, cx| {
            shell.place_pictures(paths, Spot::Usual, window, cx);
        });
    }

    fn choose(
        what: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: fn(&mut Self, Vec<PathBuf>, &mut Window, &mut Context<Self>),
    ) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(what.into()),
        });
        cx.spawn_in(window, async move |shell, cx| {
            // Nothing is chosen when somebody changes their mind.
            if let Ok(Ok(Some(paths))) = chosen.await {
                let done = shell.update_in(cx, |shell, window, cx| then(shell, paths, window, cx));
                done.ok();
            }
        })
        .detach();
    }

    /// Asks where the design should be and what it should be called.
    pub fn move_design(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_where(window, cx, |shell, to, _, cx| shell.moved_to(to, cx));
    }

    /// The same for a copy, which is open from then on.
    pub fn copy_design(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_where(window, cx, |shell, to, window, cx| {
            let Some(board) = shell.board() else { return };
            let doc = board.read(cx).design().now().doc;
            let made = shell.desk.engine().add(&to, &doc, &Author::User);
            shell.opened(made, window, cx);
        });
    }

    fn ask_where(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: fn(&mut Self, PathBuf, &mut Window, &mut Context<Self>),
    ) {
        let Some(board) = self.board() else { return };
        let path = board.read(cx).design().path();
        let folder = path.parent().unwrap_or(FilePath::new("/"));
        let chosen = cx.prompt_for_new_path(folder, Some(&name_of(&path)));
        cx.spawn_in(window, async move |shell, cx| {
            if let Ok(Ok(Some(mut to))) = chosen.await {
                if Sort::of(&to) != Sort::Zob {
                    to.add_extension("zob");
                }
                let done = shell.update_in(cx, |shell, window, cx| then(shell, to, window, cx));
                done.ok();
            }
        })
        .detach();
    }

    /// Moves the file of the design in front.
    fn moved_to(&mut self, to: PathBuf, cx: &mut Context<Self>) {
        let Some(board) = self.board().cloned() else {
            return;
        };
        let design = board.read(cx).design().clone();
        if design.path() == to {
            return;
        }
        let others = self.desk.engine().designs();
        if others.iter().any(|own| own.path() == to) {
            let words = format!("{} is open, so nothing can take its place.", name_of(&to));
            self.say(words, true, cx);
            return;
        }
        board.update(cx, |board, cx| {
            board.with(cx, zoba_hand::Hand::keep_tried);
        });
        let moved = cx.background_spawn(async move { design.move_to(&to) });
        cx.spawn(async move |shell, cx| {
            let moved = moved.await;
            let done = shell.update(cx, |shell, cx| {
                match moved {
                    Ok(()) => shell.keep_tabs(cx),
                    Err(trouble) => shell.say(format!("This wasn't moved: {trouble}."), true, cx),
                }
                cx.notify();
            });
            done.ok();
        })
        .detach();
    }

    /// Remembers which designs are open, for the next time.
    pub(super) fn keep_tabs(&self, cx: &mut Context<Self>) {
        let open: Vec<PathBuf> = self
            .boards
            .iter()
            .map(|(board, _)| board.read(cx).design().path())
            .collect();
        let front = self.front.or_else(|| self.left()).unwrap_or_default();
        let is_home = self.front.is_none();
        settings::change(cx, |own| {
            own.open = open;
            own.front = front;
            own.is_home = is_home;
        });
    }

    /// Opens what was open the last time, and then these files.
    pub fn open_again(&mut self, files: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        let kept = settings::of(cx);
        let there: Vec<PathBuf> = kept.open.into_iter().filter(|own| own.is_file()).collect();
        if there.is_empty() {
            self.open(files, window, cx);
            return;
        }
        let engine = self.desk.engine().clone();
        let opened = cx.background_spawn(async move {
            let open = |path: &PathBuf| engine.open(path, &Author::User);
            there.iter().map(open).collect::<Vec<_>>()
        });
        cx.spawn_in(window, async move |shell, cx| {
            let opened = opened.await;
            let done = shell.update_in(cx, |shell, window, cx| {
                for own in opened {
                    shell.opened(own, window, cx);
                }
                if kept.front < shell.boards.len() {
                    shell.turn_to(kept.front, window, cx);
                }
                if kept.is_home {
                    shell.turn_home(window, cx);
                }
                shell.open(files, window, cx);
            });
            done.ok();
        })
        .detach();
    }
}

/// What the Mac tells of files that are opened with Zoba, as paths.
#[must_use]
pub fn paths_of(urls: &[String]) -> Vec<PathBuf> {
    let own = urls.iter().filter_map(|url| url.strip_prefix("file://"));
    own.map(|path| PathBuf::from(plain(path))).collect()
}

/// What an address says, without the `%20`s.
fn plain(text: &str) -> String {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let [first, after @ ..] = rest {
        let code = after
            .get(..2)
            .filter(|_| *first == b'%')
            .and_then(|own| u8::from_str_radix(str::from_utf8(own).ok()?, 16).ok());
        if let Some(code) = code {
            bytes.push(code);
            rest = &after[2..];
        } else {
            bytes.push(*first);
            rest = after;
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
#[path = "files_tests.rs"]
mod tests;
