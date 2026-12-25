//
//  Zoba
//  linux.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What is beside the tabs on Linux: a button for the menus, and the buttons of
//! the window, on the side and in the order the user has them everywhere.
//!
//! Zoba draws them itself, because the tabs are the title bar. Where a window
//! manager puts a bar of its own above them, there are none.

use gpui_kit::{
    AnyElement, App, Context, Decorations, Entity, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _, RenderOnce, Role,
    StatefulInteractiveElement as _, Styled as _, Window, WindowButton, WindowButtonLayout,
    component::menu::PopupMenu, div, px,
};

use crate::{
    keys::menus,
    look::Look,
    ui::{
        Spot,
        floats::{Floats, Place},
        frame, icon, known,
    },
};

/// How large each of the window's buttons is.
const BUTTON: f32 = 26.0;
/// How much is always left to take hold of the window.
const GRIP: f32 = 48.0;
/// How much of the window a menu leaves free.
const FREE: f32 = 64.0;

/// Whether the bar was pressed and may still become a way to move the window.
#[derive(Default)]
struct Held(bool);

/// Lets somebody take hold of the window by an element, make it as large as the
/// screen, and see the menu every window has.
pub(super) fn hold<E: InteractiveElement>(own: E, window: &mut Window, cx: &mut App) -> E {
    let held = window.use_keyed_state("tabs/held", cx, |_, _| Held::default());
    own.on_mouse_down(
        MouseButton::Left,
        window.listener_for(&held, |held, event: &MouseDownEvent, window, _| {
            // The window only moves with the pointer. Otherwise the system would
            // have the second press of a double click.
            held.0 = event.click_count == 1;
            if event.click_count == 2 {
                window.zoom_window();
            }
        }),
    )
    .on_mouse_up(
        MouseButton::Left,
        window.listener_for(&held, |held, _: &MouseUpEvent, _, _| held.0 = false),
    )
    .on_mouse_move(
        window.listener_for(&held, |held, event: &MouseMoveEvent, window, _| {
            let was = std::mem::take(&mut held.0);
            if was && event.pressed_button == Some(MouseButton::Left) {
                window.start_window_move();
            }
        }),
    )
    .on_mouse_down(MouseButton::Right, |event, window, _| {
        window.show_window_menu(event.position);
    })
}

/// What comes before the first tab.
#[expect(clippy::unnecessary_wraps, reason = "other systems have nothing here")]
pub(super) fn before(floats: &Entity<Floats>, cx: &App) -> Option<AnyElement> {
    let (floats, spot) = (floats.clone(), Spot::default());
    let mark = spot.mark();
    let look = Look::of(cx);
    // Without a hint, which would lie over the menu.
    let button = known("menus")
        .role(Role::Button)
        .aria_label("Menu")
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(28.0))
        .rounded(px(5.0))
        .text_color(look.mute)
        .hover(|own| own.bg(look.over).text_color(look.text))
        .child(icon("menu", 14.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .relative()
        .child(mark)
        .on_click(move |_, window, cx| {
            floats.update(cx, |floats, cx| {
                let place = Place::Under(spot.bounds());
                floats.menu("menus", place, window, cx, all);
            });
        });
    let own = div().flex().flex_none().items_center().pr(px(6.0));
    Some(
        own.child(Buttons { is_left: true })
            .child(button)
            .into_any_element(),
    )
}

/// What comes after the last one.
#[expect(clippy::unnecessary_wraps, reason = "other systems have nothing here")]
pub(super) fn after(sign: Option<AnyElement>, _: &Window, _: &App) -> Option<AnyElement> {
    let own = div().flex().flex_1().items_center().justify_end();
    let grip = div().flex_none().w(px(GRIP));
    Some(
        own.child(grip)
            .children(sign)
            .child(Buttons { is_left: false })
            .into_any_element(),
    )
}

/// Every menu inside of one, and at its end what is about Zoba itself.
fn all(menu: PopupMenu, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let mut own = menus().into_iter();
    let zoba = own.next();
    let room = frame(window).size.height - px(FREE);
    let mut menu = menu.min_w(px(200.0));
    for bar in own {
        let at = bar.name.clone();
        menu = menu.submenu(bar.name, window, cx, move |menu, _, _| {
            // It is made again whenever it opens.
            let bar = menus().into_iter().find(|bar| bar.name == at);
            let items = bar.map_or_default(|bar| bar.items);
            fill(menu.scrollable(true).max_h(room), items)
        });
    }
    fill(menu.separator(), zoba.map_or_default(|bar| bar.items))
}

fn fill(menu: PopupMenu, items: Vec<gpui_kit::MenuItem>) -> PopupMenu {
    items.into_iter().fold(menu, |menu, item| match item {
        gpui_kit::MenuItem::Separator => menu.separator(),
        gpui_kit::MenuItem::Action { name, action, .. } => menu.menu(name, action),
        // There are none.
        gpui_kit::MenuItem::Submenu(_) | gpui_kit::MenuItem::SystemMenu(_) => menu,
    })
}

/// The buttons of the window that are on one side.
#[derive(IntoElement)]
struct Buttons {
    is_left: bool,
}

/// Those that are on a side and can do something.
fn on_side(
    layout: WindowButtonLayout,
    is_left: bool,
    can: gpui_kit::WindowControls,
) -> Vec<WindowButton> {
    let side = if is_left { layout.left } else { layout.right };
    side.into_iter()
        .flatten()
        .filter(|own| match own {
            WindowButton::Minimize => can.minimize,
            WindowButton::Maximize => can.maximize,
            WindowButton::Close => true,
        })
        .collect()
}

impl RenderOnce for Buttons {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let own = div().flex().flex_none().items_center().gap(px(4.0));
        if matches!(window.window_decorations(), Decorations::Server) {
            return own;
        }
        let layout = cx
            .button_layout()
            .unwrap_or_else(WindowButtonLayout::linux_default);
        let look = Look::of(cx);
        let is_large = window.is_maximized();
        let buttons = on_side(layout, self.is_left, window.window_controls());
        let own = if self.is_left {
            own.pr(px(if buttons.is_empty() { 0.0 } else { 8.0 }))
        } else {
            own.pr(px(8.0))
        };
        own.children(buttons.into_iter().map(|button| {
            let (id, name, title, size) = match button {
                WindowButton::Minimize => ("minimize", "minus", "Minimize", 14.0),
                WindowButton::Maximize if is_large => ("maximize", "copy", "Restore", 12.0),
                WindowButton::Maximize => ("maximize", "square", "Maximize", 12.0),
                WindowButton::Close => ("close", "x", "Close", 15.0),
            };
            known(id)
                .role(Role::Button)
                .aria_label(title)
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(BUTTON))
                .rounded_full()
                .text_color(look.mute)
                .hover(|own| own.bg(look.over).text_color(look.text))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    match button {
                        WindowButton::Minimize => window.minimize_window(),
                        WindowButton::Maximize => window.zoom_window(),
                        WindowButton::Close => close(window, cx),
                    }
                })
                .child(icon(name, size))
        }))
    }
}

/// Closes the window the way its manager would, so that everything is saved.
fn close(window: &mut Window, cx: &mut App) {
    crate::app::leave_window(cx);
    window.remove_window();
}

#[cfg(test)]
#[path = "linux_tests.rs"]
mod tests;
