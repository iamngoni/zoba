//
//  Zoba
//  exports.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Files made of a design: where somebody wants them, and what is said of
//! them.

use std::path::{Path as FilePath, PathBuf};

use gpui_kit::{
    AppContext as _, ClipboardItem, Context, Image, ImageFormat, PathPromptOptions, PromptLevel,
    Window,
};
use zoba_export::{CantMake, Kind, Made, To};
use zoba_panel::export::Choice;

use super::{
    Offer, Shell,
    files::{name_of, sentence},
};
use crate::{
    exporter::{self, Exporter, Source, Wish},
    settings,
    ui::floats::Place,
};

/// The name of the box among what floats.
const EXPORT: &str = "export";

/// What came of an export: where to look, and what to say of it.
struct Written {
    first: PathBuf,
    count: usize,
    notes: Vec<String>,
}

impl Written {
    fn words(&self) -> String {
        let mut words = if self.count == 1 {
            format!("Exported {}.", name_of(&self.first))
        } else {
            let folder = self.first.parent().unwrap_or(&self.first);
            format!("Exported {} files to {}.", self.count, name_of(folder))
        };
        match &self.notes[..] {
            [] => {}
            [only] => words = format!("{words} {}", sentence(only)),
            notes => {
                let count = notes.len();
                words = format!("{words} {count} things in it look a little different.");
            }
        }
        words
    }
}

/// Makes the files, and writes them.
fn write(source: &Source, choice: &Choice, to: To) -> Result<Written, String> {
    let done = source.make(choice, to).map_err(|why| why.to_string())?;
    for files in [&done.files, &done.extras] {
        zoba_export::write(files).map_err(|why| why.to_string())?;
    }
    let first = done.files.first().map(|file| file.path.clone());
    Ok(Written {
        first: first.unwrap_or_default(),
        count: done.files.len(),
        notes: done.notes,
    })
}

/// A file as something to paste.
fn item_of(file: Made, kind: Kind) -> ClipboardItem {
    let format = match kind {
        Kind::Png => ImageFormat::Png,
        Kind::Jpeg => ImageFormat::Jpeg,
        Kind::Webp => ImageFormat::Webp,
        _ => {
            let text = String::from_utf8_lossy(&file.data).into_owned();
            return ClipboardItem::new_string(text);
        }
    };
    ClipboardItem::new_image(&Image::from_bytes(format, file.data))
}

impl Shell {
    /// Opens the box with everything that can be made of a design, or closes
    /// it.
    pub(super) fn open_export(
        &mut self,
        place: Place,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(board) = self.board().cloned() else {
            return;
        };
        board.update(cx, |board, cx| {
            board.with(cx, zoba_hand::Hand::keep_tried);
        });
        let view = cx.new(|cx| Exporter::new(&board, window, cx));
        cx.subscribe_in(&view, window, |shell, view, wish: &Wish, window, cx| {
            let (source, choice) = view.read(cx).order();
            match wish {
                Wish::Save => shell.export(source, choice, window, cx),
                Wish::Copy => Self::copy_export(source, choice, cx),
            }
        })
        .detach();
        self.floats.update(cx, |floats, cx| {
            floats.show(EXPORT, place, &view, window, cx);
        });
        cx.notify();
    }

    /// Exports layers the way it was done the last time, without that box.
    pub(super) fn export_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(board) = self.board() {
            let source = Source::of(board.read(cx));
            let choice = exporter::last(&source.things, true, cx);
            self.export(source, choice, window, cx);
        }
    }

    /// Where somebody exported to the last time, or else beside the design.
    fn exports(&self, cx: &Context<Self>) -> PathBuf {
        let last = settings::of(cx).exports.filter(|folder| folder.is_dir());
        let beside = || self.board().and_then(|board| board.read(cx).folder());
        last.or_else(beside).unwrap_or_else(|| "/".into())
    }

    /// Asks where the files should go, and makes them.
    fn export(
        &mut self,
        source: Source,
        choice: Choice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let names = match source.names(&choice) {
            Ok(names) => names,
            Err(why) => return self.say(sentence(&why.to_string()), true, cx),
        };
        let [only] = &names[..] else {
            return Self::export_into(source, choice, names, window, cx);
        };
        let chosen = cx.prompt_for_new_path(&self.exports(cx), Some(&name_of(only)));
        let ending = only.extension().unwrap_or_default().to_owned();
        cx.spawn_in(window, async move |shell, cx| {
            // Nothing is chosen when somebody changes their mind.
            let Ok(Ok(Some(mut to))) = chosen.await else {
                return;
            };
            let kind = choice.kind();
            let fits = |own: &std::ffi::OsStr| kind.takes_ending(&own.to_string_lossy());
            if !to.extension().is_some_and(fits) {
                to.add_extension(ending);
            }
            let done = shell.update(cx, |shell, cx| {
                shell.make_files(source, choice, To::File(to), cx);
            });
            // The window may be gone by now.
            done.ok();
        })
        .detach();
    }

    /// The same for several files, which go in a folder.
    fn export_into(
        source: Source,
        choice: Choice,
        names: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Export".into()),
        });
        cx.spawn_in(window, async move |shell, cx| {
            let Ok(Ok(Some(folders))) = chosen.await else {
                return;
            };
            let Some(folder) = folders.into_iter().next() else {
                return;
            };
            let there = names.iter().filter(|name| folder.join(name).exists());
            let there = there.count();
            if there > 0 {
                let asked = cx.update(|window, cx| {
                    window.prompt(
                        PromptLevel::Warning,
                        &already(there, &folder),
                        None,
                        &ANSWERS,
                        cx,
                    )
                });
                let Ok(asked) = asked else { return };
                if asked.await != Ok(0) {
                    return;
                }
            }
            let done = shell.update(cx, |shell, cx| {
                shell.make_files(source, choice, To::Folder(folder), cx);
            });
            done.ok();
        })
        .detach();
    }

    /// Makes the files beside the window, and says what came of it.
    fn make_files(&mut self, source: Source, choice: Choice, to: To, cx: &mut Context<Self>) {
        let folder = to.folder().to_owned();
        settings::change(cx, |own| own.exports = Some(folder));
        self.say_until("Exporting…", cx);
        let written = cx.background_spawn(async move { write(&source, &choice, to) });
        cx.spawn(async move |shell, cx| {
            let written = written.await;
            let done = shell.update(cx, |shell, cx| match written {
                Ok(written) => {
                    let title = if written.count == 1 {
                        "Show it"
                    } else {
                        "Show them"
                    };
                    let offer = Offer::new(title, {
                        let first = written.first.clone();
                        move |_, cx| cx.reveal_path(&first)
                    });
                    shell.say_with(written.words(), offer, cx);
                }
                Err(why) => shell.say(sentence(&why), true, cx),
            });
            done.ok();
        })
        .detach();
    }

    /// Copies what is selected as words that a program can read.
    pub(super) fn copy_code(
        &self,
        title: &'static str,
        make: fn(&Source) -> Result<String, CantMake>,
        cx: &mut Context<Self>,
    ) {
        let Some(board) = self.board() else { return };
        let board = board.read(cx);
        if board.hand().picked().is_empty() {
            return;
        }
        let source = Source::of(board);
        let made = cx.background_spawn(async move { make(&source) });
        cx.spawn(async move |shell, cx| {
            let made = made.await;
            let done = shell.update(cx, |shell, cx| match made {
                Ok(text) => {
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                    shell.say(format!("Copied as {title}."), false, cx);
                }
                Err(why) => shell.say(sentence(&why.to_string()), true, cx),
            });
            // The window may be gone by now.
            done.ok();
        })
        .detach();
    }

    /// Makes the only file there is, and puts it on the clipboard.
    fn copy_export(source: Source, choice: Choice, cx: &mut Context<Self>) {
        let kind = choice.kind();
        let made = cx.background_spawn(async move {
            let done = source.make(&choice, To::Folder(PathBuf::new()));
            // With several sizes, the biggest is the best.
            done.map(|done| done.files.into_iter().next_back())
        });
        cx.spawn(async move |shell, cx| {
            let made = made.await;
            let done = shell.update(cx, |shell, cx| match made {
                Ok(file) => {
                    if let Some(file) = file {
                        cx.write_to_clipboard(item_of(file, kind));
                    }
                    shell.say(format!("Copied as {}.", kind.title()), false, cx);
                }
                Err(why) => shell.say(sentence(&why.to_string()), true, cx),
            });
            done.ok();
        })
        .detach();
    }
}

/// What can be answered when files are there already.
const ANSWERS: [&str; 2] = ["Replace", "Cancel"];

/// Asks about files that are there already.
fn already(count: usize, folder: &FilePath) -> String {
    let folder = name_of(folder);
    if count == 1 {
        return format!("One of these files is in {folder} already. Replace it?");
    }
    format!("{count} of these files are in {folder} already. Replace them?")
}

#[cfg(test)]
#[path = "exports_tests.rs"]
mod tests;
