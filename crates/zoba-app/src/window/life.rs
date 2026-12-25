//
//  Zoba
//  life.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What a window does by itself: it keeps up with the time and with fonts,
//! makes covers, and remembers how it was when it goes.

use std::sync::Arc;

use gpui_kit::{AppContext as _, Context, Entity, Window, WindowBounds};
use zoba_engine::Author;
use zoba_hand::Hand;

use super::Shell;
use crate::{assets::Arrived, board::Board, connect::Ways, covers, settings};

/// How long a cover stays as it is while somebody works, in milliseconds.
const STAYS: i64 = 30_000;

impl Shell {
    /// Some time has passed: what says when something was is drawn again, and
    /// so is who is at work.
    pub fn tick(&mut self, cx: &mut Context<Self>) {
        self.agents.update(cx, crate::left::Agents::refresh);
        self.inspector
            .update(cx, crate::inspector::Inspector::refresh);
        if let Some(board) = self.board() {
            // An agent that has stopped loses its outline.
            board.update(cx, Board::stir);
        }
        cx.notify();
    }

    /// Words may be set in a font now that wasn't there before.
    pub fn fonts_arrived(&self, cx: &mut Context<Self>) {
        for (board, _) in &self.boards {
            board.update(cx, Board::catch_up);
        }
        cx.set_global(Arrived);
        cx.notify();
    }

    /// It is known now how agents are told about Zoba.
    pub fn look_for_agents(&self, ways: Ways, cx: &mut Context<Self>) {
        self.connect
            .update(cx, |connect, cx| connect.look(ways, cx));
        // The start screen shows them from now on.
        self.home.update(cx, |_, cx| cx.notify());
    }

    /// Remembers where the window is.
    pub(super) fn keep_place(window: &Window, cx: &mut Context<Self>) {
        // What it goes back to when it isn't as large as the screen any more.
        let (WindowBounds::Windowed(own)
        | WindowBounds::Maximized(own)
        | WindowBounds::Fullscreen(own)) = window.inner_window_bounds();
        let place = [own.origin.x, own.origin.y, own.size.width, own.size.height];
        settings::change(cx, |kept| kept.window = Some(place.map(f32::from)));
    }

    /// The window goes. What is open is open again the next time.
    pub fn leave(&mut self, cx: &mut Context<Self>) {
        self.keep_tabs(cx);
        for (board, _) in std::mem::take(&mut self.boards) {
            board.update(cx, |board, cx| board.with(cx, Hand::keep_tried));
            let design = board.read(cx).design().clone();
            // What can't be saved now is in the history.
            drop(self.desk.engine().close(&design, &Author::User));
        }
        self.front = None;
        self.desk.engine().set_front(None);
    }

    /// Makes a small picture of a design for the start screen, unless there
    /// is one that is good enough.
    pub(super) fn cover(&mut self, board: &Entity<Board>, is_last: bool, cx: &mut Context<Self>) {
        let now = self.desk.engine().now();
        let own = board.read(cx);
        let revision = own.design().now().revision;
        if let Some((before, at)) = self.covered.get(&board.entity_id())
            && (*before == revision || !is_last && now - at < STAYS)
        {
            return;
        }
        let (view, page) = (Arc::clone(own.hand().view()), own.hand().page());
        let path = own.design().path();
        self.covered.insert(board.entity_id(), (revision, now));
        let folder = covers::folder(self.desk.engine().places());
        // Without one, the start screen shows an icon.
        let made = cx.background_spawn(async move {
            drop(covers::make(&view, page, &path, &folder));
        });
        cx.spawn(async move |shell, cx| {
            made.await;
            let done = shell.update(cx, |shell: &mut Self, cx| {
                if shell.boards.is_empty() {
                    shell.home.update(cx, crate::home::Home::refresh);
                }
            });
            // The window may be gone by now.
            done.ok();
        })
        .detach();
    }
}

#[cfg(test)]
#[path = "life_tests.rs"]
mod tests;
