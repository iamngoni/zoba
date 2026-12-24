//
//  Zoba
//  window.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The window: tabs, tools, the panels around the canvas, and what everything
//! in the menus does.

mod acts;
mod foot;
mod tabs;
mod tools;

use std::time::Duration;

use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, Window, div,
    prelude::FluentBuilder as _, px,
};
use zoba_draw::Stock;
use zoba_engine::{Design, Event};
use zoba_file::Path;
use zoba_mcp::Desk;

use crate::{
    board::{Board, Said},
    canvas::{self, CanvasView, Easel, Sheet},
    inspector::Inspector,
    left::{self, Agents, Layers, Pages},
    look::{Look, SIZE, Wearing},
    menus,
    ui::{
        floats::{self, Floats, Place, open_menu},
        known,
    },
};

/// How wide the panel on the left is.
const LEFT: f32 = 252.0;
/// How wide the panel on the right is.
const RIGHT: f32 = 276.0;
/// How long a message stays.
const READ: Duration = Duration::from_secs(6);

/// How the canvas of a window is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawn {
    /// By the graphics card, as fast as the screen can show it.
    Live,
    /// As pictures, for windows that nobody sees.
    Still,
    /// Not at all.
    Blind,
}

/// Something the window says for a moment.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Message {
    words: SharedString,
    is_bad: bool,
    number: usize,
}

/// The window.
pub struct Shell {
    desk: Desk,
    boards: Vec<(Entity<Board>, [Subscription; 2])>,
    front: Option<usize>,
    canvas: Entity<CanvasView>,
    pages: Entity<Pages>,
    layers: Entity<Layers>,
    agents: Entity<Agents>,
    inspector: Entity<Inspector>,
    floats: Entity<Floats>,
    focus: FocusHandle,
    has_panels: bool,
    message: Option<(Message, Task<()>)>,
    said: usize,
    _watches: Vec<Subscription>,
}

impl std::fmt::Debug for Shell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shell")
            .field("boards", &self.boards.len())
            .field("front", &self.front)
            .finish_non_exhaustive()
    }
}

impl Focusable for Shell {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Shell {
    /// A window without designs.
    pub fn new(desk: &Desk, drawn: Drawn, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let stock: Stock = desk.studio().stock().clone();
        let canvas = cx.new(|cx| match drawn {
            Drawn::Live => CanvasView::new(&stock, window, cx),
            Drawn::Still => {
                let sheet = Sheet::default();
                CanvasView::on(Easel::still(&stock, sheet.clone()), sheet, window, cx)
            }
            Drawn::Blind => CanvasView::on(Easel::Blind, Sheet::default(), window, cx),
        });
        let home = canvas.focus_handle(cx);
        let floats = floats::floats(cx);
        let pages = cx.new(|cx| Pages::new(floats.clone(), window, cx));
        let layers = cx.new(|cx| Layers::new(floats.clone(), window, cx));
        let agents = cx.new(|_| Agents::new(desk));
        let inspector = cx.new(|cx| Inspector::new(floats.clone(), home, window, cx));
        let watches = vec![
            cx.subscribe_in(&canvas, window, Self::canvas_wishes),
            cx.subscribe_in(
                &pages,
                window,
                |shell, _, _: &left::PagesLeave, window, cx| {
                    shell.go_home(window, cx);
                },
            ),
            cx.subscribe_in(
                &layers,
                window,
                |shell, _, _: &left::LayersLeave, window, cx| shell.go_home(window, cx),
            ),
            cx.subscribe_in(&agents, window, Self::agents_wish),
            cx.subscribe_in(&inspector, window, Self::cells_wish),
            cx.observe_global::<Wearing>(|_, cx| cx.notify()),
        ];
        Self {
            desk: desk.clone(),
            boards: Vec::new(),
            front: None,
            canvas,
            pages,
            layers,
            agents,
            inspector,
            floats,
            focus: cx.focus_handle(),
            has_panels: true,
            message: None,
            said: 0,
            _watches: watches,
        }
    }

    /// The design that is shown.
    #[must_use]
    pub fn board(&self) -> Option<&Entity<Board>> {
        self.front
            .and_then(|at| self.boards.get(at))
            .map(|(board, _)| board)
    }

    /// The canvas.
    #[must_use]
    pub const fn canvas(&self) -> &Entity<CanvasView> {
        &self.canvas
    }

    /// Everything that floats.
    #[must_use]
    pub const fn floats(&self) -> &Entity<Floats> {
        &self.floats
    }

    /// The panel on the right.
    #[must_use]
    pub const fn inspector(&self) -> &Entity<Inspector> {
        &self.inspector
    }

    /// The list of layers.
    #[must_use]
    pub const fn layers(&self) -> &Entity<Layers> {
        &self.layers
    }

    /// The canvas gets the keyboard.
    pub fn go_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let home = if self.board().is_some() {
            self.canvas.focus_handle(cx)
        } else {
            self.focus.clone()
        };
        window.focus(&home, cx);
    }

    /// Shows a design that is open, in a tab of its own.
    pub fn show(&mut self, design: Design, window: &mut Window, cx: &mut Context<Self>) {
        let is_it = |(board, _): &(Entity<Board>, _)| *board.read(cx).design() == design;
        let at = self.boards.iter().position(is_it);
        let at = at.unwrap_or_else(|| {
            let board = cx.new(|cx| Board::new(&self.desk, design, cx));
            let watches = [
                cx.subscribe_in(&board, window, Self::board_said),
                cx.observe(&board, |_, _, cx| cx.notify()),
            ];
            self.boards.push((board, watches));
            self.boards.len() - 1
        });
        self.turn_to(at, window, cx);
    }

    /// Goes to a tab.
    pub fn turn_to(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.front = (at < self.boards.len()).then_some(at);
        self.floats
            .update(cx, |floats, cx| floats.close_all(window, cx));
        let board = self.board().cloned();
        let design = board.as_ref().map(|board| board.read(cx).design().clone());
        self.desk.engine().set_front(design.as_ref());
        self.canvas
            .update(cx, |canvas, cx| canvas.show(board.clone(), cx));
        self.pages
            .update(cx, |pages, cx| pages.show(board.clone(), cx));
        self.layers
            .update(cx, |layers, cx| layers.show(board.clone(), cx));
        self.agents.update(cx, |agents, cx| agents.show(design, cx));
        self.inspector
            .update(cx, |inspector, cx| inspector.show(board, cx));
        self.go_home(window, cx);
        cx.notify();
    }

    /// Something happened to one of the designs.
    pub fn hear(&mut self, event: &Event, window: &mut Window, cx: &mut Context<Self>) {
        let own = |design: &Design, cx: &App| {
            let is_it = |(board, _): &&(Entity<Board>, _)| board.read(cx).design() == design;
            self.boards.iter().find(is_it).map(|(own, _)| own.clone())
        };
        match event {
            Event::Changed { design, .. } | Event::Linked(design) => {
                if let Some(board) = own(design, cx) {
                    board.update(cx, Board::catch_up);
                }
            }
            Event::Working(design) => {
                if let Some(board) = own(design, cx) {
                    board.update(cx, Board::look_who_works);
                }
                self.agents.update(cx, Agents::refresh);
                cx.notify();
            }
            Event::Joined(_) | Event::Left(_) => self.agents.update(cx, Agents::refresh),
            Event::Opened(_) | Event::Closed(_) => {
                self.agents.update(cx, Agents::refresh);
                cx.notify();
            }
            Event::Saved(_) | Event::Moved(_) => cx.notify(),
            Event::Trouble(design) => {
                if let Some(board) = own(design, cx) {
                    self.tell_troubles(&board, cx);
                }
                cx.notify();
            }
            Event::Selected(_) => {}
        }
        let _ = window;
    }

    /// Says what has gone wrong with a design.
    fn tell_troubles(&mut self, board: &Entity<Board>, cx: &mut Context<Self>) {
        let (title, troubles) = {
            let board = board.read(cx);
            (board.title(), board.design().troubles())
        };
        if let Some(first) = troubles.first() {
            self.say(format!("{title}: {first}."), true, cx);
        }
    }

    /// Says something for a moment.
    pub fn say(&mut self, words: impl Into<SharedString>, is_bad: bool, cx: &mut Context<Self>) {
        self.said += 1;
        let number = self.said;
        let message = Message {
            words: words.into(),
            is_bad,
            number,
        };
        let gone = cx.spawn(async move |shell, cx| {
            cx.background_executor().timer(READ).await;
            let done = shell.update(cx, |shell: &mut Self, cx| {
                let is_it = |(own, _): &(Message, _)| own.number == number;
                if shell.message.as_ref().is_some_and(is_it) {
                    shell.message = None;
                    cx.notify();
                }
            });
            // The window may be gone by now.
            done.ok();
        });
        self.message = Some((message, gone));
        cx.notify();
    }

    fn board_said(
        &mut self,
        board: &Entity<Board>,
        said: &Said,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match said {
            Said::Told(words) => self.say(words.clone(), false, cx),
            Said::Refused(words) => self.say(words.clone(), true, cx),
            Said::Name(id) => {
                let path = Path::from(*id);
                self.layers
                    .update(cx, |layers, cx| layers.begin_to_name(&path, window, cx));
            }
            Said::Comment { .. } | Said::Read(_) => {}
        }
        let _ = board;
    }

    fn canvas_wishes(
        &mut self,
        _: &Entity<CanvasView>,
        wish: &canvas::Wish,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match wish {
            canvas::Wish::Menu(at) => {
                let Some(board) = self.board().cloned() else {
                    return;
                };
                let floats = self.floats.clone();
                let place = Place::At(*at);
                window.defer(cx, move |window, cx| {
                    open_menu(&floats, "canvas", place, window, cx, move |menu, _, cx| {
                        menus::layers(menu, board.read(cx).hand())
                    });
                });
            }
            canvas::Wish::Pressed => {}
        }
    }

    fn agents_wish(
        &mut self,
        _: &Entity<Agents>,
        wish: &left::AgentsWish,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match wish {
            left::AgentsWish::See(design, worker) => {
                self.show(design.clone(), window, cx);
                let Some(board) = self.board().cloned() else {
                    return;
                };
                if let Some(id) = worker.on.first() {
                    let path = Path::from(*id);
                    board.update(cx, |board, cx| {
                        if let Some(page) = board.doc().page_of(*id) {
                            board.turn_to(page, cx);
                        }
                        board.with(cx, |hand| hand.bring_into_view(&path));
                    });
                }
            }
            left::AgentsWish::TakeBack(design, worker) => {
                let is_it = |(board, _): &&(Entity<Board>, _)| board.read(cx).design() == design;
                let own = self.boards.iter().find(is_it).map(|(own, _)| own.clone());
                match own {
                    Some(board) => {
                        board.update(cx, |board, cx| board.take_back(&worker.who, cx));
                    }
                    None => {
                        design.take_back(&zoba_engine::Author::User, &worker.who);
                    }
                }
            }
        }
    }

    fn cells_wish(
        &mut self,
        _: &Entity<Inspector>,
        wish: &crate::cells::Wish,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match wish {
            crate::cells::Wish::Leave => self.go_home(window, cx),
            crate::cells::Wish::Paint(..) | crate::cells::Wish::Color(..) => {}
        }
    }

    fn draw_left(&self, look: &'static Look) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(LEFT))
            .h_full()
            .bg(look.panel)
            .border_r_1()
            .border_color(look.line)
            .child(self.pages.clone())
            .child(div().h(px(1.0)).flex_none().mt(px(10.0)).bg(look.line))
            .child(self.layers.clone())
            .child(self.agents.clone())
            .into_any_element()
    }

    fn draw_right(&self, look: &'static Look) -> AnyElement {
        div()
            .flex_none()
            .w(px(RIGHT))
            .h_full()
            .bg(look.panel)
            .border_l_1()
            .border_color(look.line)
            .child(self.inspector.clone())
            .into_any_element()
    }

    /// What the window says for a moment, over the canvas.
    fn draw_message(&self, look: &'static Look) -> Option<AnyElement> {
        let (message, _) = self.message.as_ref()?;
        let own = div()
            .absolute()
            .bottom_4()
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                known("message")
                    .role(gpui_kit::Role::Alert)
                    .aria_label(message.words.clone())
                    .max_w(px(560.0))
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(9.0))
                    .bg(look.raise)
                    .border_1()
                    .border_color(if message.is_bad { look.bad } else { look.line })
                    .shadow_lg()
                    .text_color(look.text)
                    .child(message.words.clone()),
            );
        Some(own.into_any_element())
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let has_panels = self.has_panels && self.board().is_some();
        let floats = self.floats.clone();
        let own = div()
            .id("zoba")
            .key_context("Zoba")
            .track_focus(&self.focus)
            .capture_any_mouse_down(move |_, _, cx| {
                floats.update(cx, |floats, _| floats.pressed());
            })
            .flex()
            .flex_col()
            .size_full()
            .bg(look.chrome)
            .text_color(look.text)
            .text_size(px(SIZE))
            .line_height(px(SIZE * 1.35));
        Self::hear_actions(own, cx)
            .child(self.draw_tabs(look, window, cx))
            .child(self.draw_tools(look, cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .when(has_panels, |own| own.child(self.draw_left(look)))
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(self.canvas.clone())
                            .children(self.draw_message(look)),
                    )
                    .when(has_panels, |own| own.child(self.draw_right(look))),
            )
            .child(self.draw_foot(look, cx))
            .child(self.floats.clone())
    }
}

#[cfg(test)]
#[path = "window_tests.rs"]
mod tests;
