//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What is beside the tabs on Windows: a button for the menus, a place to take
//! hold of the window, and the three buttons every window has.
//!
//! Windows is told where all of that is, and does the rest: moving, the menu of
//! the window, and the places it offers when the pointer rests on the middle
//! button.

use gpui_kit::{
    AnyElement, App, Context, Entity, Hsla, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, Role, StatefulInteractiveElement as _, Styled as _, Window,
    WindowControlArea, component::menu::PopupMenu, div, point, px, rgb, white,
};

use super::TALL;
use crate::{
    app::system::BEFORE_TABS,
    keys::menus,
    look::Look,
    ui::{
        floats::{Floats, Place},
        icon, known,
    },
};

/// How wide each of the three buttons is, which is the same in every window.
const WIDE: f32 = 46.0;
/// How much is always left to take hold of the window.
const GRIP: f32 = 48.0;
/// How much of the window a menu leaves free.
const FREE: f32 = 64.0;

/// What comes before the first tab: a button for all the menus.
#[expect(clippy::unnecessary_wraps, reason = "other systems have nothing here")]
pub(super) fn before(floats: &Entity<Floats>, cx: &App) -> Option<AnyElement> {
    let floats = floats.clone();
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
        .on_click(move |_, window, cx| {
            floats.update(cx, |floats, cx| {
                let place = Place::At(point(px(BEFORE_TABS), px(TALL)));
                floats.menu("menus", place, window, cx, all);
            });
        });
    let own = div().flex().flex_none().items_center().pr(px(6.0));
    Some(own.child(button).into_any_element())
}

/// Every menu inside of one, and at its end what is about Zoba itself.
fn all(menu: PopupMenu, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let mut own = menus().into_iter();
    let zoba = own.next();
    let room = window.viewport_size().height - px(FREE);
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

/// What comes after the last one.
#[expect(clippy::unnecessary_wraps, reason = "other systems have nothing here")]
pub(super) fn after(sign: Option<AnyElement>, window: &Window, cx: &App) -> Option<AnyElement> {
    let look = Look::of(cx);
    let (middle, title) = if window.is_maximized() {
        ("copy", "Restore")
    } else {
        ("square", "Maximize")
    };
    // The one every window has for closing.
    let red: Hsla = rgb(0x00C4_2B1C).into();
    let button =
        |id: &'static str, name, title: &'static str, size, area, paper: Hsla, ink: Hsla| {
            known(id)
                .role(Role::Button)
                .aria_label(title)
                // Windows asks what is right there, and that isn't the bar.
                .occlude()
                .window_control_area(area)
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .w(px(WIDE))
                .h(px(TALL - 1.0))
                .text_color(look.mute)
                .hover(move |own| own.bg(paper).text_color(ink))
                .child(icon(name, size))
        };
    let (over, text) = (look.over, look.text);
    let own = div()
        .flex()
        .flex_1()
        .child(
            div()
                .id("grip")
                .flex_1()
                .min_w(px(GRIP))
                .h_full()
                .window_control_area(WindowControlArea::Drag),
        )
        .children(sign)
        .child(button(
            "minimize",
            "minus",
            "Minimize",
            14.0,
            WindowControlArea::Min,
            over,
            text,
        ))
        .child(button(
            "maximize",
            middle,
            title,
            12.0,
            WindowControlArea::Max,
            over,
            text,
        ))
        .child(button(
            "close",
            "x",
            "Close",
            15.0,
            WindowControlArea::Close,
            red,
            white(),
        ));
    Some(own.into_any_element())
}

#[cfg(test)]
#[path = "windows_tests.rs"]
mod tests;
