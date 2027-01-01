//
//  Zoba
//  source.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A design at the moment somebody exports it, and what comes of that: the
//! files, or a first look at one of them.

use std::{path::PathBuf, sync::Arc, time::Duration};

use gpui_kit::{RenderImage, SharedString};
use zoba_doc::{Document, Rect};
use zoba_draw::{Letters, Look as Drawing};
use zoba_export::{CantMake, Done, Kind, Order, To, weight};
use zoba_file::{Color, Path};
use zoba_panel::export::{Choice, Of, Things};
use zoba_view::{NoPicture, Subject, View, Views, Wish};

use crate::{board::Board, picture};

/// How long to wait for fonts that are on their way.
const FONTS: Duration = Duration::from_millis(1_500);
/// How many points a unit takes at most in the first look, so that small
/// things aren't huge.
const CLOSEST: f64 = 3.0;
/// The most lines and letters of code in it. Nobody reads on in there.
const LINES: usize = 2_000;
const LETTERS: usize = 300;

/// What is exported, as it is now.
#[derive(Clone)]
pub struct Source {
    views: Arc<Views>,
    doc: Document,
    /// The colour of the page.
    page: Option<Color>,
    /// The folder the design is in, for pictures that are files.
    folder: Option<PathBuf>,
    /// What there is to export.
    pub things: Things,
}

/// What a file would be.
#[derive(Clone, Debug)]
pub(super) enum Seen {
    /// A picture, and how big it is shown.
    Picture {
        image: Arc<RenderImage>,
        size: (f32, f32),
    },
    /// Lines of code.
    Code {
        kind: Kind,
        lines: Arc<[SharedString]>,
    },
}

/// A first look at what comes of a choice.
#[derive(Clone, Debug)]
pub(super) struct Peek {
    /// What it is of.
    pub of: Choice,
    /// What it looks like, or why there is nothing to see.
    pub seen: Result<Seen, String>,
    /// How big it is, and what it is called.
    pub about: String,
    /// What isn't quite as it is in the design.
    pub notes: Vec<String>,
}

impl Source {
    /// What somebody has selected on a board, or else its page.
    pub fn of(board: &Board) -> Self {
        let (hand, view) = (board.hand(), board.hand().view());
        // These go their own way, so that the canvas doesn't lose what it has.
        let mut views = board.desk().views(board.design()).branch();
        views.see_in(view.theme().clone());
        Self {
            views: Arc::new(views),
            doc: view.doc().clone(),
            page: view.behind(hand.page()),
            folder: board.folder(),
            things: Things::of(hand),
        }
    }

    /// The design with these layers laid out, in the fonts they ask for.
    fn view(&self, layers: &[Path]) -> Arc<View> {
        let mut tops = Vec::new();
        for path in layers {
            let top = self.doc.top_of(path.first());
            tops.extend(top.filter(|top| !tops.contains(top)));
        }
        self.views.settled(&self.doc, &tops, FONTS)
    }

    fn look(&self) -> Drawing<'_> {
        Drawing {
            folder: self.folder.as_deref(),
            ..Drawing::default()
        }
    }

    /// Whether there is anything behind the layers to show.
    pub(super) const fn has_page(&self) -> bool {
        self.page.is_some()
    }

    /// What the files would be called.
    ///
    /// # Errors
    ///
    /// Says why there would be none.
    pub fn names(&self, choice: &Choice) -> Result<Vec<PathBuf>, CantMake> {
        let order = choice.order(To::Folder(PathBuf::new()), self.page);
        match choice.of {
            Of::Layers => {
                let view = self.views.of(&self.doc);
                order.places(&view, &self.things.layers)
            }
            Of::Variables if self.things.variables == 0 => Err(CantMake::NoVariables),
            Of::Variables => Ok(vec![order.place_of_variables(&self.doc).0]),
        }
    }

    /// Makes the files. This takes a moment.
    ///
    /// # Errors
    ///
    /// Says which can't be made, and why.
    pub fn make(&self, choice: &Choice, to: To) -> Result<Done, CantMake> {
        self.make_of(choice, to, &self.things.layers)
    }

    fn make_of(&self, choice: &Choice, to: To, layers: &[Path]) -> Result<Done, CantMake> {
        let order = choice.order(to, self.page);
        match choice.of {
            Of::Layers => {
                let wanted = zoba_export::needed(&self.doc, order.kind, layers);
                order.make(&self.view(&wanted), layers, &self.look())
            }
            Of::Variables => order.variables(&self.doc),
        }
    }

    /// What the layers say about themselves in a style sheet.
    ///
    /// # Errors
    ///
    /// When there is nothing to say.
    pub fn styles(&self) -> Result<String, CantMake> {
        let layers = &self.things.layers;
        let own = zoba_export::styles(&self.view(layers), layers, &self.look());
        own.map(|(text, _)| text)
    }

    /// One drawing of all the layers, where they are.
    ///
    /// # Errors
    ///
    /// Says why there is none.
    pub fn drawing(&self) -> Result<String, CantMake> {
        let layers = &self.things.layers;
        let wish = Order::new(Kind::Svg, To::Folder(PathBuf::new())).wish(1.0);
        let drawn = self
            .view(layers)
            .svg(layers, &wish, Letters::Outlines, &self.look());
        drawn.map_err(|why| self.wrong(why))
    }

    fn wrong(&self, why: NoPicture) -> CantMake {
        CantMake::Layer {
            called: self.things.title.clone(),
            why,
        }
    }

    /// Makes a first look at it, in a room this many points big. A point has
    /// `scale` pixels.
    pub(super) fn peek(&self, choice: &Choice, room: (f32, f32), scale: f32) -> Peek {
        let mut peek = Peek {
            of: choice.clone(),
            seen: Err(String::new()),
            about: String::new(),
            notes: Vec::new(),
        };
        let kind = choice.kind();
        let is_code =
            choice.of == Of::Variables || matches!(kind, Kind::Html | Kind::Tailwind | Kind::Css);
        let made = if is_code {
            self.code(choice, &mut peek)
        } else {
            self.picture(choice, room, scale, &mut peek)
        };
        peek.seen = made.map_err(|error| crate::window::files::sentence(&error.to_string()));
        peek
    }

    /// The first file as it is written.
    fn code(&self, choice: &Choice, peek: &mut Peek) -> Result<Seen, CantMake> {
        let first = &self.things.layers[..self.things.layers.len().min(1)];
        let done = self.make_of(choice, To::Folder(PathBuf::new()), first)?;
        let text = done.files.first().map(|file| {
            let name = file.path.display();
            peek.about = format!("{name}, {}", weight(file.data.len()));
            String::from_utf8_lossy(&file.data)
        });
        if choice.of == Of::Layers && self.things.layers.len() > 1 {
            let count = self.things.layers.len();
            peek.about = format!("{}, one of {count}", peek.about);
        }
        peek.notes = done.notes;
        if !done.extras.is_empty() && self.things.layers.len() == 1 {
            let words = "Its pictures go in assets/ beside it, so copying leaves them behind";
            peek.notes.push(words.to_owned());
        }
        let short = |line: &str| -> SharedString {
            match line.char_indices().nth(LETTERS) {
                Some((end, _)) => format!("{}…", &line[..end]).into(),
                None => line.to_owned().into(),
            }
        };
        let lines = text.as_deref().unwrap_or_default().lines();
        Ok(Seen::Code {
            kind: choice.kind(),
            lines: lines.take(LINES).map(short).collect(),
        })
    }

    /// What is drawn, however it is written.
    fn picture(
        &self,
        choice: &Choice,
        room: (f32, f32),
        scale: f32,
        peek: &mut Peek,
    ) -> Result<Seen, CantMake> {
        let layers = &self.things.layers;
        let order = choice.order(To::Folder(PathBuf::new()), self.page);
        let count = order.places(&self.views.of(&self.doc), layers)?.len();
        let view = self.view(layers);
        let boxes = layers.iter().filter_map(|path| {
            let laid = view.holder(path)?;
            laid.find(path).map(|placed| placed.bounds())
        });
        let all = boxes.reduce(|all: Rect, own| all.union(&own));
        let (w, h) = all.map_or((1.0, 1.0), |all| (all.w.max(1.0), all.h.max(1.0)));
        let fit = (f64::from(room.0) / w).min(f64::from(room.1) / h);
        #[expect(clippy::cast_possible_truncation, reason = "pictures aren't that big")]
        let fine = fit.min(CLOSEST) as f32 * scale;
        let wish = Wish {
            scale: Some(fine),
            ..order.wish(1.0)
        };
        let taken = view
            .picture(&Subject::Alone(layers.clone()), &wish, &self.look())
            .map_err(|why| self.wrong(why))?;
        peek.about = about(&order, layers.len(), count, (taken.area.w, taken.area.h));
        #[expect(clippy::cast_precision_loss, reason = "pictures aren't that big")]
        let points = |pixels: i32| pixels as f32 / scale;
        let size = (points(taken.image.width()), points(taken.image.height()));
        // With its shadows, it is bigger than its box.
        let less = (room.0 / size.0).min(room.1 / size.1).min(1.0);
        let image = picture::from_image(&taken.image).ok_or(CantMake::Nothing)?;
        Ok(Seen::Picture {
            image,
            size: (size.0 * less, size.1 * less),
        })
    }
}

/// How big the pictures are, or how many there are of them.
fn about(order: &Order, layers: usize, files: usize, (w, h): (f64, f64)) -> String {
    if order.kind == Kind::Prototype {
        return "One page to click through, with every screen in it".to_owned();
    }
    if layers > 1 {
        let what = if order.kind == Kind::Pdf {
            return format!("One file with {layers} pages");
        } else {
            "files"
        };
        return format!("{files} {what}");
    }
    let size = |scale: f64| format!("{:.0} × {:.0}", (w * scale).ceil(), (h * scale).ceil());
    if !order.kind.has_pixels() {
        return size(1.0);
    }
    match &order.scales[..] {
        [only] => format!("{} pixels", size(f64::from(*only))),
        [first, .., last] => {
            let (first, last) = (size(f64::from(*first)), size(f64::from(*last)));
            format!("{first} to {last} pixels")
        }
        [] => String::new(),
    }
}

#[cfg(test)]
#[path = "source_tests.rs"]
mod tests;
