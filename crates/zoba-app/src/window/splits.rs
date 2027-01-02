//
//  Zoba
//  splits.rs
//
//  Created by Ngonidzashe Mangudya on 02/01/2027.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Dragging the dividers of the main window to resize its panels and sections.

use gpui_kit::{
    AnyElement, Context, IntoElement as _, MouseDownEvent, ParentElement as _, Styled as _, Window,
    div, prelude::FluentBuilder as _, px,
};

use super::{Shell, tabs};
use crate::{
    look::Look,
    settings,
    ui::{
        Spot,
        follow::Dragged,
        frame,
        split::{self, Panels, Way},
    },
};

/// How tall the strips above and below the panels are together: tabs (40),
/// tools (42), and foot (30).
const CHROME: f32 = tabs::TALL + 42.0 + 30.0;

/// Which divider of the main window is being dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Edge {
    /// Between the left panel and the canvas.
    Left,
    /// Between the canvas and the right panel.
    Right,
    /// Between pages and layers.
    Pages,
    /// Between layers and agents.
    Agents,
}

impl Edge {
    const fn way(self) -> Way {
        match self {
            Self::Left | Self::Right => Way::Across,
            Self::Pages | Self::Agents => Way::Down,
        }
    }
}

/// A divider drag that is under way.
#[derive(Clone, Copy, Debug)]
struct Drag {
    edge: Edge,
    start_size: f32,
    start_pos: f32,
}

/// The sizes of the window's panels and any resize drag in progress.
#[derive(Debug, Default)]
pub(super) struct State {
    panels: Panels,
    drag: Option<Drag>,
    /// Where the pages section was drawn on the last frame.
    pages: Spot,
    /// Where the agents section was drawn on the last frame.
    agents: Spot,
}

impl State {
    pub(super) fn new(panels: Panels) -> Self {
        Self {
            panels,
            ..Self::default()
        }
    }

    pub(super) fn active(&self) -> Option<Edge> {
        self.drag.map(|drag| drag.edge)
    }

    pub(super) fn active_way(&self) -> Option<Way> {
        self.drag.map(|drag| drag.edge.way())
    }
}

impl Shell {
    /// How wide the left and right panels are right now.
    pub(super) fn panel_widths(&self, window: &Window) -> (f32, f32) {
        let wide = f32::from(frame(window).size.width);
        split::sides(self.splits.panels.left, self.splits.panels.right, wide)
    }

    /// How tall the column of the left panel is right now.
    fn left_tall(window: &Window) -> f32 {
        (f32::from(frame(window).size.height) - CHROME).max(0.0)
    }

    /// How tall the pages and agents sections are right now, or `None` when
    /// they fit what is inside.
    pub(super) fn column_heights(&self, window: &Window) -> (Option<f32>, Option<f32>) {
        let pages_now = f32::from(self.splits.pages.bounds().size.height);
        let agents_now = f32::from(self.splits.agents.bounds().size.height);
        split::column(
            self.splits.panels.pages,
            self.splits.panels.agents,
            pages_now,
            agents_now,
            Self::left_tall(window),
        )
    }

    /// Starts dragging a divider, or resets it to its usual size on a double
    /// click.
    pub(super) fn press_split(
        &mut self,
        edge: Edge,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.click_count >= 2 {
            self.reset_split(edge, cx);
            return;
        }
        let (left_w, right_w) = self.panel_widths(window);
        let (pages_h, agents_h) = self.column_heights(window);
        let start_size = match edge {
            Edge::Left => left_w,
            Edge::Right => right_w,
            Edge::Pages => pages_h.unwrap_or_else(|| {
                f32::from(self.splits.pages.bounds().size.height).max(split::PAGES_MIN)
            }),
            Edge::Agents => agents_h.unwrap_or_else(|| {
                f32::from(self.splits.agents.bounds().size.height).max(split::AGENTS_MIN)
            }),
        };
        let start_pos = match edge.way() {
            Way::Across => f32::from(event.position.x),
            Way::Down => f32::from(event.position.y),
        };
        self.splits.drag = Some(Drag {
            edge,
            start_size,
            start_pos,
        });
        cx.notify();
    }

    /// Follows the pointer while a divider is dragged.
    pub(super) fn drag_split(
        &mut self,
        dragged: Dragged,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match dragged {
            Dragged::Done => {
                if self.splits.drag.take().is_some() {
                    self.keep_panels(cx);
                    cx.notify();
                }
            }
            Dragged::To(at, _) => {
                let Some(drag) = self.splits.drag else {
                    return;
                };
                match drag.edge {
                    Edge::Left => {
                        let wide = f32::from(frame(window).size.width);
                        let (_, right) = self.panel_widths(window);
                        let max = split::side_max(right, wide, split::LEFT_MIN, split::LEFT_MAX);
                        let next = split::moved(
                            drag.start_size,
                            drag.start_pos,
                            f32::from(at.x),
                            1.0,
                            split::LEFT_MIN,
                            max,
                        );
                        self.splits.panels.left = Some(next);
                    }
                    Edge::Right => {
                        let wide = f32::from(frame(window).size.width);
                        let (left, _) = self.panel_widths(window);
                        let max = split::side_max(left, wide, split::RIGHT_MIN, split::RIGHT_MAX);
                        let next = split::moved(
                            drag.start_size,
                            drag.start_pos,
                            f32::from(at.x),
                            -1.0,
                            split::RIGHT_MIN,
                            max,
                        );
                        self.splits.panels.right = Some(next);
                    }
                    Edge::Pages => {
                        let tall = Self::left_tall(window);
                        let agents_now = self
                            .column_heights(window)
                            .1
                            .unwrap_or_else(|| f32::from(self.splits.agents.bounds().size.height));
                        let max = split::section_max(agents_now, tall, split::PAGES_MIN);
                        let next = split::moved(
                            drag.start_size,
                            drag.start_pos,
                            f32::from(at.y),
                            1.0,
                            split::PAGES_MIN,
                            max,
                        );
                        self.splits.panels.pages = Some(next);
                        self.pages.update(cx, |pages, cx| pages.set_sized(true, cx));
                    }
                    Edge::Agents => {
                        let tall = Self::left_tall(window);
                        let pages_now = self
                            .column_heights(window)
                            .0
                            .unwrap_or_else(|| f32::from(self.splits.pages.bounds().size.height));
                        let max = split::section_max(pages_now, tall, split::AGENTS_MIN);
                        let next = split::moved(
                            drag.start_size,
                            drag.start_pos,
                            f32::from(at.y),
                            -1.0,
                            split::AGENTS_MIN,
                            max,
                        );
                        self.splits.panels.agents = Some(next);
                        self.agents
                            .update(cx, |agents, cx| agents.set_sized(true, cx));
                    }
                }
                cx.notify();
            }
        }
    }

    fn reset_split(&mut self, edge: Edge, cx: &mut Context<Self>) {
        self.splits.drag = None;
        match edge {
            Edge::Left => self.splits.panels.left = None,
            Edge::Right => self.splits.panels.right = None,
            Edge::Pages => {
                self.splits.panels.pages = None;
                self.pages
                    .update(cx, |pages, cx| pages.set_sized(false, cx));
            }
            Edge::Agents => {
                self.splits.panels.agents = None;
                self.agents
                    .update(cx, |agents, cx| agents.set_sized(false, cx));
            }
        }
        self.keep_panels(cx);
        cx.notify();
    }

    fn keep_panels(&self, cx: &mut Context<Self>) {
        let own = self.splits.panels;
        settings::change(cx, |kept| {
            kept.panels.left = own.left;
            kept.panels.right = own.right;
            kept.panels.pages = own.pages;
            kept.panels.agents = own.agents;
        });
    }

    /// The panel on the left: pages, layers, and agents, with draggable
    /// dividers between them.
    pub(super) fn draw_left(
        &self,
        wide: f32,
        look: &'static Look,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (pages_h, agents_h) = self.column_heights(window);
        let active = self.splits.active();
        let pages_line = split::line(
            "split/pages",
            "Resize pages and layers",
            active == Some(Edge::Pages),
            look,
            cx.listener(|shell, event, window, cx| {
                shell.press_split(Edge::Pages, event, window, cx);
            }),
        );
        let agents_line = split::line(
            "split/agents",
            "Resize layers and agents",
            active == Some(Edge::Agents),
            look,
            cx.listener(|shell, event, window, cx| {
                shell.press_split(Edge::Agents, event, window, cx);
            }),
        );
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(wide))
            .h_full()
            .bg(look.panel)
            .border_r_1()
            .border_color(look.line)
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .when_some(pages_h, |own, h| own.h(px(h)))
                    .child(self.splits.pages.mark())
                    .child(self.pages.clone()),
            )
            .child(pages_line)
            .child(self.layers.clone())
            .child(agents_line)
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .when_some(agents_h, |own, h| own.h(px(h)))
                    .child(self.splits.agents.mark())
                    .child(self.agents.clone()),
            )
            .into_any_element()
    }

    /// The panel on the right.
    pub(super) fn draw_right(&self, wide: f32, look: &'static Look) -> AnyElement {
        div()
            .flex_none()
            .w(px(wide))
            .h_full()
            .bg(look.panel)
            .border_l_1()
            .border_color(look.line)
            .child(self.inspector.clone())
            .into_any_element()
    }

    /// The grab strip on the edge of the left panel, laid over the canvas so
    /// the canvas can't steal the pointer from it.
    pub(super) fn draw_left_handle(
        &self,
        wide: f32,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        split::handle(
            "split/left",
            "Resize left panel",
            Way::Across,
            self.splits.active() == Some(Edge::Left),
            look,
            cx.listener(|shell, event, window, cx| {
                shell.press_split(Edge::Left, event, window, cx);
            }),
        )
        .absolute()
        .top_0()
        .bottom_0()
        .left(px(wide - 1.0 - split::HALF))
        .w(px(split::GRIP))
        .into_any_element()
    }

    /// The grab strip on the edge of the right panel.
    pub(super) fn draw_right_handle(
        &self,
        wide: f32,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        split::handle(
            "split/right",
            "Resize right panel",
            Way::Across,
            self.splits.active() == Some(Edge::Right),
            look,
            cx.listener(|shell, event, window, cx| {
                shell.press_split(Edge::Right, event, window, cx);
            }),
        )
        .absolute()
        .top_0()
        .bottom_0()
        .right(px(wide - 1.0 - split::HALF))
        .w(px(split::GRIP))
        .into_any_element()
    }
}

#[cfg(test)]
#[path = "splits_tests.rs"]
mod tests;
