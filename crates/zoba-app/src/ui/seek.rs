//
//  Zoba
//  seek.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A field to look for something in, over a list or a grid of what is found.
//! The arrow keys go through that while the words stay where they are.

use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Render, ScrollStrategy,
    SharedString, Styled as _, Subscription, UniformListScrollHandle, Window, actions,
    component::input::{Input, InputEvent, InputState},
    div, px,
};

use super::icon;
use crate::look::Look;

/// How tall it is.
const TALL: f32 = 40.0;
/// The same for one beside other things.
const SLIM: f32 = 30.0;

actions!(
    seek,
    [
        /// The result above.
        Up,
        /// The result below.
        Down,
        /// The result before.
        Before,
        /// The next result.
        Next,
        /// Takes the result.
        Take,
        /// Doesn't look any more.
        Leave,
    ]
);

/// Lets its keys work.
pub fn init(cx: &mut App) {
    const FIELD: Option<&str> = Some("Seek > Input");
    cx.bind_keys([
        KeyBinding::new("up", Up, FIELD),
        KeyBinding::new("down", Down, FIELD),
        KeyBinding::new("left", Before, FIELD),
        KeyBinding::new("right", Next, FIELD),
        KeyBinding::new("enter", Take, FIELD),
        KeyBinding::new("escape", Leave, FIELD),
    ]);
}

/// What somebody does in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sought {
    /// Looks for something else.
    Words(SharedString),
    /// Takes one of the results.
    Taken(usize),
    /// Doesn't look any more.
    Gone,
}

/// The field.
pub struct Seek {
    line: Entity<InputState>,
    label: SharedString,
    /// The result that ⏎ takes.
    at: usize,
    count: usize,
    /// How many results are side by side.
    across: usize,
    /// Whether the arrow keys that go sideways are for the results, and not
    /// for the words.
    is_among: bool,
    is_slim: bool,
    scroll: UniformListScrollHandle,
    _heard: Subscription,
}

impl EventEmitter<Sought> for Seek {}

impl std::fmt::Debug for Seek {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Seek")
            .field("at", &self.at)
            .field("count", &self.count)
            .finish_non_exhaustive()
    }
}

impl Focusable for Seek {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.line.focus_handle(cx)
    }
}

impl Seek {
    /// An empty field. `label` says what can be found.
    pub fn new(
        label: impl Into<SharedString>,
        across: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let label = label.into();
        let hint = label.clone();
        let line = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let heard = cx.subscribe(&line, |seek, line, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let words = line.read(cx).value();
                seek.at = 0;
                seek.is_among = false;
                cx.emit(Sought::Words(words));
                cx.notify();
            }
        });
        Self {
            line,
            label,
            at: 0,
            count: 0,
            across: across.max(1),
            is_among: false,
            is_slim: false,
            scroll: UniformListScrollHandle::new(),
            _heard: heard,
        }
    }

    /// The same for a place beside other things, with less room around it.
    #[must_use]
    pub const fn slim(mut self) -> Self {
        self.is_slim = true;
        self
    }

    /// Says how many results are side by side by now.
    pub const fn set_across(&mut self, across: usize) {
        self.across = if across == 0 { 1 } else { across };
    }

    /// What somebody looks for.
    #[must_use]
    pub fn words(&self, cx: &App) -> SharedString {
        self.line.read(cx).value()
    }

    /// The result that ⏎ takes.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }

    /// How many results there are.
    #[must_use]
    pub const fn count(&self) -> usize {
        self.count
    }

    /// Looks for nothing any more.
    pub fn start_again(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.line
            .update(cx, |line, cx| line.set_value("", window, cx));
    }

    /// Goes with the list of rows the results are in.
    #[must_use]
    pub const fn scroll(&self) -> &UniformListScrollHandle {
        &self.scroll
    }

    /// Says how many results there are now. It goes back to the first.
    pub fn found(&mut self, count: usize, cx: &mut Context<Self>) {
        self.count = count;
        self.at = 0;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    /// Goes to one of the results.
    pub fn go_to(&mut self, at: usize, cx: &mut Context<Self>) {
        self.at = at.min(self.count.saturating_sub(1));
        let row = self.at / self.across;
        self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
        cx.notify();
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        self.is_among = true;
        // From the first row there is nowhere to go up to.
        if let Some(next) = self.at.checked_add_signed(by) {
            self.go_to(next, cx);
        }
    }

    /// Sideways, which only means the results once somebody is among them.
    fn step_aside(&mut self, by: isize, cx: &mut Context<Self>) {
        if self.is_among && self.across > 1 {
            self.step(by, cx);
        } else {
            cx.propagate();
        }
    }

    fn take(&mut self, cx: &mut Context<Self>) {
        if self.at < self.count {
            cx.emit(Sought::Taken(self.at));
        }
    }
}

impl Render for Seek {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let across = isize::try_from(self.across).unwrap_or(1);
        let (tall, side, inner) = if self.is_slim {
            (SLIM, 9.0, SLIM - 6.0)
        } else {
            (TALL, 12.0, TALL - 12.0)
        };
        div()
            .key_context("Seek")
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.0))
            .h(px(tall))
            .px(px(side))
            .on_action(cx.listener(move |seek, _: &Up, _, cx| seek.step(-across, cx)))
            .on_action(cx.listener(move |seek, _: &Down, _, cx| seek.step(across, cx)))
            .on_action(cx.listener(|seek, _: &Before, _, cx| seek.step_aside(-1, cx)))
            .on_action(cx.listener(|seek, _: &Next, _, cx| seek.step_aside(1, cx)))
            .on_action(cx.listener(|seek, _: &Take, _, cx| seek.take(cx)))
            .on_action(cx.listener(|_, _: &Leave, _, cx| cx.emit(Sought::Gone)))
            .child(div().text_color(look.faint).child(icon("search", 14.0)))
            .child(
                div().flex_1().min_w_0().text_color(look.text).child(
                    Input::new(&self.line)
                        .appearance(false)
                        .bordered(false)
                        .focus_bordered(false)
                        .aria_label(self.label.clone())
                        .h(px(inner))
                        .p_0(),
                ),
            )
    }
}
