//
//  Zoba
//  press.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What one presses.

use gpui_kit::{
    App, Div, ElementId, Hsla, InteractiveElement as _, ParentElement as _, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};

use super::{Known, icon, known, tip::tip};
use crate::look::{FIELD, Look};

/// What a button of the tool strip is about to do, or has done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lit {
    /// It is only there.
    Off,
    /// The list it opens is there to choose from, while another tool is still
    /// the one in somebody's hand.
    Open,
    /// It is the tool in somebody's hand.
    On,
}

impl Lit {
    /// On, or off.
    #[must_use]
    pub const fn when(is_on: bool) -> Self {
        if is_on { Self::On } else { Self::Off }
    }
}

/// A button of the tool strip.
pub fn tool(
    id: impl Into<ElementId>,
    name: &str,
    title: &'static str,
    key: Option<String>,
    lit: Lit,
    cx: &App,
) -> Known {
    tool_in(Look::of(cx).mute, id, name, title, key, lit, cx)
}

/// The same in a colour of its own.
pub fn tool_in(
    ink: Hsla,
    id: impl Into<ElementId>,
    name: &str,
    title: &'static str,
    key: Option<String>,
    lit: Lit,
    cx: &App,
) -> Known {
    let look = Look::of(cx);
    let near = if ink == look.mute { look.text } else { ink };
    known(id)
        .role(Role::Button)
        .aria_label(title)
        .aria_selected(lit != Lit::Off)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(px(32.0))
        .h(px(30.0))
        .rounded(px(7.0))
        .map(|own| match lit {
            Lit::On => own.bg(look.pick).text_color(look.on_pick),
            Lit::Open => own.bg(look.row).text_color(near),
            Lit::Off => own
                .text_color(ink)
                .hover(move |own| own.bg(look.raise).text_color(near)),
        })
        // Somebody who has it knows what it is, and it may have opened a list
        // right there.
        .when(lit == Lit::Off, |own| own.tooltip(tip(title, key)))
        .child(icon(name, 17.0))
}

/// A small button with an icon, for the ends of rows and headings.
pub fn small(
    id: impl Into<ElementId>,
    name: &str,
    title: impl Into<SharedString>,
    cx: &App,
) -> Known {
    keyed(id, name, title, None, cx)
}

/// The same for what a key does too.
pub fn keyed(
    id: impl Into<ElementId>,
    name: &str,
    title: impl Into<SharedString>,
    key: Option<String>,
    cx: &App,
) -> Known {
    let look = Look::of(cx);
    let title = title.into();
    known(id)
        .role(Role::Button)
        .aria_label(title.clone())
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(20.0))
        .rounded(px(5.0))
        .text_color(look.faint)
        .hover(move |own| own.bg(look.over).text_color(look.text))
        .tooltip(tip(title, key))
        .child(icon(name, 13.0))
}

/// Words that do something.
pub fn word(id: impl Into<ElementId>, words: impl Into<SharedString>, cx: &App) -> Known {
    let look = Look::of(cx);
    let words = words.into();
    known(id)
        .role(Role::Button)
        .aria_label(words.clone())
        .flex_none()
        .text_color(look.faint)
        .hover(move |own| own.text_color(look.text))
        .child(words)
}

/// One of a few words, of which one is chosen.
#[must_use]
pub fn choice(id: SharedString, words: &'static str, is_on: bool, look: &'static Look) -> Known {
    known(id)
        .role(Role::RadioButton)
        .aria_label(words)
        .aria_selected(is_on)
        .flex_none()
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(6.0))
        .when(is_on, |own| own.bg(look.row).text_color(look.text))
        .when(!is_on, |own| {
            own.text_color(look.mute)
                .hover(move |own| own.text_color(look.text))
        })
        .child(words)
}

/// What shows whether something is on. `None` is for several that differ.
#[must_use]
pub fn switch(is_on: Option<bool>, look: &'static Look) -> Div {
    let on = is_on == Some(true);
    div()
        .flex()
        .flex_none()
        .items_center()
        .w(px(26.0))
        .h(px(16.0))
        .p(px(2.0))
        .rounded(px(8.0))
        .bg(if on { look.pick } else { look.line })
        .when(on, gpui_kit::Styled::justify_end)
        .when(is_on.is_none(), gpui_kit::Styled::justify_center)
        .child(
            div()
                .size(px(12.0))
                .rounded(px(6.0))
                .bg(if on { look.on_pick } else { look.mute }),
        )
}

/// A button with words on it.
pub fn button(id: impl Into<ElementId>, words: impl Into<SharedString>, cx: &App) -> Known {
    let look = Look::of(cx);
    faced(id, words, (look.raise, look.text), look.over)
}

/// The one somebody is most likely to press.
pub fn main(id: impl Into<ElementId>, words: impl Into<SharedString>, cx: &App) -> Known {
    let look = Look::of(cx);
    faced(
        id,
        words,
        (look.pick, look.on_pick),
        look.pick.opacity(0.88),
    )
}

fn faced(
    id: impl Into<ElementId>,
    words: impl Into<SharedString>,
    (paper, ink): (Hsla, Hsla),
    over: Hsla,
) -> Known {
    let words = words.into();
    known(id)
        .role(Role::Button)
        .aria_label(words.clone())
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .h(px(FIELD))
        .px(px(12.0))
        .rounded(px(7.0))
        .bg(paper)
        .text_color(ink)
        .hover(move |own| own.bg(over))
        .child(words)
}
