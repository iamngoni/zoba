//
//  Zoba
//  news.rs
//
//  Created by Ngonidzashe Mangudya on 29/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What is new in Zoba, version by version, in the middle of the window. It
//! opens by itself after an update, and from the menu at any time.

use gpui_kit::{
    AnyElement, App, AppContext as _, Context, EventEmitter, FocusHandle, Focusable, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px,
};
use zoba_update::{Item, News, Version};

use super::Shell;
use crate::{
    look::{Look, SMALL},
    ui::{
        floats::{Floating, Leave, Place},
        frame, known, press,
    },
    updates::{self, Known, Updater},
};

/// What it is called among what floats.
const CARD: &str = "news";
/// How wide it is.
const WIDE: f32 = 520.0;
/// How tall it gets, where there is room for that.
const TALL: f32 = 620.0;
/// How much of the window stays free over it and under it, together.
const FREE: f32 = 96.0;
/// How far everything is from its sides.
const EDGE: f32 = 24.0;

/// Everything that is new.
pub(super) struct Card {
    focus: FocusHandle,
    _watch: Subscription,
}

impl EventEmitter<Leave> for Card {}

impl Floating for Card {
    fn title(&self) -> Option<&'static str> {
        Some("What's new")
    }
}

impl Focusable for Card {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Shell {
    /// Whether that is open.
    #[cfg(test)]
    pub(crate) fn has_news(&self, cx: &App) -> bool {
        self.floats.read(cx).has(CARD)
    }

    /// Shows what is new, in this Zoba and in one that could take its place.
    pub fn open_news(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.floats.read(cx).has(CARD) {
            return;
        }
        let view = cx.new(|cx| Card {
            focus: cx.focus_handle(),
            _watch: cx.observe_global::<Updater>(|_, cx| cx.notify()),
        });
        self.floats.update(cx, |floats, cx| {
            // Whatever it was asked for in has nothing more to say.
            floats.close_all(window, cx);
            floats.show(CARD, Place::Middle, &view, window, cx);
        });
    }
}

/// A day in words, such as `29 December 2026`.
fn day(date: &str) -> Option<String> {
    let date: jiff::civil::Date = date.parse().ok()?;
    Some(date.strftime("%-d %B %Y").to_string())
}

fn draw_item(item: &Item, look: &'static Look) -> AnyElement {
    let title = SharedString::from(item.title.clone());
    div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(div().font_weight(FontWeight::MEDIUM).child(title))
        .child(
            div()
                .text_color(look.mute)
                .child(SharedString::from(item.words.clone())),
        )
        .into_any_element()
}

/// What is new in one version. `is_own` says that it is the one that runs,
/// where there is another one beside it.
fn draw_version(news: &News, is_own: bool, look: &'static Look) -> AnyElement {
    let version = SharedString::from(format!("Zoba {}", news.version));
    let head = div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            known(SharedString::from(format!("news/{}", news.version)))
                .role(Role::Heading)
                .aria_label(version.clone())
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child(version),
        )
        .when(is_own, |own| {
            let mark = div()
                .px(px(7.0))
                .py(px(1.0))
                .rounded_full()
                .bg(look.raise)
                .text_size(px(SMALL))
                .text_color(look.mute);
            own.child(mark.child("The one you have"))
        })
        .child(div().flex_1())
        .children(day(&news.date).map(|day| {
            div()
                .text_size(px(SMALL))
                .text_color(look.faint)
                .child(SharedString::from(day))
        }));
    let parts = news.parts().into_iter();
    let parts = parts.filter(|(_, items)| !items.is_empty());
    let part = |(title, items): (&'static str, &[Item])| {
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .text_size(px(SMALL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.faint)
                    .child(title),
            )
            .children(items.iter().map(|item| draw_item(item, look)))
    };
    div()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(head)
                .child(SharedString::from(news.about.clone())),
        )
        .children(parts.map(part))
        .into_any_element()
}

impl Render for Card {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let all = updates::news(cx);
        let has_newer = all.first().is_some_and(|own| own.version > Version::OWN);
        let is_ready = has_newer && matches!(updates::known(cx), Known::Ready(_));
        let room = frame(window).size.height - px(FREE);
        let versions = all.iter().enumerate().map(|(at, news)| {
            let is_own = has_newer && news.version == Version::OWN;
            div()
                .when(at > 0, |own| {
                    own.pt(px(EDGE)).border_t_1().border_color(look.line)
                })
                .child(draw_version(news, is_own, look))
        });
        div()
            .track_focus(&self.focus)
            .flex()
            .flex_col()
            .w(px(WIDE))
            .max_h(px(TALL).min(room))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .pl(px(EDGE))
                    .pr(px(16.0))
                    .py(px(14.0))
                    .border_b_1()
                    .border_color(look.line)
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("What's new"))
                    .child(
                        press::small("news/close", "x", "Close", cx)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(Leave))),
                    ),
            )
            .child(
                div().id("news/all").min_h_0().overflow_y_scroll().child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(EDGE))
                        .p(px(EDGE))
                        .children(versions),
                ),
            )
            .when(is_ready, |own| {
                let restart = press::main("news/restart", "Restart now", cx)
                    .on_click(|_, _, cx| updates::restart(cx));
                own.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_between()
                        .px(px(EDGE))
                        .py(px(14.0))
                        .border_t_1()
                        .border_color(look.line)
                        .child(
                            div()
                                .text_color(look.mute)
                                .child("It goes in when you quit, or now."),
                        )
                        .child(restart),
                )
            })
    }
}

#[cfg(test)]
#[path = "news_tests.rs"]
mod tests;
