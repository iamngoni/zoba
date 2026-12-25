//
//  Zoba
//  tabs.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The tabs at the top, one for each design.

#[cfg_attr(target_os = "macos", path = "tabs/mac.rs")]
#[cfg_attr(target_os = "linux", path = "tabs/linux.rs")]
#[cfg_attr(windows, path = "tabs/windows.rs")]
mod system;

#[cfg(not(target_os = "linux"))]
use gpui_kit::MouseDownEvent;
use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    div, prelude::FluentBuilder as _, px,
};
use zoba_hand::Busy;

use super::Shell;
use crate::{
    app::system::BEFORE_TABS,
    keys::NewDesign,
    look::{Look, paint},
    ui::{icon, known, press, tip::tip},
};

/// How tall the tabs are.
pub const TALL: f32 = 40.0;

/// How tall one of them is. The line under them doesn't go under the one in
/// front.
const fn tall(is_front: bool) -> f32 {
    if is_front { TALL } else { TALL - 1.0 }
}

impl Shell {
    pub(super) fn draw_tabs(
        &self,
        look: &'static Look,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let now = self.desk.engine().now();
        let mut tabs = Vec::new();
        for (at, (board, _)) in self.boards.iter().enumerate() {
            let board = board.read(cx);
            let worker = board
                .workers()
                .iter()
                .find(|own| !own.who.is_user() && own.is_busy(now));
            let dot = worker.map(|own| paint(Busy::color_of(&own.who.to_string())));
            let title = board.title();
            tabs.push(self.draw_tab(at, title, dot, look, cx));
        }
        let start = if window.is_fullscreen() {
            12.0
        } else {
            BEFORE_TABS
        };
        // A border would go over the tab in front.
        let line = div()
            .absolute()
            .bottom_0()
            .left_0()
            .right_0()
            .h(px(1.0))
            .bg(look.line);
        let bar = div()
            .id("tabs")
            .relative()
            .flex()
            .flex_none()
            .h(px(TALL))
            .pl(px(start))
            .bg(look.chrome)
            .child(line);
        #[cfg(target_os = "linux")]
        let bar = system::hold(bar, window, cx);
        #[cfg(not(target_os = "linux"))]
        let bar = bar.on_mouse_down(MouseButton::Left, |event: &MouseDownEvent, window, _| {
            if event.click_count > 1 {
                window.titlebar_double_click();
            } else {
                window.start_window_move();
            }
        });
        bar.children(system::before(&self.floats, cx))
            .child(self.draw_home(look, cx))
            .children(tabs)
            .child(
                div().flex().items_center().pl(px(8.0)).child(
                    press::small("new", "plus", "A new design", cx)
                        .size(px(24.0))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(|_, window, cx| {
                            window.dispatch_action(Box::new(NewDesign), cx);
                        }),
                ),
            )
            .children(system::after(self.draw_update(cx), window, cx))
            .into_any_element()
    }

    /// The tab of the start screen, which is always there.
    fn draw_home(&self, look: &'static Look, cx: &mut Context<Self>) -> AnyElement {
        let is_front = self.front.is_none();
        known("tab/home")
            .role(Role::Tab)
            .aria_label("Home")
            .aria_selected(is_front)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(px(TALL))
            .h(px(tall(is_front)))
            .border_l_1()
            .border_r_1()
            .border_color(look.line)
            .text_color(if is_front { look.text } else { look.mute })
            .when(is_front, |own| own.bg(look.panel))
            .when(!is_front, |own| {
                own.hover(move |own| own.text_color(look.text))
                    .tooltip(tip("Home", None))
            })
            .child(icon("house", 15.0))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|shell, _, window, cx| {
                    cx.stop_propagation();
                    shell.turn_home(window, cx);
                }),
            )
            .into_any_element()
    }

    fn draw_tab(
        &self,
        at: usize,
        title: SharedString,
        dot: Option<gpui_kit::Hsla>,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_front = self.front == Some(at);
        let id = SharedString::from(format!("tab/{at}"));
        known(id.clone())
            .group(id.clone())
            .role(Role::Tab)
            .aria_label(title.clone())
            .aria_selected(is_front)
            .relative()
            .flex()
            .min_w_0()
            .max_w(px(240.0))
            .items_center()
            .gap(px(8.0))
            .h(px(tall(is_front)))
            .px(px(16.0))
            .border_r_1()
            .border_color(look.line)
            .text_color(if is_front { look.text } else { look.mute })
            .when(is_front, |own| own.bg(look.panel))
            .when(!is_front, |own| {
                own.hover(move |own| own.text_color(look.text))
            })
            .child(div().min_w_0().truncate().child(title))
            .children(dot.map(|dot| div().flex_none().size(px(7.0)).rounded_full().bg(dot)))
            .child(
                press::small(
                    SharedString::from(format!("tab/{at}/close")),
                    "x",
                    "Close",
                    cx,
                )
                .absolute()
                .right(px(2.0))
                .size(px(16.0))
                .bg(if is_front { look.panel } else { look.chrome })
                .invisible()
                .group_hover(id, gpui_kit::Styled::visible)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |shell, _, window, cx| {
                    cx.stop_propagation();
                    shell.close(at, window, cx);
                })),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |shell, _, window, cx| {
                    cx.stop_propagation();
                    if shell.front != Some(at) {
                        shell.turn_to(at, window, cx);
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(move |shell, _, window, cx| shell.close(at, window, cx)),
            )
            .into_any_element()
    }
}
