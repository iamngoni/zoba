//
//  Zoba
//  playing.rs
//
//  Created by Ngonidzashe Mangudya on 31/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Playing a page in the window: everything but the canvas goes, and comes
//! back when somebody has seen enough. Only a person begins this, never an
//! agent.

use gpui_kit::{
    App, Context, Div, InteractiveElement as _, ParentElement as _, Stateful, Styled as _, Window,
    div, prelude::FluentBuilder as _, px,
};
use zoba_hand::{GROUND, Play};

use super::Shell;
use crate::{
    board::Board,
    canvas::player::{Back, Before, Down, Fill, First, Last, Next, PLAYER, Stop, Up},
    keys,
    look::{SIZE, paint},
};

/// How far a screen stays from the edges of the window.
const EDGE: f32 = 16.0;
/// How much room the bar has below it.
const BELOW: f32 = 64.0;

impl Shell {
    /// Whether the page is being played.
    #[must_use]
    pub fn is_playing(&self, cx: &App) -> bool {
        let board = self.board().map(|board| board.read(cx));
        board.is_some_and(|board| board.playing().is_some())
    }

    /// Plays the page from the screen on that something is selected in, or
    /// from the first.
    pub(super) fn play(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(board) = self.board().cloned() else {
            return;
        };
        if !board.update(cx, Board::play) {
            self.say("There is no screen to play on this page.", false, cx);
            return;
        }
        self.floats
            .update(cx, |floats, cx| floats.close_all(window, cx));
        self.canvas.update(cx, crate::canvas::CanvasView::show_bar);
        self.go_home(window, cx);
        cx.notify();
    }

    /// Goes back to the canvas.
    pub(super) fn stop_playing(&self, cx: &mut Context<Self>) {
        if let Some(board) = self.board() {
            board.update(cx, Board::stop_playing);
        }
    }

    /// The page may not be played any more, whoever stopped that. Then the
    /// window is as large again as it was.
    pub(super) fn settle_playing(&mut self, window: &Window, cx: &App) {
        if self.is_filled && !self.is_playing(cx) {
            self.is_filled = false;
            if window.is_fullscreen() {
                window.toggle_fullscreen();
            }
        }
    }

    /// Fills the whole display, or no longer.
    fn fill(&mut self, window: &Window) {
        // Who had it so before keeps it so afterwards.
        self.is_filled = !window.is_fullscreen();
        window.toggle_fullscreen();
    }

    fn play_on(&self, cx: &mut Context<Self>, go: impl FnOnce(&mut Play)) {
        self.canvas.update(cx, |canvas, cx| canvas.play_on(cx, go));
    }

    /// The window while a page is played: the canvas, and nothing that changes
    /// the design. In a window nothing lies over a screen, neither the window's
    /// buttons nor the bar, and its corners cut nothing off.
    pub(super) fn draw_player(&self, window: &mut Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let is_free = window.is_fullscreen();
        let steps = self.canvas.read(cx).draw_steps(cx).filter(|_| !is_free);
        // Where nothing but the canvas is, the canvas may be under the window.
        let edge = || div().flex_none().bg(paint(GROUND));
        let side = || edge().w(px(if is_free { 0.0 } else { EDGE }));
        let middle = div()
            .flex()
            .flex_1()
            .min_h_0()
            .child(side())
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(self.canvas.clone()),
            )
            .child(side());
        let below = steps.map(|steps| {
            edge()
                .flex()
                .items_center()
                .justify_center()
                .h(px(BELOW))
                .child(steps)
        });
        let own = div()
            .id("zoba")
            .key_context(PLAYER)
            .track_focus(&self.focus)
            .flex()
            .flex_col()
            .size_full()
            .text_size(px(SIZE))
            .children(self.draw_play_top(window, cx))
            .when(!is_free, |own| own.child(edge().h(px(EDGE))))
            .child(middle)
            .children(below);
        own.on_action(cx.listener(|shell, _: &Next, _, cx| {
            shell.play_on(cx, |play| play.step(1));
        }))
        .on_action(cx.listener(|shell, _: &Before, _, cx| {
            shell.play_on(cx, |play| play.step(-1));
        }))
        .on_action(cx.listener(|shell, _: &Down, _, cx| {
            shell.play_on(cx, |play| play.read_on(1.0));
        }))
        .on_action(cx.listener(|shell, _: &Up, _, cx| {
            shell.play_on(cx, |play| play.read_on(-1.0));
        }))
        .on_action(cx.listener(|shell, _: &Back, _, cx| shell.play_on(cx, Play::back)))
        .on_action(cx.listener(|shell, _: &First, _, cx| {
            shell.play_on(cx, Play::go_to_first);
        }))
        .on_action(cx.listener(|shell, _: &Last, _, cx| {
            shell.play_on(cx, Play::go_to_last);
        }))
        .on_action(cx.listener(|shell, _: &Fill, window, _| shell.fill(window)))
        .on_action(cx.listener(|shell, _: &Stop, _, cx| shell.stop_playing(cx)))
        .on_action(cx.listener(|shell, _: &keys::Play, _, cx| shell.stop_playing(cx)))
        // What closes a design closes what is in front of it first.
        .on_action(cx.listener(|shell, _: &keys::CloseDesign, _, cx| shell.stop_playing(cx)))
    }
}

#[cfg(test)]
#[path = "playing_tests.rs"]
mod tests;
