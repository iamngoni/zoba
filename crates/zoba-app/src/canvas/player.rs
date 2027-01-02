//
//  Zoba
//  player.rs
//
//  Created by Ngonidzashe Mangudya on 31/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What the canvas does while a page is played: the keys that go from screen
//! to screen, and the small bar that says which one is shown. In a window the
//! bar has a place of its own below the screen. On the full display it is over
//! the screen for as long as the pointer moves.

use std::time::Duration;

use gpui_kit::{
    AnyElement, App, Context, InteractiveElement as _, IntoElement as _, KeyBinding,
    ParentElement as _, Role, StatefulInteractiveElement as _, Styled as _, Task, Window, actions,
    div, px,
};
use zoba_hand::Play;

use crate::{
    canvas::CanvasView,
    keys::shown,
    look::Look,
    ui::{known, press},
};

/// How long the bar stays when the pointer rests.
const REST: Duration = Duration::from_millis(2500);

/// How long a moment is when something moves: about sixty in a second.
const MOMENT: Duration = Duration::from_millis(16);

/// Where the keys of the player work, and nowhere else. None of the others
/// that are about layers does anything there.
pub const PLAYER: &str = "Player";

actions!(
    player,
    [
        /// Shows the next screen.
        Next,
        /// Shows the screen before.
        Before,
        /// Goes on reading, down the screen and then to the next.
        Down,
        /// Goes the other way.
        Up,
        /// Goes back to where one came from.
        Back,
        /// Shows the first screen.
        First,
        /// Shows the last screen.
        Last,
        /// Fills the whole display, or no longer.
        Fill,
        /// Goes back to the canvas.
        Stop,
    ]
);

/// The keys that work while a page is played.
pub fn init(cx: &mut App) {
    let here = Some(PLAYER);
    cx.bind_keys([
        KeyBinding::new("right", Next, here),
        KeyBinding::new("enter", Next, here),
        KeyBinding::new("left", Before, here),
        KeyBinding::new("down", Down, here),
        KeyBinding::new("space", Down, here),
        KeyBinding::new("pagedown", Down, here),
        KeyBinding::new("up", Up, here),
        KeyBinding::new("shift-space", Up, here),
        KeyBinding::new("pageup", Up, here),
        KeyBinding::new("backspace", Back, here),
        KeyBinding::new("home", First, here),
        KeyBinding::new("end", Last, here),
        KeyBinding::new("f", Fill, here),
        KeyBinding::new("escape", Stop, here),
    ]);
}

impl CanvasView {
    /// Whether it shows a page that is being played.
    pub(super) fn is_playing(&self, cx: &App) -> bool {
        let board = self.board().map(|board| board.read(cx));
        board.is_some_and(|board| board.playing().is_some())
    }

    /// Goes somewhere in the page that is being played.
    pub fn play_on(&mut self, cx: &mut Context<Self>, go: impl FnOnce(&mut Play)) {
        if let Some(board) = self.board().cloned() {
            board.update(cx, |board, cx| board.play_on(cx, go));
            self.refresh(cx);
        }
    }

    /// Goes on with what moves by itself, until it is where it should be.
    pub(super) fn move_on(&mut self, cx: &mut Context<Self>) {
        let play = self.board().and_then(|board| board.read(cx).playing());
        if !play.is_some_and(Play::is_moving) {
            self.moving = None;
            return;
        }
        if self.moving.is_some() {
            return;
        }
        self.moving = Some(cx.spawn(async move |view, cx| {
            let clock = cx.background_executor().clone();
            let start = clock.now();
            clock.timer(MOMENT).await;
            let passed = clock.now().duration_since(start);
            let done = view.update(cx, |view, cx| {
                view.moving = None;
                view.play_on(cx, |play| {
                    play.pass(passed);
                });
            });
            // The window may be gone by now.
            done.ok();
        }));
    }

    /// Shows the bar, until nothing has moved for a while.
    pub fn show_bar(&mut self, cx: &mut Context<Self>) {
        if self.bar.is_none() {
            cx.notify();
        }
        self.bar = Some(self.hide_bar_later(cx));
    }

    #[expect(clippy::unused_self, reason = "it is about this canvas")]
    fn hide_bar_later(&self, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |view, cx| {
            cx.background_executor().timer(REST).await;
            let done = view.update(cx, |view, cx| {
                view.bar = None;
                cx.notify();
            });
            // The window may be gone by now.
            done.ok();
        })
    }

    /// The bar over the screen, where there is no room beside it.
    pub(super) fn draw_bar(&self, window: &Window, cx: &App) -> Option<AnyElement> {
        self.bar.as_ref()?;
        if !window.is_fullscreen() {
            return None;
        }
        let own = div()
            .absolute()
            .bottom_4()
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(self.draw_steps(cx)?);
        Some(own.into_any_element())
    }

    /// Which screen is shown, and what the keys do, for those who would
    /// rather click.
    pub fn draw_steps(&self, cx: &App) -> Option<AnyElement> {
        let play = self.board()?.read(cx).playing()?;
        let place = play.place();
        let look = Look::of(cx);
        // A click can lead to what isn't one of the page's own screens.
        let words = if place.at == 0 {
            play.name()
        } else {
            format!("{} of {}", place.at, place.of)
        };
        let button = |id: &'static str, icon, title: &'static str, key| {
            press::keyed(id, icon, title, Some(shown(key)), cx).size(px(28.0))
        };
        let bar = known("play")
            .role(Role::Toolbar)
            .aria_label("Playing")
            .occlude()
            .flex()
            .items_center()
            .gap(px(4.0))
            .px(px(8.0))
            .py(px(5.0))
            .rounded(px(10.0))
            .bg(look.raise)
            .border_1()
            .border_color(look.line)
            .shadow_lg()
            .text_color(look.text)
            .child(
                button("play/before", "chevron-left", "Screen before", "left")
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(Before), cx)),
            )
            .child(
                known("play/place")
                    .aria_label(words.clone())
                    .min_w(px(56.0))
                    .text_center()
                    .child(words),
            )
            .child(
                button("play/next", "chevron-right", "Next screen", "right")
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(Next), cx)),
            )
            .child(
                button("play/fill", "maximize", "Full screen", "f")
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(Fill), cx)),
            )
            .child(
                button("play/stop", "x", "Stop playing", "escape")
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(Stop), cx)),
            );
        Some(bar.into_any_element())
    }
}

#[cfg(test)]
#[path = "player_tests.rs"]
mod tests;
