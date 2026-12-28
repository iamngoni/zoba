//
//  Zoba
//  prefs.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The settings, in the middle of the window.

use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px,
};
use zoba_image::Painter;

use super::{Shell, update};
use crate::{
    connect::Connect,
    keys::{CheckForUpdates, WhatsNew},
    look::{self, FIELD, Look, Wanted},
    settings,
    ui::{
        floats::{Floating, Leave, Place},
        known, press,
    },
    updates::{self, Updater, When},
};

/// How wide it is.
const WIDE: f32 = 460.0;

/// The settings.
pub(super) struct Prefs {
    connect: Entity<Connect>,
    focus: FocusHandle,
    _watch: Subscription,
}

impl EventEmitter<Leave> for Prefs {}

impl Floating for Prefs {}

impl Focusable for Prefs {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Shell {
    /// Opens the settings.
    pub fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let connect = self.connect.clone();
        let view = cx.new(|cx| Prefs {
            connect,
            focus: cx.focus_handle(),
            _watch: cx.observe_global::<Updater>(|_, cx| cx.notify()),
        });
        self.floats.update(cx, |floats, cx| {
            floats.show("settings", Place::Middle, &view, window, cx);
        });
    }
}

/// A few things of which one is chosen.
fn picks<T: Copy + PartialEq + 'static>(
    id: &'static str,
    all: &[(T, &'static str)],
    now: T,
    look: &'static Look,
    choose: impl Fn(T, &mut Window, &mut gpui_kit::App) + Clone + 'static,
) -> AnyElement {
    let one = |(own, title): &(T, &'static str)| {
        let (own, is_on, choose) = (*own, *own == now, choose.clone());
        known(SharedString::from(format!("{id}/{title}")))
            .role(Role::RadioButton)
            .aria_label(*title)
            .aria_selected(is_on)
            .flex()
            .flex_1()
            .items_center()
            .justify_center()
            .h(px(FIELD - 4.0))
            .rounded(px(5.0))
            .text_color(if is_on { look.text } else { look.mute })
            .when(is_on, |own| own.bg(look.panel).shadow_sm())
            .when(!is_on, |own| {
                own.hover(move |own| own.text_color(look.text))
            })
            .child(*title)
            .on_click(move |_, window, cx| choose(own, window, cx))
    };
    div()
        .flex()
        .h(px(FIELD))
        .p(px(2.0))
        .gap(px(2.0))
        .rounded(px(7.0))
        .bg(look.raise)
        .children(all.iter().map(one))
        .into_any_element()
}

fn part(title: &'static str, about: impl Into<SharedString>, look: &'static Look) -> gpui_kit::Div {
    let title = div().font_weight(FontWeight::MEDIUM).child(title);
    headed(title, about, look)
}

fn headed(
    head: impl IntoElement,
    about: impl Into<SharedString>,
    look: &'static Look,
) -> gpui_kit::Div {
    div().flex().flex_col().gap(px(7.0)).child(
        div()
            .child(head)
            .child(div().text_color(look.mute).child(about.into())),
    )
}

/// What is about newer versions of Zoba.
fn draw_updates(look: &'static Look, cx: &gpui_kit::App) -> gpui_kit::Div {
    let now = settings::of(cx).updates.when;
    let whens = When::ALL.map(|own| (own, own.title()));
    let whens = picks("updates", &whens, now, look, |when, window, cx| {
        updates::decide(when, cx);
        window.refresh();
    });
    let check = press::word("updates/check", "Check now", cx)
        .text_color(look.link)
        .on_click(|_, window, cx| window.dispatch_action(Box::new(CheckForUpdates), cx));
    let news = press::word("updates/news", "What's new", cx)
        .text_color(look.link)
        .on_click(|_, window, cx| window.dispatch_action(Box::new(WhatsNew), cx));
    let head = div()
        .flex()
        .gap(px(14.0))
        .child(
            div()
                .flex_1()
                .font_weight(FontWeight::MEDIUM)
                .child("Updates"),
        )
        .child(news)
        .child(check);
    // One that somebody built never looks by itself.
    let whens = (!updates::is_own_build(cx)).then_some(whens);
    headed(head, update::line(cx), look).children(whens)
}

impl Render for Prefs {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let kept = settings::of(cx);
        let looks = Wanted::ALL.map(|own| (own, own.title()));
        let painters = Painter::ALL.map(|own| (own, own.title()));
        let has_agents = self.connect.read(cx).is_known();
        div()
            .track_focus(&self.focus)
            .flex()
            .flex_col()
            .w(px(WIDE))
            .p(px(20.0))
            .gap(px(22.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(15.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Settings"),
                    )
                    .child(
                        press::small("settings/close", "x", "Close", cx)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(Leave))),
                    ),
            )
            .child(
                part(
                    "Look",
                    "What the window looks like. Designs stay as they are.",
                    look,
                )
                .child(picks(
                    "look",
                    &looks,
                    kept.look,
                    look,
                    |wanted, window, cx| {
                        settings::change(cx, |own| own.look = wanted);
                        look::wear(wanted, window.appearance(), cx);
                    },
                )),
            )
            .child(
                part(
                    "New pictures",
                    "Which program makes them, with your own account for it.",
                    look,
                )
                .child(picks(
                    "painter",
                    &painters,
                    kept.painter,
                    look,
                    |painter, window, cx| {
                        settings::change(cx, |own| own.painter = painter);
                        window.refresh();
                    },
                )),
            )
            .when(has_agents, |own| {
                own.child(
                    part("Agents", "Which of them can draw here.", look)
                        .child(self.connect.clone()),
                )
            })
            .child(draw_updates(look, cx))
    }
}
