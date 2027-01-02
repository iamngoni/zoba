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
mod ago;
mod cards;
mod clip;
mod exports;
pub(crate) mod files;
mod finding;
mod foot;
mod life;
mod news;
mod picks;
mod playing;
mod prefs;
mod remarks;
mod splits;
mod tabs;
mod tools;
mod update;
mod ways;
mod web;

use std::{collections::HashMap, rc::Rc, sync::Arc, time::Duration};

use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, EntityId, ExternalPaths,
    FocusHandle, Focusable, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    Point, Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription,
    Task, Window, div, prelude::FluentBuilder as _, px,
};
use zoba_draw::Stock;
use zoba_engine::{Author, Design, Event};
use zoba_file::Path;
use zoba_hand::Remark;
use zoba_mcp::Desk;

use crate::{
    board::{Board, Said},
    canvas::{self, CanvasView, Easel, Sheet},
    cells::Wish,
    connect::{Connect, Told},
    home::Home,
    inspector::Inspector,
    left::{self, Agents, Layers, Pages},
    look::{Look, SIZE, Wearing},
    menus, paintbox,
    pick::Carried,
    settings,
    ui::{
        Known, Spot,
        floats::{self, Floats, Place, open_menu},
        follow::follow,
        frame, known, press, split,
    },
    updates::Updater,
};

/// How long a message stays.
const READ: Duration = Duration::from_secs(6);
/// How long when there is something to do about it.
const DECIDE: Duration = Duration::from_secs(12);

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
struct Message {
    words: SharedString,
    is_bad: bool,
    /// What can be done about it.
    offer: Option<Offer>,
    number: usize,
    /// Takes it away after a while.
    gone: Option<Task<()>>,
}

/// What a button in a message does.
type Does = Rc<dyn Fn(&mut Window, &mut App)>;

/// Something that somebody may want to do next.
struct Offer {
    title: &'static str,
    does: Does,
}

impl Offer {
    fn new(title: &'static str, does: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        Self {
            title,
            does: Rc::new(does),
        }
    }
}

/// Where the buttons of the strips are that open something.
#[derive(Debug, Default)]
struct Strip {
    icons: Spot,
    parts: Spot,
    export: Spot,
    update: Spot,
}

/// A design's board, and what is heard of it.
type Tab = (Entity<Board>, [Subscription; 2]);

/// The window.
pub struct Shell {
    desk: Desk,
    boards: Vec<Tab>,
    /// The tab that is shown. Without one it is the start screen.
    front: Option<usize>,
    /// The design that was shown before somebody went to the start screen.
    behind: Option<EntityId>,
    canvas: Entity<CanvasView>,
    pages: Entity<Pages>,
    layers: Entity<Layers>,
    agents: Entity<Agents>,
    inspector: Entity<Inspector>,
    pub(crate) home: Entity<Home>,
    connect: Entity<Connect>,
    floats: Entity<Floats>,
    /// What is open about a comment.
    remark: Option<remarks::Open>,
    strip: Strip,
    splits: splits::State,
    focus: FocusHandle,
    has_panels: bool,
    /// Whether it fills the display only while a page is played.
    is_filled: bool,
    message: Option<Message>,
    /// What takes a while and goes on beside everything else, the latest last.
    going: Vec<web::Going>,
    said: usize,
    /// The web page that somebody asked for last.
    address: String,
    /// What a copied layer looks like.
    look: Option<String>,
    /// Which version of a design has a cover, and when that was made.
    covered: HashMap<EntityId, (u64, i64)>,
    /// What went from the start screen, the latest last.
    gone: Vec<cards::Gone>,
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
        let keyboard = canvas.focus_handle(cx);
        let floats = floats::floats(cx);
        let connect = cx.new(|_| Connect::default());
        let home = cx.new(|cx| {
            let mut home = Home::new(desk, connect.clone(), floats.clone(), window, cx);
            home.refresh(cx);
            home
        });
        let panels = settings::of(cx).panels;
        let pages = cx.new(|cx| {
            let mut own = Pages::new(floats.clone(), window, cx);
            own.set_sized(panels.pages.is_some(), cx);
            own
        });
        let layers = cx.new(|cx| Layers::new(floats.clone(), window, cx));
        let agents = cx.new(|cx| {
            let mut own = Agents::new(desk);
            own.set_sized(panels.agents.is_some(), cx);
            own
        });
        let inspector = cx.new(|cx| Inspector::new(desk, floats.clone(), keyboard, window, cx));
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
            cx.subscribe_in(&floats, window, Self::float_closed),
            cx.subscribe_in(&home, window, Self::home_wish),
            cx.subscribe(&connect, |shell, _, Told(words), cx| {
                shell.say(words.clone(), false, cx);
            }),
            cx.observe_window_bounds(window, |_, window, cx| Self::keep_place(window, cx)),
            cx.observe_global::<Wearing>(|_, cx| cx.notify()),
            cx.observe_global::<Updater>(|_, cx| cx.notify()),
        ];
        // The shortcuts need somebody who has the keyboard.
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            desk: desk.clone(),
            boards: Vec::new(),
            front: None,
            behind: None,
            canvas,
            pages,
            layers,
            agents,
            inspector,
            home,
            connect,
            floats,
            remark: None,
            strip: Strip::default(),
            splits: splits::State::new(panels),
            focus,
            has_panels: true,
            is_filled: false,
            message: None,
            going: Vec::new(),
            said: 0,
            address: String::new(),
            look: None,
            covered: HashMap::new(),
            gone: Vec::new(),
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

    /// Which tab is in front.
    #[must_use]
    pub const fn front(&self) -> Option<usize> {
        self.front
    }

    /// What the tabs say.
    #[must_use]
    pub fn titles(&self, cx: &App) -> Vec<String> {
        let all = self.boards.iter();
        all.map(|(board, _)| board.read(cx).title().to_string())
            .collect()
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
        let at = self.add(design, window, cx);
        self.turn_to(at, window, cx);
    }

    /// Gives a design a tab, unless it has one, and says which that is.
    fn add(&mut self, design: Design, window: &mut Window, cx: &mut Context<Self>) -> usize {
        let is_it = |(board, _): &(Entity<Board>, _)| *board.read(cx).design() == design;
        let at = self.boards.iter().position(is_it);
        at.unwrap_or_else(|| {
            self.hold(&design, window, cx);
            let tab = self.tab(design, window, cx);
            self.boards.push(tab);
            self.boards.len() - 1
        })
    }

    /// Makes a tab, which isn't among the others yet.
    fn tab(&self, design: Design, window: &mut Window, cx: &mut Context<Self>) -> Tab {
        let board = cx.new(|cx| Board::new(&self.desk, design, cx));
        let watches = [
            cx.subscribe_in(&board, window, Self::board_said),
            cx.observe_in(&board, window, |shell, _, window, cx| {
                shell.follow_remark(window, cx);
                shell.settle_playing(window, cx);
                cx.notify();
            }),
        ];
        (board, watches)
    }

    /// Has a design open for the user too. An agent may have opened it, and
    /// when that leaves, it stays.
    fn hold(&self, design: &Design, window: &mut Window, cx: &mut Context<Self>) {
        let (engine, was) = (self.desk.engine().clone(), design.clone());
        let held = cx.background_spawn(async move {
            let now = engine.open(&was.path(), &Author::User);
            now.ok().filter(|now| *now != was).map(|now| (was, now))
        });
        cx.spawn_in(window, async move |shell, cx| {
            let Some((was, now)) = held.await else {
                return;
            };
            let done = shell.update_in(cx, |shell, window, cx| {
                shell.renew(&was, now, window, cx);
            });
            // The window may be gone by now.
            done.ok();
        })
        .detach();
    }

    /// Puts a design in the place of one that was closed before the user had
    /// it, because whoever opened it left at once. Nothing hears of what is
    /// done to that one any more.
    fn renew(&mut self, was: &Design, now: Design, window: &mut Window, cx: &mut Context<Self>) {
        let place = |design: &Design, cx: &App| {
            let is_it = |(board, _): &Tab| board.read(cx).design() == design;
            self.boards.iter().position(is_it)
        };
        let Some(at) = place(was, cx) else {
            return;
        };
        let other = place(&now, cx);
        let mut front = self.front;
        let board = self.boards[at].0.entity_id();
        self.covered.remove(&board);
        self.layers.update(cx, |layers, _| layers.forget(board));
        if let Some(other) = other {
            // It has a tab already, so the old one only goes.
            drop(self.boards.remove(at));
            let moved = |own: usize| if own > at { own - 1 } else { own };
            front = front.map(|own| moved(if own == at { other } else { own }));
        } else {
            self.boards[at] = self.tab(now, window, cx);
        }
        if let Some(front) = front {
            self.turn_to(front, window, cx);
        }
    }

    /// Goes to a tab.
    pub fn turn_to(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.turn(Some(at), window, cx);
    }

    /// Goes to the start screen. The designs stay open beside it.
    pub fn turn_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(board) = self.board() {
            self.behind = Some(board.entity_id());
            // Those that are open are among the pictures there.
            let all: Vec<_> = self.boards.iter().map(|(own, _)| own.clone()).collect();
            for board in all {
                self.cover(&board, true, cx);
            }
            self.turn(None, window, cx);
        }
    }

    /// The tab that somebody left for the start screen, or the last one when
    /// that is gone.
    fn left(&self) -> Option<usize> {
        let is_it = |(board, _): &Tab| Some(board.entity_id()) == self.behind;
        let at = self.boards.iter().position(is_it);
        at.or_else(|| self.boards.len().checked_sub(1))
    }

    fn turn(&mut self, to: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.stop_playing(cx);
        self.front = to.filter(|at| *at < self.boards.len());
        self.settle_playing(window, cx);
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
        self.look_home(cx);
        self.keep_tabs(cx);
        self.go_home(window, cx);
        cx.notify();
    }

    /// What the start screen shows may have changed, if anybody sees it.
    fn look_home(&self, cx: &mut Context<Self>) {
        if self.front.is_none() {
            self.home.update(cx, Home::refresh);
        }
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
            Event::Opened(design) => {
                self.agents.update(cx, Agents::refresh);
                if self.boards.is_empty() {
                    // Somebody who looks at the start screen wants to see what
                    // an agent begins with.
                    self.show(design.clone(), window, cx);
                }
                self.look_home(cx);
                cx.notify();
            }
            Event::Closed(_) => {
                self.agents.update(cx, Agents::refresh);
                cx.notify();
            }
            Event::Saved(design) => {
                if let Some(board) = own(design, cx) {
                    self.cover(&board, false, cx);
                }
                cx.notify();
            }
            Event::Moved(design) => {
                if let Some(board) = own(design, cx) {
                    // Its cover is that of a file that isn't there any more.
                    self.covered.remove(&board.entity_id());
                    if self.front.is_none() {
                        self.cover(&board, true, cx);
                    }
                }
                self.look_home(cx);
                self.keep_tabs(cx);
                cx.notify();
            }
            Event::Trouble(design) => {
                if let Some(board) = own(design, cx) {
                    self.tell_troubles(&board, cx);
                }
                cx.notify();
            }
            Event::Selected(_) => {}
        }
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
        self.tell(words.into(), is_bad, None, cx);
        self.stop_saying(READ, cx);
    }

    /// The same, with something to do about it.
    fn say_with(&mut self, words: String, offer: Offer, cx: &mut Context<Self>) {
        self.tell(words.into(), false, Some(offer), cx);
        self.stop_saying(DECIDE, cx);
    }

    /// Takes away what is said, because somebody does something about it.
    fn hush(&mut self, cx: &mut Context<Self>) {
        self.message = None;
        cx.notify();
    }

    /// Says something until there is something else to say.
    fn say_until(&mut self, words: &'static str, cx: &mut Context<Self>) {
        self.tell(words.into(), false, None, cx);
    }

    fn tell(
        &mut self,
        words: SharedString,
        is_bad: bool,
        offer: Option<Offer>,
        cx: &mut Context<Self>,
    ) {
        self.said += 1;
        let message = Message {
            words,
            is_bad,
            offer,
            number: self.said,
            gone: None,
        };
        self.message = Some(message);
        cx.notify();
    }

    /// What is said goes after a while.
    fn stop_saying(&mut self, after: Duration, cx: &mut Context<Self>) {
        let number = self.said;
        let gone = cx.spawn(async move |shell, cx| {
            cx.background_executor().timer(after).await;
            let done = shell.update(cx, |shell: &mut Self, cx| {
                let is_it = |own: &Message| own.number == number;
                if shell.message.as_ref().is_some_and(is_it) {
                    shell.message = None;
                    cx.notify();
                }
            });
            // The window may be gone by now.
            done.ok();
        });
        if let Some(own) = &mut self.message {
            own.gone = Some(gone);
        }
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
            Said::Comment { on, x, y } => {
                let new = Remark::New {
                    on: *on,
                    x: *x,
                    y: *y,
                };
                self.open_remark(new, window, cx);
            }
            Said::Read(id) => self.open_remark(Remark::Old(*id), window, cx),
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
                        design.take_back(&Author::User, &worker.who);
                    }
                }
            }
        }
    }

    fn cells_wish(
        &mut self,
        _: &Entity<Inspector>,
        wish: &Wish,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match wish {
            Wish::Leave | Wish::Look => self.go_home(window, cx),
            Wish::Paint(name, _, at) | Wish::Color(name, at) => {
                self.open_paint(name, *at, window, cx);
            }
            Wish::Go(goes) => self.go(goes, window, cx),
            Wish::Export(None) => self.export_again(window, cx),
            Wish::Export(Some(at)) => {
                let mut beside = *at;
                beside.origin.x = frame(window).right() - px(self.panel_widths(window).1);
                self.open_export(Place::LeftOf(beside), window, cx);
            }
            Wish::All => {}
        }
    }

    /// Opens the box in which somebody mixes the paint of a cell, or closes
    /// it.
    fn open_paint(
        &mut self,
        name: &Arc<str>,
        at: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(board) = self.board().cloned() else {
            return;
        };
        let (canvas, own) = (self.canvas.clone(), board.clone());
        // While somebody takes hold of the paint on the canvas, it stays.
        let keep = move |at: Point<Pixels>, cx: &App| {
            let is_there = canvas.read(cx).bounds().contains(&at);
            is_there && own.read(cx).hand().coat().is_some()
        };
        let edge = frame(window).right() - px(self.panel_widths(window).1);
        let view = paintbox::open(
            name,
            paintbox::in_panel(name),
            edge,
            at,
            &board,
            &self.floats,
            Some(Rc::new(keep)),
            window,
            cx,
        );
        cx.subscribe(&view, |shell, _, wrong: &paintbox::Wrong, cx| {
            shell.say(files::sentence(&wrong.0), true, cx);
        })
        .detach();
    }

    /// What the window says for a moment, over the canvas, or what goes on.
    fn draw_message(&self, look: &'static Look, cx: &mut Context<Self>) -> Option<AnyElement> {
        let own = match (&self.message, self.going.last()) {
            (Some(own), _) => {
                let offer = own.offer.as_ref().map(|offer| {
                    let (shell, does) = (cx.entity(), Rc::clone(&offer.does));
                    press::word("message/offer", offer.title, cx)
                        .text_color(look.link)
                        .on_click(move |_, window, cx| {
                            shell.update(cx, Self::hush);
                            does(window, cx);
                        })
                });
                let edge = if own.is_bad { look.bad } else { look.line };
                draw_note(Role::Alert, own.words.clone(), edge, look).children(offer)
            }
            (None, Some(own)) => own.draw(look, cx),
            (None, None) => return None,
        };
        let own = div()
            .absolute()
            .bottom_4()
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(own);
        Some(own.into_any_element())
    }
}

/// What the window says, in a box over the canvas. What can be done about it
/// goes behind the words.
fn draw_note(role: Role, words: SharedString, edge: Hsla, look: &'static Look) -> Known {
    known("message")
        .role(role)
        .aria_label(words.clone())
        .occlude()
        .flex()
        .items_center()
        .gap(px(14.0))
        .max_w(px(560.0))
        .px(px(12.0))
        .py(px(8.0))
        .rounded(px(9.0))
        .bg(look.raise)
        .border_1()
        .border_color(edge)
        .shadow_lg()
        .text_color(look.text)
        .child(div().min_w_0().child(words))
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.is_playing(cx) {
            return self.draw_player(window, cx);
        }
        let look = Look::of(cx);
        let has_board = self.board().is_some();
        let has_panels = self.has_panels && has_board;
        // Then only the panels may be painted.
        let is_under = has_board && self.canvas.read(cx).is_under(cx);
        let floats = self.floats.clone();
        let own = div()
            .id("zoba")
            .key_context("Zoba")
            .track_focus(&self.focus)
            .capture_any_mouse_down(move |_, _, cx| {
                floats.update(cx, |floats, _| floats.pressed());
            })
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .when(!is_under, |own| own.bg(look.chrome))
            .text_color(look.text)
            .text_size(px(SIZE))
            .line_height(px(SIZE * 1.35));
        let own = Self::hear_actions(own, cx).child(self.draw_tabs(look, window, cx));
        // Over everything, because the canvas keeps the mouse to itself. This
        // lets it through.
        let drops = div()
            .id("drops")
            .absolute()
            .inset_0()
            .drag_over::<ExternalPaths>(move |own, _, _, _| own.border_2().border_color(look.pick))
            .on_drop(cx.listener(|shell, paths: &ExternalPaths, window, cx| {
                shell.dropped(paths, window, cx);
            }))
            .on_drop(cx.listener(|shell, carried: &Carried, window, cx| {
                shell.put_down(carried, window, cx);
            }));
        if !has_board {
            let home = div().relative().flex_1().min_h_0().child(self.home.clone());
            return own
                .child(home.children(self.draw_message(look, cx)))
                .child(drops)
                .child(self.floats.clone());
        }
        let (left_w, right_w) = self.panel_widths(window);
        let sizing = self.splits.active_way();
        let shell = cx.entity();
        own.child(self.draw_tools(look, cx))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .when(has_panels, |own| {
                        own.child(self.draw_left(left_w, look, window, cx))
                    })
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(self.canvas.clone())
                            .children(self.draw_message(look, cx)),
                    )
                    .when(has_panels, |own| own.child(self.draw_right(right_w, look)))
                    .when(has_panels, |own| {
                        own.child(self.draw_left_handle(left_w, look, cx))
                            .child(self.draw_right_handle(right_w, look, cx))
                    }),
            )
            .child(self.draw_foot(look, cx))
            .when_some(sizing, |own, way| {
                own.child(split::veil(way))
                    .child(follow(&shell, Self::drag_split))
            })
            .child(drops)
            .child(self.floats.clone())
    }
}

#[cfg(test)]
#[path = "window_tests.rs"]
mod tests;
