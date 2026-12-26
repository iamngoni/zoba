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
    AnyElement, App, AppContext as _, BoxShadow, Context, Entity, EventEmitter, FocusHandle,
    Focusable, FontWeight, InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _,
    Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription,
    Toggled, Window, actions,
    base::A11yDisabledExt as _,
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
    },
    window::files::sentence,
};

const TITLE: &str = "Import a web page";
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
        /// Asks for the page.
        Go,
    ]
);

/// The keys that work in it.
pub fn init(cx: &mut App) {
    let here = Some("Importer");
    cx.bind_keys([
        KeyBinding::new("tab", Onward, here),
        KeyBinding::new("shift-tab", Back, here),
        // Wherever somebody is on it. Space presses what they are at.
        KeyBinding::new("enter", Go, here),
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

/// What keeps somebody from getting a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    /// What is in the field is no address.
    NoPage,
    /// Nothing is chosen that it would be seen on.
    NoScreen,
}

impl Why {
    const fn words(self) -> &'static str {
        match self {
            Self::NoPage => "That isn't the address of a page.",
            Self::NoScreen => "Choose at least one size.",
        }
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
    why: Option<Why>,
    /// What has the keyboard, one after the other. The first is the field's.
    stops: [FocusHandle; STOPS],
    /// All of the card.
    focus: FocusHandle,
    _watch: Subscription,
}

impl EventEmitter<Leave> for Importer {}
impl EventEmitter<Order> for Importer {}
impl Floating for Importer {
    fn title(&self) -> Option<&'static str> {
        Some(TITLE)
    }
}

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
            InputEvent::Change => {
                own.why = None;
                cx.notify();
            }
            InputEvent::Focus | InputEvent::Blur => cx.notify(),
            // The whole card hears of that.
            InputEvent::PressEnter { .. } => {}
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

    /// Whether there is anything to go by.
    fn is_ready(&self, cx: &App) -> bool {
        !self.input.read(cx).value().trim().is_empty()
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
        let pages = order.pages(&self.folder);
        self.why = if pages.is_empty() {
            Some(Why::NoScreen)
        } else {
            (!pages.iter().all(is_page)).then_some(Why::NoPage)
        };
        if self.why.is_some() {
            cx.notify();
            return;
        }
        settings::change(cx, |own| own.pages = order.choice.clone());
        cx.emit(order);
        cx.emit(Leave);
    }

    /// Gives the keyboard to the next thing, or to the one before.
    fn step(&self, is_back: bool, window: &mut Window, cx: &mut Context<Self>) {
        // Without a browser there is only something to read.
        if !self.has_browser {
            return;
        }
        // The button is the last one, and does nothing without an address.
        let count = if self.is_ready(cx) { STOPS } else { STOPS - 1 };
        let last = count - 1;
        let now = self.stops.iter().position(|own| own.is_focused(window));
        let next = match now {
            Some(at) => (at + if is_back { last } else { 1 }) % count,
            None if is_back => last,
            None => 0,
        };
        window.focus(&self.stops[next], cx);
        cx.notify();
    }

    fn draw_field(&self, look: &'static Look, window: &Window) -> impl IntoElement + use<> {
        let is_wrong = self.why == Some(Why::NoPage);
        let edge = if is_wrong {
            look.bad
        } else if self.stops[0].is_focused(window) {
            look.pick
        } else {
            transparent_black()
        };
        let field = div()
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
                    .id("import/address")
                    .appearance(false)
                    .bordered(false)
                    .focus_bordered(false)
                    .aria_label("Address of the page")
                    .p_0(),
            );
        let why = is_wrong.then(|| draw_why(Why::NoPage, look));
        div()
            .flex()
            .flex_col()
            .gap(px(5.0))
            .child(field)
            .children(why)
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
            .aria_label(format!("{}, {w} wide", on.title()))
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
            .focus_visible(move |own| own.shadow(ring(look)))
            .relative()
            .child(draw_box(is_on, look))
            .child(
                div().flex().flex_1().items_center().justify_center().child(
                    div()
                        .w(side(w))
                        .h(side(h))
                        .rounded(px(3.0))
                        .border_1()
                        .border_color(ink)
                        .when(is_on, |own| own.bg(look.pick.opacity(0.12))),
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
                own.why = own.why.filter(|why| *why != Why::NoScreen);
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
        let words = "Its dark version, if it has one";
        let own = known("import/dark")
            .role(Role::Switch)
            .aria_label(words)
            .aria_toggled(if is_on { Toggled::True } else { Toggled::False })
            .track_focus(stop)
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(px(FIELD))
            .px(px(4.0))
            .ml(px(-4.0))
            .rounded(px(6.0))
            .focus_visible(move |own| own.shadow(ring(look)))
            .text_color(look.mute)
            .hover(move |own| own.text_color(look.text))
            .child(press::switch(Some(is_on), look))
            .child(words)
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
        let is_ready = self.is_ready(cx);
        let go = press::main("import/go", "Import", cx);
        let go = if is_ready {
            go.track_focus(stop)
                .focus_visible(move |own| own.shadow(ring(look)))
                .on_click(cx.listener(|own, _, _, cx| own.go(cx)))
        } else {
            // The address is what is missing.
            go.opacity(0.4)
                .on_click(cx.listener(|own, _, window, cx| own.begin(window, cx)))
        };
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
            .child(go.a11y_disabled(!is_ready))
            .into_any_element()
    }
}

/// What has the keyboard: a line around it, a little apart from it.
fn ring(look: &'static Look) -> Vec<BoxShadow> {
    let line = |wide: f32, ink| BoxShadow::new(px(0.0), px(0.0), ink).spread_radius(px(wide));
    vec![line(3.5, look.text), line(1.5, look.panel)]
}

/// The box to tick on something of which there may be several.
fn draw_box(is_on: bool, look: &'static Look) -> impl IntoElement {
    div()
        .absolute()
        .top(px(7.0))
        .right(px(7.0))
        .flex()
        .items_center()
        .justify_center()
        .size(px(14.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(if is_on { look.pick } else { look.faint })
        .when(is_on, |own| {
            let own = own.bg(look.pick).text_color(look.on_pick);
            own.child(icon("check", 10.0))
        })
}

fn draw_why(why: Why, look: &'static Look) -> impl IntoElement + use<> {
    known("import/why")
        .role(Role::Alert)
        .aria_label(why.words())
        .text_size(px(SMALL))
        .text_color(look.bad)
        .child(why.words())
}

impl Render for Importer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let [_, stops @ ..] = self.stops.clone();
        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                known("import/title")
                    .role(Role::Heading)
                    .aria_label(TITLE)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(TITLE),
            )
            .child(
                press::small("import/close", "x", "Close", cx)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Leave))),
            );
        let own = div()
            .key_context("Importer")
            .track_focus(&self.focus)
            .on_action(cx.listener(|own, _: &Onward, window, cx| own.step(false, window, cx)))
            .on_action(cx.listener(|own, _: &Back, window, cx| own.step(true, window, cx)))
            .on_action(cx.listener(|own, _: &Go, _, cx| own.go(cx)))
            .flex()
            .flex_col()
            .w(px(WIDE));
        let body = div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .px(px(SIDE))
            .pt(px(14.0))
            .child(head);
        if !self.has_browser {
            let why = SharedString::from(sentence(&CantBrowse::Nobody.to_string()));
            let words = known("import/why")
                .role(Role::Note)
                .aria_label(why.clone())
                .text_color(look.mute)
                .child(why);
            return own.child(body.pb(px(SIDE)).child(words));
        }
        let screens = On::ALL.into_iter().zip(&stops);
        let screens: Vec<_> = screens
            .map(|(on, stop)| self.draw_screen(on, look, stop, cx))
            .collect();
        let screens = div()
            .id("import/screens")
            .role(Role::Group)
            .aria_label("Sizes")
            .flex()
            .gap(px(8.0))
            .children(screens);
        let is_missing = self.why == Some(Why::NoScreen);
        let screens = div()
            .flex()
            .flex_col()
            .gap(px(5.0))
            .child(screens)
            .children(is_missing.then(|| draw_why(Why::NoScreen, look)));
        let [.., dark, go] = &stops;
        own.child(
            body.pb(px(8.0))
                .child(self.draw_field(look, window))
                .child(screens)
                // The switch has room above it already.
                .child(div().mt(px(-6.0)).child(self.draw_dark(look, dark, cx))),
        )
        .child(self.draw_foot(look, go, cx))
    }
}

#[cfg(test)]
#[path = "importer_tests.rs"]
mod tests;
