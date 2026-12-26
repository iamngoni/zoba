//
//  Zoba
//  importer.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The card that asks for a web page to make layers of: where it is, and what
//! it is seen on.

use std::path::{Path, PathBuf};

use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Render, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Toggled, Window,
    actions,
    component::input::{Input, InputEvent, InputState},
    div,
    prelude::FluentBuilder as _,
    px, transparent_black,
};
use serde::{Deserialize, Serialize};
use zoba_file::Device;
use zoba_layout::screen;
use zoba_mcp::WebPage;
use zoba_web::CantBrowse;

use crate::{
    look::{FIELD, Look, SMALL},
    settings,
    ui::{
        floats::{Floating, Leave},
        icon, known, press,
        tip::tip,
    },
    window::files::sentence,
};

/// How wide the card is.
const WIDE: f32 = 388.0;
/// The space at its sides.
const SIDE: f32 = 16.0;
/// How tall a screen to choose is.
const TALL: f32 = 104.0;
/// How large the outlines of screens are, next to the screens themselves.
const SHARE: f64 = 0.038;

actions!(
    importer,
    [
        /// To the next thing on the card.
        Onward,
        /// To the one before.
        Back,
    ]
);

/// The keys that work in it.
pub fn init(cx: &mut App) {
    let here = Some("Importer");
    cx.bind_keys([
        KeyBinding::new("tab", Onward, here),
        KeyBinding::new("shift-tab", Back, here),
    ]);
}

/// What a page is seen on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum On {
    /// A computer.
    Desktop,
    /// A tablet that somebody holds upright.
    Tablet,
    /// A phone.
    Phone,
}

impl On {
    /// All of them, the widest first.
    pub const ALL: [Self; 3] = [Self::Desktop, Self::Tablet, Self::Phone];

    /// What it is called.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Desktop => "Desktop",
            Self::Tablet => "Tablet",
            Self::Phone => "Phone",
        }
    }

    const fn device(self) -> Device {
        match self {
            Self::Desktop => Device::Desktop,
            Self::Tablet => Device::Tablet,
            Self::Phone => Device::Phone,
        }
    }
}

/// How somebody wants to see pages. That is kept for the next one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    /// What on. With several, there is a screen for each.
    pub on: Vec<On>,
    /// Whether they should be dark, where they have such a look.
    pub is_dark: bool,
}

impl Default for Choice {
    fn default() -> Self {
        Self {
            on: vec![On::Desktop],
            is_dark: false,
        }
    }
}

impl Choice {
    /// What somebody chose the last time.
    pub fn last(cx: &App) -> Self {
        let own = settings::of(cx).pages;
        if own.on.is_empty() {
            Self::default()
        } else {
            own
        }
    }

    /// Puts a screen in, or takes it out.
    fn turn(&mut self, on: On) {
        let now = |own: On| self.on.contains(&own) != (own == on);
        self.on = On::ALL.into_iter().filter(|own| now(*own)).collect();
    }
}

/// A page that somebody wants in a design.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Order {
    /// Its address, or a file.
    pub from: String,
    /// How it is seen.
    pub choice: Choice,
}

impl Order {
    /// The page as it is seen on each screen. `folder` is where files are that
    /// somebody names.
    #[must_use]
    pub fn pages(&self, folder: &Path) -> Vec<(On, WebPage)> {
        let page = |on: &On| WebPage {
            from: self.from.clone(),
            folder: folder.to_owned(),
            device: Some(on.device()),
            is_dark: self.choice.is_dark,
            ..WebPage::default()
        };
        self.choice.on.iter().map(|on| (*on, page(on))).collect()
    }
}

/// How many things on the card can have the keyboard: the field, the screens,
/// the switch and the button.
const STOPS: usize = On::ALL.len() + 3;

/// The card.
pub struct Importer {
    input: Entity<InputState>,
    choice: Choice,
    folder: PathBuf,
    /// Whether there is a browser that can open pages.
    has_browser: bool,
    /// What is wrong with what is in the field.
    why: Option<&'static str>,
    /// What has the keyboard, one after the other. The first is the field's.
    stops: [FocusHandle; STOPS],
    /// All of the card.
    focus: FocusHandle,
    _watch: Subscription,
}

impl EventEmitter<Leave> for Importer {}
impl EventEmitter<Order> for Importer {}
impl Floating for Importer {}

impl std::fmt::Debug for Importer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Importer")
            .field("choice", &self.choice)
            .finish_non_exhaustive()
    }
}

impl Focusable for Importer {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Importer {
    /// The card with an address in it, which may be empty.
    pub fn new(
        address: String,
        folder: PathBuf,
        has_browser: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("stripe.com")
                .default_value(address)
        });
        // Whoever wants another one only has to type.
        input.update(cx, |input, cx| input.select_all(window, cx));
        let watch = cx.subscribe(&input, |own: &mut Self, _, event, cx| match event {
            InputEvent::PressEnter { .. } => own.go(cx),
            InputEvent::Change => {
                own.why = None;
                cx.notify();
            }
            InputEvent::Focus | InputEvent::Blur => {}
        });
        let field = input.focus_handle(cx);
        Self {
            input,
            choice: Choice::last(cx),
            folder,
            has_browser,
            why: None,
            stops: std::array::from_fn(|at| match at {
                0 => field.clone(),
                _ => cx.focus_handle(),
            }),
            focus: cx.focus_handle(),
            _watch: watch,
        }
    }

    /// Gives the keyboard to the field, once the card is there.
    pub fn begin(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.has_browser {
            window.focus(&self.stops[0], cx);
        }
    }

    /// Whether there is enough to begin with.
    fn is_ready(&self, cx: &App) -> bool {
        !self.choice.on.is_empty() && !self.input.read(cx).value().trim().is_empty()
    }

    /// Asks for the page, if that is one.
    fn go(&mut self, cx: &mut Context<Self>) {
        if !self.is_ready(cx) {
            return;
        }
        let order = Order {
            from: self.input.read(cx).value().trim().to_owned(),
            choice: self.choice.clone(),
        };
        let is_page = |(_, page): &(On, WebPage)| page.check().is_ok();
        if !order.pages(&self.folder).iter().all(is_page) {
            self.why = Some("That isn't the address of a page.");
            cx.notify();
            return;
        }
        settings::change(cx, |own| own.pages = order.choice.clone());
        cx.emit(order);
        cx.emit(Leave);
    }

    /// Gives the keyboard to the next thing, or to the one before.
    fn step(&self, by: usize, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.stops.iter().position(|own| own.is_focused(window));
        let next = (now.unwrap_or(STOPS - 1) + by) % STOPS;
        window.focus(&self.stops[next], cx);
        cx.notify();
    }

    fn draw_field(&self, look: &'static Look) -> impl IntoElement + use<> {
        let edge = if self.why.is_some() {
            look.bad
        } else {
            transparent_black()
        };
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(px(FIELD + 4.0))
            .px(px(10.0))
            .rounded(px(7.0))
            .border_1()
            .border_color(edge)
            .bg(look.raise)
            .child(div().text_color(look.faint).child(icon("globe", 14.0)))
            .child(
                Input::new(&self.input)
                    .appearance(false)
                    .bordered(false)
                    .focus_bordered(false)
                    .aria_label("Its address")
                    .p_0(),
            )
    }

    /// A screen to choose, with what it looks like next to the others.
    fn draw_screen(
        &self,
        on: On,
        look: &'static Look,
        stop: &FocusHandle,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_on = self.choice.on.contains(&on);
        let (w, h) = screen(on.device());
        #[expect(clippy::cast_possible_truncation, reason = "screens aren't that large")]
        let side = |own: f64| px((own * SHARE).round() as f32);
        let (paper, ink) = if is_on {
            (look.row, look.pick)
        } else {
            (look.raise, look.faint)
        };
        known(SharedString::from(format!("import/{}", on.title())))
            .role(Role::CheckBox)
            .aria_label(on.title())
            .aria_toggled(if is_on { Toggled::True } else { Toggled::False })
            .track_focus(stop)
            .flex()
            .flex_1()
            .flex_col()
            .items_center()
            .h(px(TALL))
            .pb(px(9.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(if is_on { look.pick } else { look.raise })
            .bg(paper)
            .when(!is_on, |own| own.hover(move |own| own.bg(look.over)))
            .focus_visible(move |own| own.border_color(look.text))
            .relative()
            // Several may be chosen, which a tick says and a frame doesn't.
            .when(is_on, |own| own.child(draw_tick(look)))
            .child(
                div().flex().flex_1().items_center().justify_center().child(
                    div()
                        .w(side(w))
                        .h(side(h))
                        .rounded(px(3.0))
                        .border_1()
                        .border_color(ink)
                        .when(is_on, |own| own.bg(look.pick.opacity(0.25))),
                ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(5.0))
                    .child(on.title())
                    .child(div().text_color(look.mute).child(format!("{w}"))),
            )
            .on_click(cx.listener(move |own, _, _, cx| {
                own.choice.turn(on);
                cx.notify();
            }))
            .into_any_element()
    }

    fn draw_dark(
        &self,
        look: &'static Look,
        stop: &FocusHandle,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_on = self.choice.is_dark;
        let own = known("import/dark")
            .role(Role::Switch)
            .aria_label("Dark look")
            .aria_toggled(if is_on { Toggled::True } else { Toggled::False })
            .track_focus(stop)
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(px(FIELD))
            .px(px(4.0))
            .ml(px(-5.0))
            .rounded(px(6.0))
            .border_1()
            .border_color(transparent_black())
            .focus_visible(move |own| own.border_color(look.text))
            .text_color(look.mute)
            .hover(move |own| own.text_color(look.text))
            .tooltip(tip("Asks the page for it. Not every page has one", None))
            .child(press::switch(Some(is_on), look))
            .child("Dark look")
            .on_click(cx.listener(|own, _, _, cx| {
                own.choice.is_dark = !own.choice.is_dark;
                cx.notify();
            }));
        // Only as wide as its words.
        div().flex().child(own).into_any_element()
    }

    fn draw_foot(
        &self,
        look: &'static Look,
        stop: &FocusHandle,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let go = press::main("import/go", "Import", cx)
            .track_focus(stop)
            .border_1()
            .border_color(transparent_black())
            .focus_visible(move |own| own.border_color(look.text));
        let is_ready = self.is_ready(cx);
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.0))
            .px(px(SIDE))
            .py(px(12.0))
            .border_t_1()
            .border_color(look.line)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(SMALL))
                    .text_color(look.mute)
                    .child("Zoba sees it as somebody who isn't signed in."),
            )
            .child(if is_ready {
                go.on_click(cx.listener(|own, _, _, cx| own.go(cx)))
            } else {
                go.opacity(0.4)
            })
            .into_any_element()
    }
}

/// What says that something is among those that are chosen.
fn draw_tick(look: &'static Look) -> impl IntoElement {
    div()
        .absolute()
        .top(px(7.0))
        .right(px(7.0))
        .flex()
        .items_center()
        .justify_center()
        .size(px(14.0))
        .rounded_full()
        .bg(look.pick)
        .text_color(look.on_pick)
        .child(icon("check", 9.0))
}

impl Render for Importer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let [_, stops @ ..] = self.stops.clone();
        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                known("import/title")
                    .aria_label("Import a web page")
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Import a web page"),
            )
            .child(
                press::small("import/close", "x", "Close", cx)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Leave))),
            );
        let own = div()
            .key_context("Importer")
            .track_focus(&self.focus)
            .on_action(cx.listener(|own, _: &Onward, window, cx| own.step(1, window, cx)))
            .on_action(cx.listener(|own, _: &Back, window, cx| own.step(STOPS - 1, window, cx)))
            .flex()
            .flex_col()
            .w(px(WIDE));
        let body = div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .px(px(SIDE))
            .pt(px(14.0))
            .pb(px(12.0))
            .child(head);
        if !self.has_browser {
            let why = SharedString::from(sentence(&CantBrowse::Nobody.to_string()));
            let words = known("import/why")
                .role(Role::Note)
                .aria_label(why.clone())
                .text_color(look.mute)
                .child(why);
            return own.child(body.child(words));
        }
        let screens = On::ALL.into_iter().zip(&stops);
        let screens: Vec<_> = screens
            .map(|(on, stop)| self.draw_screen(on, look, stop, cx))
            .collect();
        let why = self.why.map(|why| {
            known("import/why")
                .role(Role::Alert)
                .aria_label(why)
                .text_size(px(SMALL))
                .text_color(look.bad)
                .child(why)
        });
        let [.., dark, go] = &stops;
        own.child(
            body.child(self.draw_field(look))
                .children(why)
                .child(div().flex().gap(px(8.0)).children(screens))
                .child(self.draw_dark(look, dark, cx)),
        )
        .child(self.draw_foot(look, go, cx))
    }
}

#[cfg(test)]
#[path = "importer_tests.rs"]
mod tests;
