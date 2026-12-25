//
//  Zoba
//  remarks.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Comments in the window: what is said about a place opens beside its mark,
//! and goes along when the page moves.

use gpui_kit::{Context, Entity, SharedString, Window, bounds, point, px, size};
use zoba_file::Id;
use zoba_hand::Remark;

use super::Shell;
use crate::{
    board::Board,
    thread::Thread,
    ui::floats::{Closed, Floats, Place},
};

/// What is open about a comment, and by which name it floats.
pub(super) struct Open {
    key: SharedString,
    board: Entity<Board>,
}

/// The name of what floats beside the mark of a comment.
fn key_of(what: Remark) -> SharedString {
    match what {
        Remark::New { .. } => "remark/new".into(),
        Remark::Old(id) => format!("remark/{id}").into(),
    }
}

impl Shell {
    /// Goes to a comment, on whichever page it is, and opens it.
    pub(super) fn read_comment(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        let Some(board) = self.board().cloned() else {
            return;
        };
        let doc = board.read(cx).doc().clone();
        let page = doc.comment(id).and_then(|own| doc.page_of(own.on));
        if let Some(page) = page {
            board.update(cx, |board, cx| board.turn_to(page, cx));
            self.open_remark(Remark::Old(id), window, cx);
        }
    }

    /// Opens a comment beside its mark, or closes it when it is open.
    pub(super) fn open_remark(
        &mut self,
        what: Remark,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(board) = self.board().cloned() else {
            return;
        };
        board.update(cx, |board, cx| {
            board.with(cx, |hand| {
                hand.attend(Some(what));
                hand.show_remark();
            });
        });
        let canvas = self.canvas.read(cx).bounds();
        // What it is about may be hidden. It can be read anyway.
        let aside = Place::At(canvas.top_right() + point(px(-316.0), px(16.0)));
        let place = self.place_of_remark(cx).unwrap_or(aside);
        let key = key_of(what);
        let view =
            gpui_kit::AppContext::new(cx, |cx| Thread::new(&board, what, &self.floats, window, cx));
        let is_open = self.floats.update(cx, |floats, cx| {
            floats.show(key.clone(), place, &view, window, cx);
            floats.has(&key)
        });
        if is_open {
            self.remark = Some(Open { key, board });
        } else {
            board.update(cx, |board, cx| board.with(cx, |hand| hand.attend(None)));
        }
    }

    /// Where a comment opens: beside its mark, as long as that can be seen.
    fn place_of_remark(&self, cx: &Context<Self>) -> Option<Place> {
        let board = self.board()?.read(cx);
        let mark = board.hand().comment_place(board.hand().remark()?)?;
        let canvas = self.canvas.read(cx).bounds();
        #[expect(clippy::cast_possible_truncation, reason = "a window isn't that large")]
        let length = |own: f64| px(own as f32);
        let at = canvas.origin + point(length(mark.x), length(mark.y));
        let own = bounds(at, size(length(mark.w), length(mark.h)));
        canvas.intersects(&own).then_some(Place::RightOf(own))
    }

    /// The design changed, or the page moved under a comment that is open.
    pub(super) fn follow_remark(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = &self.remark else { return };
        let key = open.key.clone();
        let is_there = self.board() == Some(&open.board) && {
            let board = open.board.read(cx);
            let doc = board.doc();
            match board.hand().remark() {
                Some(Remark::Old(id)) => doc
                    .comment(id)
                    .is_some_and(|own| doc.page_of(own.on) == Some(board.hand().page())),
                Some(Remark::New { on, .. }) => doc.page_of(on) == Some(board.hand().page()),
                None => false,
            }
        };
        let place = self.place_of_remark(cx);
        self.floats.update(cx, |floats, cx| {
            if !is_there {
                floats.close(&key, window, cx);
            } else if let Some(place) = place {
                floats.put(&key, place, cx);
            }
        });
    }

    /// Something that floated is closed. When that was a comment, nobody reads
    /// it any more.
    pub(super) fn float_closed(
        &mut self,
        _: &Entity<Floats>,
        closed: &Closed,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(open) = self.remark.take_if(|own| own.key == closed.0) {
            open.board
                .update(cx, |board, cx| board.with(cx, |hand| hand.attend(None)));
        }
        // What only stands there as long as something is open goes with it.
        cx.notify();
    }
}

#[cfg(test)]
#[path = "remarks_tests.rs"]
mod tests;
