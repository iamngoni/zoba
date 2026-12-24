//
//  Zoba
//  floats.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What floats over the window: menus, small panels beside what they are
//! about, and dialogs in the middle.
//!
//! There is one of these for a window, and whatever opens something asks it.
//! It is drawn last, so it is over everything.

use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    Anchor, AnyView, App, AppContext as _, Bounds, Context, DismissEvent, Entity, EventEmitter,
    FocusHandle, Focusable, InteractiveElement as _, IntoElement, KeyDownEvent, MouseDownEvent,
    ParentElement as _, Pixels, Point, Render, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, anchored, canvas, component::menu::PopupMenu, deferred, div,
    point, prelude::FluentBuilder as _, px,
};

use crate::look::Look;

/// How far floating things stay from the edges of the window.
const MARGIN: f32 = 8.0;
/// How far they are from what they are about.
const GAP: f32 = 6.0;

/// Where something floats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// With its corner at a point.
    At(Point<Pixels>),
    /// Under something, along its left side.
    Under(Bounds<Pixels>),
    /// Under something, along its right side.
    UnderRight(Bounds<Pixels>),
    /// Over something, along its left side.
    Over(Bounds<Pixels>),
    /// Left of something, from its top down.
    LeftOf(Bounds<Pixels>),
    /// In the middle, with everything else darker.
    Middle,
}

/// Says that something floating wants to go.
pub struct Leave;

/// Says when a press beside something floating leaves it there.
type Keep = Rc<dyn Fn(Point<Pixels>, &App) -> bool>;

struct Float {
    key: SharedString,
    view: AnyView,
    focus: FocusHandle,
    place: Place,
    is_menu: bool,
    keep: Option<Keep>,
    /// Where it is.
    bounds: Rc<Cell<Bounds<Pixels>>>,
    /// Who had the keyboard before it.
    before: Option<FocusHandle>,
    _watch: Subscription,
}

/// Everything that floats, from the bottom up.
pub struct Floats {
    open: Vec<Float>,
    /// What this press of the mouse has closed. Whatever opened it is told
    /// that it is pressed right after, and shouldn't open it again.
    closed: Option<SharedString>,
}

/// Something that floats has closed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Closed(pub SharedString);

impl EventEmitter<Closed> for Floats {}

impl std::fmt::Debug for Floats {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let keys = self.open.iter().map(|own| &own.key);
        f.debug_list().entries(keys).finish()
    }
}

impl Floats {
    /// Nothing yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            open: Vec::new(),
            closed: None,
        }
    }

    /// Whether anything floats.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.open.is_empty()
    }

    /// Whether this floats.
    #[must_use]
    pub fn has(&self, key: &str) -> bool {
        self.open.iter().any(|own| own.key == key)
    }

    /// Opens a menu. When it is open already, that closes it.
    pub fn menu(
        &mut self,
        key: impl Into<SharedString>,
        place: Place,
        window: &mut Window,
        cx: &mut Context<Self>,
        build: impl FnOnce(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
    ) {
        let key = key.into();
        if self.is_a_second_press(&key, window, cx) {
            return;
        }
        let before = window.focused(cx);
        let menu = PopupMenu::build(window, cx, move |menu, window, cx| {
            let menu = build(menu, window, cx);
            match before {
                Some(before) => menu.action_context(before),
                None => menu,
            }
        });
        let own = key.clone();
        let watch = cx.subscribe_in(
            &menu,
            window,
            move |floats, _, _: &DismissEvent, window, cx| {
                floats.close(&own, window, cx);
            },
        );
        let focus = menu.focus_handle(cx);
        self.add(
            key,
            menu.into(),
            focus,
            place,
            true,
            None,
            watch,
            window,
            cx,
        );
    }

    /// Opens a panel. When it is open already, that closes it. It closes when
    /// somebody presses beside it.
    pub fn show<V: Render + Focusable + EventEmitter<Leave>>(
        &mut self,
        key: impl Into<SharedString>,
        place: Place,
        view: &Entity<V>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_while(key, place, view, None, window, cx);
    }

    /// The same, and it stays when somebody presses where `keep` says so.
    pub fn show_while<V: Render + Focusable + EventEmitter<Leave>>(
        &mut self,
        key: impl Into<SharedString>,
        place: Place,
        view: &Entity<V>,
        keep: Option<Keep>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = key.into();
        if self.is_a_second_press(&key, window, cx) {
            return;
        }
        let own = key.clone();
        let watch = cx.subscribe_in(view, window, move |floats, _, _: &Leave, window, cx| {
            floats.close(&own, window, cx);
        });
        let focus = view.focus_handle(cx);
        let any = view.clone().into();
        self.add(key, any, focus, place, false, keep, watch, window, cx);
    }

    fn is_a_second_press(
        &mut self,
        key: &SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let was_closed = self.closed.take().is_some_and(|closed| closed == *key);
        if self.has(key) {
            self.close(key, window, cx);
            return true;
        }
        was_closed
    }

    #[expect(clippy::too_many_arguments, reason = "it is all there is to a float")]
    fn add(
        &mut self,
        key: SharedString,
        view: AnyView,
        focus: FocusHandle,
        place: Place,
        is_menu: bool,
        keep: Option<Keep>,
        watch: Subscription,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let before = window.focused(cx);
        window.focus(&focus, cx);
        self.open.push(Float {
            key,
            view,
            focus,
            place,
            is_menu,
            keep,
            bounds: Rc::default(),
            before,
            _watch: watch,
        });
        cx.notify();
    }

    /// Closes something, and everything that was opened from it.
    pub fn close(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.open.iter().position(|own| own.key == key) else {
            return;
        };
        let gone = self.open.split_off(at);
        // The keyboard goes back to who had it, unless somebody else has it by
        // now.
        let had_it = gone
            .iter()
            .any(|own| own.focus.contains_focused(window, cx));
        let before = gone.first().and_then(|own| own.before.clone());
        if let Some(before) = before
            && (had_it || window.focused(cx).is_none())
        {
            window.focus(&before, cx);
        }
        for own in gone.into_iter().rev() {
            cx.emit(Closed(own.key));
        }
        cx.notify();
    }

    /// Closes everything.
    pub fn close_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(first) = self.open.first() {
            let key = first.key.clone();
            self.close(&key, window, cx);
        }
    }

    /// A button of the mouse goes down somewhere in the window. This has to
    /// hear of it before anybody else.
    pub fn pressed(&mut self) {
        self.closed = None;
    }

    fn pressed_beside(
        &mut self,
        key: &SharedString,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(at) = self.open.iter().position(|own| own.key == *key) else {
            return;
        };
        let (own, over) = (&self.open[at], &self.open[at + 1..]);
        let is_over = over
            .iter()
            .any(|own| own.is_menu || own.bounds.get().contains(&event.position));
        let stays = own
            .keep
            .as_ref()
            .is_some_and(|keep| keep(event.position, cx));
        if is_over || stays {
            return;
        }
        self.closed = Some(key.clone());
        self.close(key, window, cx);
    }

    fn key_down(
        &mut self,
        key: &SharedString,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.keystroke.key == "escape" {
            self.close(key, window, cx);
            cx.stop_propagation();
        }
    }

    fn draw(own: &Float, look: &'static Look, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let bounds = Rc::clone(&own.bounds);
        let mark = canvas(move |at, _, _| bounds.set(at), |_, (), _, _| {})
            .absolute()
            .inset_0();
        if own.is_menu {
            let menu = div().relative().child(own.view.clone()).child(mark);
            return menu.into_any_element();
        }
        let key = own.key.clone();
        let (beside, pressed) = (key.clone(), key.clone());
        let panel = div()
            .id(key.clone())
            .role(Role::Dialog)
            .relative()
            .key_context("Float")
            .occlude()
            .on_key_down(cx.listener(move |floats, event, window, cx| {
                floats.key_down(&key, event, window, cx);
            }))
            .on_mouse_down_out(cx.listener(move |floats, event, window, cx| {
                floats.pressed_beside(&beside, event, window, cx);
            }))
            .on_click(move |_, _, _| {
                // Nothing under it hears of this.
                let _ = &pressed;
            })
            .bg(look.panel)
            .border_1()
            .border_color(look.line)
            .rounded(px(10.0))
            .shadow_lg()
            .child(own.view.clone())
            .child(mark);
        panel.into_any_element()
    }
}

impl Default for Floats {
    fn default() -> Self {
        Self::new()
    }
}

impl Render for Floats {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let size = window.viewport_size();
        let mut all = Vec::new();
        for (at, own) in self.open.iter().enumerate() {
            let inner = Self::draw(own, look, cx);
            let element = if own.place == Place::Middle {
                let shade = div()
                    .id("shade")
                    .occlude()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(size.width)
                    .h(size.height)
                    .bg(look.shade)
                    .child(inner);
                anchored().position(point(px(0.0), px(0.0))).child(shade)
            } else {
                let gap = px(GAP);
                let (corner, at) = match own.place {
                    Place::At(at) => (Anchor::TopLeft, at),
                    Place::Under(own) => (Anchor::TopLeft, own.bottom_left() + point(px(0.0), gap)),
                    Place::UnderRight(own) => {
                        (Anchor::TopRight, own.bottom_right() + point(px(0.0), gap))
                    }
                    Place::Over(own) => (Anchor::BottomLeft, own.origin - point(px(0.0), gap)),
                    Place::LeftOf(own) => (Anchor::TopRight, own.origin - point(gap, px(0.0))),
                    Place::Middle => (Anchor::TopLeft, Point::default()),
                };
                anchored()
                    .anchor(corner)
                    .position(at)
                    .snap_to_window_with_margin(px(MARGIN))
                    .child(inner)
            };
            all.push(deferred(element).with_priority(1 + at));
        }
        div().when(!all.is_empty(), |own| own.children(all))
    }
}

/// Opens a menu, from anywhere in the window.
pub fn open_menu(
    floats: &Entity<Floats>,
    key: impl Into<SharedString>,
    place: Place,
    window: &mut Window,
    cx: &mut App,
    build: impl FnOnce(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
) {
    floats.update(cx, |floats, cx| floats.menu(key, place, window, cx, build));
}

/// A window's floats.
pub fn floats(cx: &mut App) -> Entity<Floats> {
    cx.new(|_| Floats::new())
}

#[cfg(test)]
#[path = "floats_tests.rs"]
mod tests;
