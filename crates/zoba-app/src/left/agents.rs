//
//  Zoba
//  agents.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The agents at work, in this design and in others.

use gpui_kit::{
    AnyElement, Context, EventEmitter, FontWeight, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, prelude::FluentBuilder as _, px,
};
use jiff::tz::TimeZone;
use zoba_engine::{Design, Worker};
use zoba_hand::Busy;
use zoba_mcp::Desk;
use zoba_panel::when::when;

use crate::{
    look::{Look, SIDE, paint},
    ui::{known, press},
};

/// How many are seen at once.
const SEEN: f32 = 4.0;

/// Something somebody wants to do with an agent's work.
#[derive(Clone, Debug)]
pub enum Wish {
    /// To see where it works.
    See(Design, Worker),
    /// To take back its last change.
    TakeBack(Design, Worker),
}

/// The agents at work.
pub struct Agents {
    desk: Desk,
    /// The design that is shown in the window.
    front: Option<Design>,
    all: Vec<(Design, Worker)>,
    /// Whether somebody dragged the divider above the list to a chosen height.
    is_sized: bool,
}

impl EventEmitter<Wish> for Agents {}

impl std::fmt::Debug for Agents {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Agents")
            .field("count", &self.all.len())
            .finish_non_exhaustive()
    }
}

impl Agents {
    /// The agents that are connected here.
    #[must_use]
    pub fn new(desk: &Desk) -> Self {
        Self {
            desk: desk.clone(),
            front: None,
            all: Vec::new(),
            is_sized: false,
        }
    }

    /// Whether the list fills a height that somebody dragged it to, or grows
    /// with its rows.
    pub fn set_sized(&mut self, is_sized: bool, cx: &mut Context<Self>) {
        if self.is_sized != is_sized {
            self.is_sized = is_sized;
            cx.notify();
        }
    }

    /// Says which design is shown in the window.
    pub fn show(&mut self, front: Option<Design>, cx: &mut Context<Self>) {
        self.front = front;
        self.refresh(cx);
    }

    /// Looks again who is at work.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let designs = self.desk.engine().designs();
        let mut all: Vec<(Design, Worker)> = Vec::new();
        for design in designs {
            for worker in design.workers() {
                if !worker.who.is_user() {
                    all.push((design.clone(), worker));
                }
            }
        }
        // The order stays the same while they work.
        all.sort_by_cached_key(|(design, worker)| {
            let is_front = self.front.as_ref() == Some(design);
            (!is_front, worker.who.to_string(), design.path())
        });
        self.all = all;
        cx.notify();
    }

    fn draw_agent(
        &self,
        at: usize,
        (design, worker): &(Design, Worker),
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let engine = self.desk.engine();
        let now = engine.now();
        let is_busy = worker.is_busy(now);
        let name = worker.who.to_string();
        let color = paint(Busy::color_of(&name));
        let project = engine.project_of(&worker.who);
        let project = project.as_deref().and_then(std::path::Path::file_name);
        let title = match project {
            Some(project) => format!("{name}, {}", project.to_string_lossy()),
            None => name.clone(),
        };
        let path = design.path();
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        let place = if self.front.as_ref() == Some(design) {
            "this file".to_owned()
        } else {
            file.into_owned()
        };
        let what = if worker.what.is_empty() {
            format!("At work in {place}")
        } else {
            format!("{} in {place}", worker.what)
        };
        let words = if is_busy {
            what
        } else {
            let zone = TimeZone::system();
            format!("{what}, {}", when(worker.at / 1000, now / 1000, &zone))
        };
        let (own, take) = (
            (design.clone(), worker.clone()),
            (design.clone(), worker.clone()),
        );
        known(("agent", at))
            .role(Role::ListItem)
            .aria_label(SharedString::from(format!("{title}: {words}")))
            .flex()
            .flex_none()
            .items_start()
            .gap(px(10.0))
            .px(px(SIDE))
            .py(px(9.0))
            .hover(move |own| own.bg(look.raise))
            .child(
                // Beside the name, which is on the first line.
                div()
                    .size(px(7.0))
                    .mt(px(5.0))
                    .flex_none()
                    .rounded_full()
                    .when(is_busy, |own| own.bg(color))
                    .when(!is_busy, |own| own.border_1().border_color(color)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(SharedString::from(title)),
                            )
                            .child(
                                press::word(("agent/undo", at), "Undo", cx)
                                    .aria_label(format!("Take back the last change of {name}"))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        cx.stop_propagation();
                                        let (design, worker) = take.clone();
                                        cx.emit(Wish::TakeBack(design, worker));
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_color(look.mute)
                            .child(SharedString::from(words)),
                    ),
            )
            .on_click(cx.listener(move |_, _, _, cx| {
                let (design, worker) = own.clone();
                cx.emit(Wish::See(design, worker));
            }))
            .into_any_element()
    }
}

impl Render for Agents {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let all = self.all.clone();
        let rows: Vec<_> = all
            .iter()
            .enumerate()
            .map(|(at, own)| self.draw_agent(at, own, look, cx))
            .collect();
        let count = rows.len();
        let is_connected = !self.desk.engine().agents().is_empty();
        let is_sized = self.is_sized;
        div()
            .flex()
            .flex_col()
            .map(|own| {
                if is_sized {
                    own.flex_1().min_h_0()
                } else {
                    own.flex_none()
                }
            })
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_between()
                    .px(px(SIDE))
                    .pt(px(SIDE))
                    .pb(px(8.0))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Agents at work"),
                    )
                    .child(
                        div()
                            .text_color(look.faint)
                            .child(SharedString::from(count.to_string())),
                    ),
            )
            .child(if rows.is_empty() {
                let words = if is_connected {
                    "Connected, and nothing to do yet"
                } else {
                    "None is connected"
                };
                div()
                    .when(is_sized, |own| own.flex_1().min_h_0().overflow_hidden())
                    .px(px(SIDE))
                    .pb(px(16.0))
                    .text_color(look.faint)
                    .child(words)
                    .into_any_element()
            } else {
                div()
                    .id("agents")
                    .flex()
                    .flex_col()
                    .map(|own| {
                        if is_sized {
                            own.flex_1().min_h_0()
                        } else {
                            own.max_h(px(SEEN * 52.0))
                        }
                    })
                    .pb(px(7.0))
                    .overflow_y_scroll()
                    .children(rows)
                    .into_any_element()
            })
    }
}

#[cfg(test)]
#[path = "agents_tests.rs"]
mod tests;
