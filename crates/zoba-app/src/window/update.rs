//
//  Zoba
//  update.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What the window shows about newer versions of Zoba: a small sign at the end
//! of the tabs once there is something to do, and a card with the rest.

use gpui_kit::{
    AnyElement, App, AppContext as _, Context, EventEmitter, FocusHandle, Focusable, FontWeight,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Render, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px, relative,
};
use zoba_update::{Version, notes};

use super::{Offer, Shell, files::sentence};
use crate::{
    look::{Look, SMALL},
    settings,
    ui::{
        floats::{Floating, Leave, Place},
        known, press,
    },
    updates::{self, Known, Updater, When},
};

/// Where somebody gets Zoba.
const DOWNLOAD: &str = "https://zoba.dev/download";
/// What the card is called among what floats.
const CARD: &str = "update";
/// How wide it is.
const WIDE: f32 = 340.0;

/// Says what is known about newer versions, and what there is to do.
pub(super) struct Card {
    focus: FocusHandle,
    _watch: Subscription,
}

impl EventEmitter<Leave> for Card {}

impl Floating for Card {
    fn going(&mut self, cx: &mut Context<Self>) {
        updates::seen(cx);
    }
}

impl Focusable for Card {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// What is known, as something to read: in a few words, and what else there is
/// to say.
fn words(known: &Known) -> (String, String) {
    let own = Version::OWN;
    match known {
        Known::Nothing => (format!("This is Zoba {own}"), String::new()),
        Known::Looking => (
            "Looking for a newer Zoba".to_owned(),
            format!("This is {own}."),
        ),
        Known::Newest => (format!("Zoba {own} is the newest"), String::new()),
        Known::Arriving(version, _) => (
            format!("Zoba {version} is on its way"),
            "You can go on working meanwhile.".to_owned(),
        ),
        Known::Ready(version) => (
            format!("Zoba {version} is ready"),
            "It goes in when you quit Zoba. Or restart now, and your designs open again."
                .to_owned(),
        ),
        Known::ByHand(version, why) => (
            format!("Zoba {version} is out"),
            format!("It can't go in by itself. {}", sentence(why)),
        ),
        Known::Coming(version) => (
            format!("Zoba {version} is going in"),
            "It starts in a moment.".to_owned(),
        ),
        Known::Unknown(why) => (
            "Zoba can't tell whether there is a newer one".to_owned(),
            said(why),
        ),
        Known::Failed(version, why) => (format!("Zoba {version} didn't go in"), said(why)),
    }
}

/// What went wrong. When it ends with a question, that is enough.
fn said(why: &str) -> String {
    if why.ends_with('?') {
        why.to_owned()
    } else {
        sentence(why)
    }
}

/// The same for the settings, and when Zoba looks.
pub(super) fn line(cx: &App) -> String {
    let own = Version::OWN;
    let is_own = updates::is_own_build(cx);
    let known = match updates::known(cx) {
        Known::Nothing if is_own => {
            format!("This is Zoba {own}, built from its source code.")
        }
        Known::Nothing => format!("This is Zoba {own}."),
        Known::Newest => format!("This is Zoba {own}, the newest."),
        Known::Unknown(why) | Known::Failed(_, why) => {
            format!("This is Zoba {own}. {}", said(&why))
        }
        other => format!("This is Zoba {own}. {}.", words(&other).0),
    };
    let when = if is_own || settings::of(cx).updates.when == When::Asked {
        "Zoba looks for a newer one when you ask it to."
    } else {
        "Zoba looks once a day, and a newer one goes in when you quit."
    };
    format!("{known} {when}")
}

impl Shell {
    /// Looks for a newer Zoba, and shows what comes of it.
    pub fn check_for_updates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        updates::ask(cx);
        if !self.floats.read(cx).has(CARD) {
            // The settings, when it was asked there.
            self.floats
                .update(cx, |floats, cx| floats.close_all(window, cx));
            self.open_update(Place::Middle, window, cx);
        }
    }

    fn open_update(&self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.new(|cx| Card {
            focus: cx.focus_handle(),
            _watch: cx.observe_global::<Updater>(|_, cx| cx.notify()),
        });
        self.floats.update(cx, |floats, cx| {
            floats.show(CARD, place, &view, window, cx);
        });
    }

    /// Says that Zoba is a newer one since it was open the last time.
    pub(crate) fn say_what_is_new(&mut self, cx: &mut Context<Self>) {
        let own = Version::OWN;
        let offer = Offer::new("What's new", move |_, cx| cx.open_url(&notes(own)));
        self.say_with(format!("This is Zoba {own} now."), offer, cx);
    }

    /// The sign at the end of the tabs, when there is something to do.
    pub(super) fn draw_update(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let look = Look::of(cx);
        let (words, is_ready) = match updates::known(cx) {
            Known::Ready(_) => (SharedString::from("Update ready"), true),
            Known::Coming(_) => ("Updating".into(), true),
            Known::ByHand(version, _) => {
                let version = version.to_string();
                let told = settings::of(cx).updates.told;
                let words = format!("Zoba {version} is out");
                (told.is_none_or(|told| told != version)).then(|| (words.into(), false))?
            }
            _ => return None,
        };
        let (paper, ink, over, edge) = if is_ready {
            (look.pick, look.on_pick, look.pick.opacity(0.88), look.pick)
        } else {
            (look.panel, look.text, look.over, look.line)
        };
        let sign = known("update/sign")
            .role(Role::Button)
            .aria_label(words.clone())
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .h(px(24.0))
            .px(px(10.0))
            .rounded_full()
            .border_1()
            .border_color(edge)
            .bg(paper)
            .text_color(ink)
            .text_size(px(SMALL))
            .font_weight(FontWeight::MEDIUM)
            .hover(move |own| own.bg(over))
            .child(words)
            .child(self.strip.update.mark())
            // The bar moves the window.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|shell, _, window, cx| {
                let place = Place::UnderRight(shell.strip.update.bounds());
                shell.open_update(place, window, cx);
            }));
        let own = div().flex().flex_none().items_center().px(px(10.0));
        Some(own.child(sign).into_any_element())
    }
}

impl Card {
    /// What somebody can do now, the most likely last.
    fn draw_buttons(
        known: &Known,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let about = match known {
            Known::Newest => Some(Version::OWN),
            Known::Arriving(version, _) | Known::Ready(version) | Known::ByHand(version, _) => {
                Some(*version)
            }
            _ => None,
        };
        let news = about.map(|version| {
            press::word("update/news", "What's new", cx)
                .text_color(look.link)
                .on_click(move |_, _, cx| cx.open_url(&notes(version)))
        });
        let does = match known {
            Known::Ready(_) => Some(
                press::main("update/restart", "Restart now", cx)
                    .on_click(|_, _, cx| updates::restart(cx)),
            ),
            Known::Arriving(..) => Some(
                press::button("update/on", "Keep working", cx)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Leave))),
            ),
            // Most have something else to do first, and hear above what.
            Known::ByHand(..) => Some(
                press::button("update/get", "Download page", cx)
                    .on_click(|_, _, cx| cx.open_url(DOWNLOAD)),
            ),
            Known::Unknown(_) | Known::Failed(..) => Some(
                press::button("update/again", "Try again", cx)
                    .on_click(|_, _, cx| updates::ask(cx)),
            ),
            _ => None,
        };
        if news.is_none() && does.is_none() {
            return None;
        }
        let row = div()
            .flex()
            .items_center()
            .justify_between()
            .mt(px(6.0))
            .child(div().children(news))
            .children(does);
        Some(row.into_any_element())
    }
}

/// How much of it is here.
fn draw_share(share: u8, look: &'static Look) -> AnyElement {
    known("update/share")
        .role(Role::ProgressIndicator)
        .aria_label(format!("{share}%"))
        .w_full()
        .h(px(4.0))
        .mt(px(4.0))
        .rounded_full()
        .bg(look.line)
        .child(
            div()
                .h_full()
                .w(relative(f32::from(share) / 100.0))
                .rounded_full()
                .bg(look.pick),
        )
        .into_any_element()
}

impl Render for Card {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let now = updates::known(cx);
        let (title, about) = words(&now);
        let share = match now {
            Known::Arriving(_, share) => Some(draw_share(share, look)),
            _ => None,
        };
        div()
            .track_focus(&self.focus)
            .flex()
            .flex_col()
            .w(px(WIDE))
            .p(px(16.0))
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        known("update/title")
                            .role(Role::Status)
                            .aria_label(title.clone())
                            .min_w_0()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(
                        press::small("update/close", "x", "Close", cx)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(Leave))),
                    ),
            )
            .when(!about.is_empty(), |own| {
                own.child(
                    known("update/about")
                        .aria_label(about.clone())
                        .text_color(look.mute)
                        .child(about),
                )
            })
            .children(share)
            .children(Self::draw_buttons(&now, look, cx))
    }
}

#[cfg(test)]
#[path = "update_tests.rs"]
mod tests;
