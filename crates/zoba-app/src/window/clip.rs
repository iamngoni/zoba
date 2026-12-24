//
//  Zoba
//  clip.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What goes to the clipboard and comes from it, and pictures from files.

use std::{
    path::{Path as FilePath, PathBuf},
    sync::Arc,
};

use gpui_kit::{
    AppContext as _, ClipboardEntry, ClipboardItem, Context, ExternalPaths, Image, ImageFormat,
    Window,
};
use zoba_draw::{Format, Look as Drawing, encode};
use zoba_file::Path;
use zoba_hand::{Copied, Hand, Ready, Spot, name_of as name_of_layer};
use zoba_image::CantTake;
use zoba_mcp::Desk;
use zoba_view::{Behind, Subject, View, Wish};

use super::{
    Shell,
    files::{Sort, sentence},
};
use crate::{board::Board, picture::read};

/// The most pixels the longest side of a copied picture has.
const MOST: u32 = 8_000;

/// A drawing of more layers than this stays a picture.
const MOST_LAYERS: usize = 4_000;

/// A picture that somebody gives, before it has been looked at.
enum Given {
    File(PathBuf),
    /// Its bytes, without a name of their own.
    Bytes(Vec<u8>),
}

impl Given {
    /// Reads it, and makes something of it that a design can have.
    fn read(self, desk: &Desk, most: f64) -> Result<Ready, String> {
        let wrong = |error: &dyn std::fmt::Display| format!("the picture can't be used: {error}");
        let (name, bytes) = match self {
            Self::Bytes(bytes) => {
                let bytes = zoba_image::take_in(bytes).map_err(|error| wrong(&error))?;
                (None, bytes)
            }
            Self::File(path) => {
                let (name, bytes) = read(&path)?;
                (Some(name), bytes)
            }
        };
        let start = String::from_utf8_lossy(&bytes[..bytes.len().min(1_000)]);
        if start.contains("<svg") {
            let drawing = drawing(desk, name.as_deref(), &bytes, most);
            if let Some(ready) = drawing.map_err(|error| wrong(&error))? {
                return Ok(ready);
            }
        }
        let name = name.unwrap_or_else(|| "Picture".to_owned());
        Ready::picture(&name, bytes, most).map_err(|error| wrong(&error))
    }
}

/// An SVG as layers, unless there are too many. It is at most so large.
fn drawing(
    desk: &Desk,
    name: Option<&str>,
    svg: &[u8],
    most: f64,
) -> Result<Option<Ready>, CantTake> {
    let mut own = desk.drawing(svg, None)?;
    if own.count() > MOST_LAYERS {
        return Ok(None);
    }
    if own.width.max(own.height) > most {
        own = desk.drawing(svg, Some((most, most)))?;
    }
    let name = own.title.as_deref().or(name).unwrap_or("Drawing");
    let size = (own.width, own.height);
    Ok(Some(Ready::drawing(
        name,
        own.framed(name),
        size,
        own.assets,
    )))
}

/// Whether words are a drawing.
fn is_drawing(words: &str) -> bool {
    let words = words.trim();
    let is_svg = words.starts_with("<svg") || words.starts_with("<?xml") && words.contains("<svg");
    is_svg && words.ends_with("</svg>")
}

/// What is copied, as every program understands it, and as Zoba does.
fn item_of(copied: Copied) -> ClipboardItem {
    match copied.design {
        Some(design) => ClipboardItem::new_string_with_metadata(copied.words, design),
        None => ClipboardItem::new_string(copied.words),
    }
}

impl Shell {
    /// Takes what is selected to the clipboard, and out of the design when it
    /// is cut.
    pub(super) fn copy(&self, is_cut: bool, cx: &mut Context<Self>) {
        let Some(board) = self.board().cloned() else {
            return;
        };
        let copied = board.update(cx, |board, cx| {
            let folder = board.folder();
            if is_cut {
                board.with(cx, |hand| hand.cut(folder.as_deref()))
            } else {
                board.look(|hand| hand.copy(folder.as_deref()))
            }
        });
        if let Some(copied) = copied {
            cx.write_to_clipboard(item_of(copied));
        }
    }

    /// Puts what is on the clipboard in the design.
    pub(super) fn paste(&mut self, spot: Spot, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(board), Some(item)) = (self.board().cloned(), cx.read_from_clipboard()) else {
            return;
        };
        let words = item.text();
        if board.read(cx).hand().is_typing() {
            if let Some(words) = words {
                board.update(cx, |board, cx| board.with(cx, |hand| hand.write(&words)));
            }
            return;
        }
        let design = item.metadata().cloned();
        let is_done = design.is_some_and(|design| {
            board.update(cx, |board, cx| {
                let folder = board.folder();
                board.with(cx, |hand| hand.paste(&design, spot, folder.as_deref()))
            })
        });
        if is_done {
            return;
        }
        for entry in item.into_entries() {
            match entry {
                ClipboardEntry::Image(image) => {
                    return self.put_in(vec![Given::Bytes(image.bytes)], spot, window, cx);
                }
                ClipboardEntry::ExternalPaths(paths) => {
                    return self.take_in(paths.paths().to_vec(), spot, window, cx);
                }
                ClipboardEntry::String(_) => {}
            }
        }
        let Some(words) = words else { return };
        if is_drawing(&words) {
            self.put_in(vec![Given::Bytes(words.into_bytes())], spot, window, cx);
        } else {
            board.update(cx, |board, cx| {
                board.with(cx, |hand| hand.put_words(&words, spot));
            });
        }
    }

    /// Files were dropped on the window.
    pub(super) fn dropped(
        &mut self,
        paths: &ExternalPaths,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let spot = self.spot_at_mouse(window, cx).unwrap_or(Spot::Usual);
        self.take_in(paths.paths().to_vec(), spot, window, cx);
    }

    /// Opens the designs among some files, and puts the pictures on the page.
    fn take_in(
        &mut self,
        paths: Vec<PathBuf>,
        spot: Spot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_picture = |path: &PathBuf| Sort::of(path) == Sort::Picture;
        let (pictures, others): (Vec<_>, Vec<_>) = paths.into_iter().partition(is_picture);
        if !pictures.is_empty() {
            self.place_pictures(pictures, spot, window, cx);
        }
        self.open(others, window, cx);
    }

    /// Puts pictures from files on the page.
    pub(super) fn place_pictures(
        &mut self,
        paths: Vec<PathBuf>,
        spot: Spot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.board().is_none() {
            // They have to be somewhere.
            self.new_design(window, cx);
        }
        let all = paths.into_iter().map(Given::File).collect();
        self.put_in(all, spot, window, cx);
    }

    /// Reading them takes a moment, which doesn't hold up the window.
    fn put_in(&self, all: Vec<Given>, spot: Spot, window: &mut Window, cx: &mut Context<Self>) {
        let Some(board) = self.board().cloned() else {
            return;
        };
        let seen = board.read(cx).seen();
        // As large as it is, unless that is more than one can see.
        let most = (seen.w.max(seen.h) * 0.8).round().max(64.0);
        let desk = self.desk.clone();
        let read = cx.background_spawn(async move {
            all.into_iter()
                .map(|own| own.read(&desk, most))
                .collect::<Vec<_>>()
        });
        cx.spawn_in(window, async move |shell, cx| {
            let read = read.await;
            let done = shell.update_in(cx, |shell, _, cx| {
                let (ready, wrong): (Vec<_>, Vec<_>) = read.into_iter().partition(Result::is_ok);
                let ready: Vec<Ready> = ready.into_iter().filter_map(Result::ok).collect();
                board.update(cx, |board, cx| {
                    board.with(cx, |hand| hand.put_pictures(&ready, spot));
                });
                if let Some(why) = wrong.into_iter().find_map(Result::err) {
                    shell.say(sentence(&why), true, cx);
                }
            });
            // The window may be gone by now.
            done.ok();
        })
        .detach();
    }

    /// Remembers what the selected layer looks like.
    pub(super) fn copy_look(&mut self, cx: &mut Context<Self>) {
        let look = self.board().and_then(|board| board.read(cx).hand().look());
        if look.is_some() {
            self.look = look;
        }
    }

    /// Has everything that is selected look like that.
    pub(super) fn paste_look(&self, cx: &mut Context<Self>) {
        let (Some(board), Some(look)) = (self.board().cloned(), self.look.clone()) else {
            return;
        };
        board.update(cx, |board, cx| board.with(cx, |hand| hand.wear(&look)));
    }

    /// Copies a picture of what is selected, or of the page.
    pub(super) fn copy_picture(&mut self, cx: &mut Context<Self>) {
        let Some(board) = self.board().cloned() else {
            return;
        };
        let (view, subject, folder) = {
            let board = board.read(cx);
            (
                Arc::clone(board.hand().view()),
                subject(board.hand()),
                board.folder(),
            )
        };
        let taken = cx.background_spawn(async move { picture(&view, &subject, folder.as_deref()) });
        cx.spawn(async move |shell, cx| {
            let taken = taken.await;
            let done = shell.update(cx, |shell, cx| match taken {
                Ok((png, (w, h))) => {
                    let image = Image::from_bytes(ImageFormat::Png, png);
                    cx.write_to_clipboard(ClipboardItem::new_image(&image));
                    shell.say(format!("Copied a picture of {w} × {h} pixels."), false, cx);
                }
                Err(why) => shell.say(sentence(&why), true, cx),
            });
            done.ok();
        })
        .detach();
    }

    /// Copies where the selected layers are, in words that an agent can use.
    pub(super) fn copy_reference(&mut self, cx: &mut Context<Self>) {
        let Some(board) = self.board().cloned() else {
            return;
        };
        let words = reference(board.read(cx));
        cx.write_to_clipboard(ClipboardItem::new_string(words));
        self.say("Copied. Paste it to an agent.", false, cx);
    }
}

/// What a picture is taken of: the selected layers, or else the page.
fn subject(hand: &Hand) -> Subject {
    let picked = hand.picked();
    if picked.is_empty() {
        Subject::Page(hand.page())
    } else {
        Subject::Alone(picked.to_vec())
    }
}

/// A picture as a file, and how large it is.
fn picture(
    view: &View,
    subject: &Subject,
    folder: Option<&FilePath>,
) -> Result<(Vec<u8>, (i32, i32)), String> {
    let wish = Wish {
        scale: Some(2.0),
        most: MOST,
        behind: if matches!(subject, Subject::Page(_)) {
            Behind::Page
        } else {
            Behind::Nothing
        },
        margin: 0.0,
        with_shadows: true,
    };
    let look = Drawing {
        folder,
        ..Drawing::default()
    };
    let taken = view
        .picture(subject, &wish, &look)
        .map_err(|error| error.to_string())?;
    let png = encode(&taken.image, Format::Png).map_err(|error| error.to_string())?;
    Ok((png, (taken.image.width(), taken.image.height())))
}

/// Which layers are selected in which file.
fn reference(board: &Board) -> String {
    let (doc, hand) = (board.doc(), board.hand());
    let file = board.design().path();
    let file = file.display();
    let page = doc.page(hand.page()).map(|page| page.name.to_string());
    let page = page.unwrap_or_default();
    let line = |path: &Path| {
        // A part of a use is in that.
        let own = doc.layer(path.first()).filter(|_| path.as_id().is_none());
        let above = own.into_iter().chain(doc.above(path.first()));
        let mut above: Vec<String> = above.map(|layer| name_of_layer(doc, layer)).collect();
        above.reverse();
        let into = if above.is_empty() {
            String::new()
        } else {
            format!(", in {}", above.join(" / "))
        };
        format!("- {}{into}", doc.called(path))
    };
    let picked = hand.picked();
    if picked.is_empty() {
        let id = hand.page();
        return format!("The page {page} (ID {id}) of {file}");
    }
    let layers: Vec<String> = picked.iter().map(line).collect();
    format!("On the page {page} of {file}:\n{}", layers.join("\n"))
}

#[cfg(test)]
#[path = "clip_tests.rs"]
mod tests;
