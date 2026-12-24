//
//  Zoba
//  comments.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What people and agents have written on a design: its marks on the canvas,
//! and what somebody does with it by hand.

use skia_safe::{BlurStyle, MaskFilter, RRect};
use zoba_doc::{NewComment, Rect};
use zoba_draw::Place;
use zoba_file::{Color, Comment, Id, Path, Reply};

use crate::{
    crowd::Busy,
    easel::{Easel, boxed, fill, label, px},
    hand::{Base, Deed, Hand, STILL},
    show::Inks,
};

/// How big the mark of a comment is.
const PIN: f64 = 26.0;
/// How much room there has to be beside it for what it says, in points.
const ROOM: (f64, f64) = (330.0, 260.0);
/// How far all of that stays from the edges of the canvas.
const MARGIN: f64 = 16.0;
/// What the user is called in comments.
pub const YOU: &str = "You";

/// A comment that somebody reads or is writing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Remark {
    /// One that isn't there yet.
    New {
        /// The layer or page it is on.
        on: Id,
        /// How far right of the top left of that.
        x: f64,
        /// How far down.
        y: f64,
    },
    /// One that is.
    Old(Id),
}

/// The mark of a comment.
struct Pin {
    what: Remark,
    /// The point it is about, on the canvas.
    at: Place,
    letter: String,
    color: Color,
}

impl Pin {
    fn new(what: Remark, at: Place, by: &str) -> Self {
        let letter = by.chars().next().unwrap_or('?');
        Self {
            what,
            at,
            letter: letter.to_uppercase().to_string(),
            color: Busy::color_of(by),
        }
    }

    /// Where it is. Its lower left corner is at the point it is about.
    fn place(&self) -> Rect {
        Rect::new(self.at.0, self.at.1 - PIN, PIN, PIN)
    }
}

impl Hand {
    /// Says which comment somebody reads or writes from now on, if any. Its
    /// mark is there for as long as that, even when it is dealt with.
    pub const fn attend(&mut self, remark: Option<Remark>) {
        self.remark = remark;
    }

    /// The comment somebody reads or writes now.
    #[must_use]
    pub const fn remark(&self) -> Option<Remark> {
        self.remark
    }

    /// Where something is on the canvas that is measured from the top left of
    /// a layer or a page.
    fn place_on(&self, on: Id, (x, y): Place) -> Option<Place> {
        if on == self.page {
            return Some(self.camera.canvas((x, y)));
        }
        let view = self.view();
        if view.doc().page_of(on) != Some(self.page) {
            return None;
        }
        let own = Path::from(on);
        let laid = view.holder(&own)?;
        Some(self.camera.canvas(laid.find(&own)?.way.apply(x, y)))
    }

    /// The layer or page that a comment at a point of the canvas is on, and
    /// where on that it is.
    pub(crate) fn remark_at(&self, at: Place) -> (Id, f64, f64) {
        let (x, y) = self.camera.page(at);
        let on_layer = self.chain(at).last().and_then(|path| {
            // Comments are on layers of the design, not on the parts of a use.
            let own = Path::from(path.first());
            let laid = self.view().holder(&own)?;
            let (x, y) = laid.find(&own)?.way.back()?.apply(x, y);
            Some((own.first(), x, y))
        });
        on_layer.unwrap_or((self.page, x, y))
    }

    fn pins(&self) -> Vec<Pin> {
        let read = match self.remark {
            Some(Remark::Old(id)) => Some(id),
            _ => None,
        };
        let is_shown = |own: &Comment| {
            let is_open = self.extras.comments && !own.resolved;
            is_open || read == Some(own.id)
        };
        let doc = self.view().doc();
        let old = doc
            .comments()
            .filter(|own| is_shown(own))
            .filter_map(|own| {
                let at = self.place_on(own.on, (own.x.get(), own.y.get()))?;
                Some(Pin::new(Remark::Old(own.id), at, &own.first.by))
            });
        let mut all: Vec<Pin> = old.collect();
        if let Some(new @ Remark::New { on, x, y }) = self.remark
            && let Some(at) = self.place_on(on, (x, y))
        {
            all.push(Pin::new(new, at, YOU));
        }
        all
    }

    /// The comment whose mark is at a point of the canvas.
    #[must_use]
    pub fn comment_at(&self, (x, y): Place) -> Option<Id> {
        let pins = self.pins();
        pins.iter().rev().find_map(|pin| match pin.what {
            Remark::Old(id) if pin.place().holds(x, y) => Some(id),
            _ => None,
        })
    }

    /// Where the mark of a comment is on the canvas.
    #[must_use]
    pub fn comment_place(&self, what: Remark) -> Option<Rect> {
        let pins = self.pins();
        let own = pins.iter().find(|pin| pin.what == what)?;
        Some(own.place())
    }

    /// Moves the page just enough to see the comment that somebody reads,
    /// with room beside it.
    pub fn show_remark(&mut self) {
        let place = self.remark.and_then(|own| self.comment_place(own));
        if let Some(place) = place {
            let (x, y) = self.camera.page((place.x, place.y));
            let zoom = self.camera.zoom;
            let (w, h) = (place.w + ROOM.0, place.h + ROOM.1);
            let area = Rect::new(x, y, w / zoom, h / zoom);
            self.camera = self.camera.showing(&area, self.size, MARGIN);
        }
    }

    /// Leaves a comment. `at` is the time, as RFC 3339. Somebody reads it from
    /// then on.
    pub fn add_comment(&mut self, (on, x, y): (Id, f64, f64), words: &str, at: &str) -> bool {
        let first = written(words, at);
        let on_what = match self.view().doc().page(on) {
            Some(page) => page.name.to_string(),
            None => self.called(&[on.into()]),
        };
        let mut made = None;
        let is_done = self.change(format!("Commented on {on_what}"), |draft, _| {
            made = Some(draft.add_comment(NewComment { on, x, y, first })?);
            Ok(())
        });
        self.remark = made.filter(|_| is_done).map(Remark::Old);
        is_done
    }

    /// Answers a comment.
    pub fn answer_comment(&mut self, id: Id, words: &str, at: &str) -> bool {
        let own = written(words, at);
        self.change("Answered a comment", |draft, _| draft.reply(id, own))
    }

    /// Says that a comment is dealt with, or that it isn't after all.
    pub fn resolve_comment(&mut self, id: Id, is_done: bool) -> bool {
        let what = if is_done {
            "Dealt with a comment"
        } else {
            "Opened a comment again"
        };
        self.change(what, |draft, _| draft.resolve(id, is_done))
    }

    /// Changes what a comment says.
    pub fn reword_comment(&mut self, id: Id, words: &str) -> bool {
        self.change("Changed a comment", |draft, _| draft.reword(id, words))
    }

    /// Takes a comment away, with its answers.
    pub fn remove_comment(&mut self, id: Id) -> bool {
        self.change("Removed a comment", |draft, _| draft.remove_comment(id))
    }

    pub(crate) fn draw_pins(&mut self, easel: &Easel<'_>, inks: &Inks) {
        for pin in self.pins() {
            let own = pin.place();
            let round = px(PIN / 2.0);
            // Its sharp corner is at the point it is about.
            let corners = [round, round, round, 2.0].map(|r| (r, r).into());
            let shape = RRect::new_rect_radii(boxed(&own), &corners);
            let mut shade = fill(Color::BLACK.with_alpha(60));
            shade.set_mask_filter(MaskFilter::blur(BlurStyle::Normal, 2.0, None));
            easel
                .canvas
                .draw_rrect(shape.with_offset((0.0, 1.0)), &shade);
            let is_read = self.remark == Some(pin.what);
            let edge = if is_read { inks.pick } else { inks.paper };
            easel.canvas.draw_rrect(shape, &fill(edge));
            let inner = RRect::new_rect_radii(
                boxed(&own.grown(-2.5)),
                &corners.map(|corner| corner * 0.85),
            );
            easel.canvas.draw_rrect(inner, &fill(pin.color));
            let set = label(&mut self.artist, &pin.letter, 700.0, None);
            let (x, y) = own.center();
            let at = (x - set.size.w / 2.0, y - set.size.h / 2.0);
            easel.words(&set, at, Busy::ink_on(pin.color, inks.paper));
        }
    }
}

/// What the user has written.
fn written(words: &str, at: &str) -> Reply {
    Reply {
        by: YOU.into(),
        agent: false,
        at: at.into(),
        text: words.trim().into(),
    }
}

/// The mark of a comment that somebody has pressed, and may take elsewhere.
pub(crate) struct Carrying {
    base: Base,
    id: Id,
    /// Where the pointer went down on the canvas.
    start: Place,
    /// Where the point it is about is from there.
    off: Place,
    is_moved: bool,
}

impl Carrying {
    pub fn new(hand: &Hand, id: Id, start: Place) -> Option<Self> {
        let place = hand.comment_place(Remark::Old(id))?;
        Some(Self {
            base: hand.base(),
            id,
            start,
            off: (place.x - start.0, place.bottom() - start.1),
            is_moved: false,
        })
    }

    pub fn moved(&mut self, hand: &mut Hand, to: Place) {
        let far = (to.0 - self.start.0).hypot(to.1 - self.start.1);
        if !self.is_moved && far < STILL {
            return;
        }
        self.is_moved = true;
        let (on, x, y) = hand.remark_at((to.0 + self.off.0, to.1 + self.off.1));
        let id = self.id;
        // It stays where it is when it can't be there.
        let _ = hand.attempt(&self.base, |draft, _| draft.move_comment(id, on, x, y));
    }

    pub fn end(self, hand: &mut Hand) {
        if self.is_moved {
            hand.keep("Moved a comment", None);
        } else {
            hand.tell(Deed::Read(self.id));
        }
    }
}

#[cfg(test)]
#[path = "comments_tests.rs"]
mod tests;
