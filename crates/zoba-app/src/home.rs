//
//  Zoba
//  home.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What the window shows while no design is in front: where to begin, the
//! designs there were, and the agents that can draw here.

mod cards;
mod search;

use std::{
    cell::Cell,
    collections::HashMap,
    path::{Path as FilePath, PathBuf},
    rc::Rc,
    sync::Arc,
};

use gpui_kit::{
    Action, AppContext as _, Context, Entity, EventEmitter, FontWeight, InteractiveElement as _,
    IntoElement, MouseDownEvent, ParentElement as _, Render, RenderImage, Role, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px,
};
use zoba_engine::Known;
use zoba_mcp::Desk;

use crate::{
    connect::Connect,
    covers,
    keys::{Import, ImportPage, NewDesign, OpenDesign, key_of},
    look::Look,
    ui::{
        floats::Floats,
        icon, known,
        seek::Seek,
        typist::{Typed, Typist},
    },
};

/// How many designs are shown.
const MOST: usize = 60;
/// How wide the part with the buttons is.
const LEFT: f32 = 264.0;
/// How far everything is from the sides of the window.
const SIDE: f32 = 56.0;
/// How far the designs are from what is left of them.
const SPACE: f32 = 72.0;
/// How large the name is.
const LARGE: f32 = 26.0;

/// What somebody wants of a design that is shown here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wish {
    /// To open it.
    Open(PathBuf),
    /// Another name for its file.
    Rename(PathBuf, SharedString),
    /// Another one like it.
    Copy(PathBuf),
    /// To see its file in the folder it is in.
    Show(PathBuf),
    /// To tell somebody where it is.
    CopyPath(PathBuf),
    /// Not to see it here any more.
    LeaveOut(PathBuf),
    /// To be rid of it.
    Throw(PathBuf),
    /// Nothing more: the window gets the keyboard back.
    Leave,
}

/// The start screen.
pub struct Home {
    desk: Desk,
    connect: Entity<Connect>,
    floats: Entity<Floats>,
    typist: Entity<Typist>,
    /// Where somebody types what they look for.
    seek: Entity<Seek>,
    scroll: ScrollHandle,
    /// Whether somebody has just gone to another design with the keyboard.
    has_gone: Rc<Cell<bool>>,
    /// Every design there was, the latest first.
    recent: Vec<Known>,
    covers: HashMap<PathBuf, Arc<RenderImage>>,
    /// Whether it is known which designs there were.
    has_looked: bool,
    /// How often that was looked at. Only what was seen last counts.
    looks: usize,
    /// The file that is getting another name, and that name.
    renaming: Option<(PathBuf, SharedString)>,
    /// The file that got another name last: what it was, and what it is.
    renamed: Option<(PathBuf, PathBuf)>,
    /// Whether somebody was typing when they pressed the mouse. That press
    /// only ends the typing.
    was_typing: bool,
    _heard: [Subscription; 5],
}

impl EventEmitter<Wish> for Home {}

impl std::fmt::Debug for Home {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Home")
            .field("recent", &self.recent.len())
            .field("covers", &self.covers.len())
            .finish_non_exhaustive()
    }
}

impl Home {
    /// A start screen that doesn't know anything yet.
    pub fn new(
        desk: &Desk,
        connect: Entity<Connect>,
        floats: Entity<Floats>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let typist = cx.new(|cx| Typist::new(window, cx));
        let seek = cx.new(|cx| Seek::new("Find a design", 1, window, cx).slim());
        let heard = [
            cx.subscribe_in(&seek, window, |home, _, sought, window, cx| {
                home.sought(sought, window, cx);
            }),
            cx.observe(&seek, |home, _, cx| {
                home.has_gone.set(true);
                cx.notify();
            }),
            cx.observe(&typist, |_, _, cx| cx.notify()),
            // What a menu is about shows that.
            cx.observe(&floats, |_, _, cx| cx.notify()),
            cx.subscribe(&typist, |home, _, event, cx| match event {
                Typed::Done { id, words } => home.name(id, words, cx),
                Typed::Over { .. } => cx.emit(Wish::Leave),
                Typed::Step { .. } | Typed::Next { .. } => {}
            }),
        ];
        Self {
            desk: desk.clone(),
            connect,
            floats,
            typist,
            seek,
            scroll: ScrollHandle::new(),
            has_gone: Rc::default(),
            recent: Vec::new(),
            covers: HashMap::new(),
            has_looked: false,
            looks: 0,
            renaming: None,
            renamed: None,
            was_typing: false,
            _heard: heard,
        }
    }

    /// How many designs have a picture.
    #[cfg(test)]
    pub(crate) fn covers(&self) -> usize {
        self.covers.len()
    }

    /// Looks which designs there were.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.looks += 1;
        let look = self.looks;
        let engine = self.desk.engine().clone();
        let read = cx.background_spawn(async move {
            let recent = engine.recent();
            let shown = recent.iter().take(MOST);
            let paths: Vec<PathBuf> = shown.map(|own| own.path.clone()).collect();
            let covers = covers::read(&covers::folder(engine.places()), &paths);
            (recent, covers)
        });
        cx.spawn(async move |home, cx| {
            let (recent, covers) = read.await;
            let done = home.update(cx, |home, cx| {
                if home.looks == look {
                    home.recent = recent;
                    home.covers = covers;
                    home.has_looked = true;
                    home.renaming = None;
                    if home.is_looking(cx) {
                        home.look_up(cx);
                    }
                    cx.notify();
                }
            });
            // The window may be gone by now.
            done.ok();
        })
        .detach();
    }

    /// A file has another name now.
    pub fn renamed(&mut self, from: &FilePath, to: &FilePath, cx: &mut Context<Self>) {
        for own in self.recent.iter_mut().filter(|own| own.path == from) {
            to.clone_into(&mut own.path);
        }
        if let Some(cover) = self.covers.remove(from) {
            self.covers.insert(to.to_owned(), cover);
        }
        self.renaming = None;
        self.renamed = Some((from.to_owned(), to.to_owned()));
        self.refresh(cx);
        cx.notify();
    }

    /// A design isn't here any more, or won't be in a moment.
    pub fn take_away(&mut self, path: &FilePath, cx: &mut Context<Self>) {
        self.recent.retain(|own| own.path != path);
        // Whoever looks right now has still seen it.
        self.looks += 1;
        if self.is_looking(cx) {
            self.look_up(cx);
        }
        cx.notify();
    }
}

/// The ways to begin.
fn draw_begin(look: &'static Look) -> gpui_kit::Div {
    let row = |id: &'static str, name: &str, words: &'static str, action: Box<dyn Action>| {
        let key = key_of(&*action);
        known(id)
            .role(Role::Button)
            .aria_label(words)
            .flex()
            .items_center()
            .gap(px(10.0))
            .h(px(34.0))
            .px(px(10.0))
            .mx(px(-10.0))
            .rounded(px(7.0))
            .hover(move |own| own.bg(look.raise))
            .child(div().text_color(look.mute).child(icon(name, 16.0)))
            .child(div().flex_1().child(words))
            .children(key.map(|key| div().text_color(look.faint).child(key)))
            .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
    };
    let new = row("home/new", "file-plus", "New design", Box::new(NewDesign));
    let open = row("home/open", "folder-open", "Open…", Box::new(OpenDesign));
    let page = row(
        "home/page",
        "globe",
        "Import a web page…",
        Box::new(ImportPage),
    );
    let import = row(
        "home/import",
        "import",
        "Import from Pen…",
        Box::new(Import),
    );
    let all = div().flex().flex_col();
    all.child(new).child(open).child(page).child(import)
}

/// What stands where designs will be.
fn draw_nothing(look: &'static Look) -> gpui_kit::Div {
    let words = "What you and your agents draw shows up here. You can also drop .zob, .pen and \
                 .html files on this window.";
    let title = div().font_weight(FontWeight::MEDIUM);
    div()
        .flex()
        .flex_col()
        .justify_center()
        .items_center()
        .gap(px(6.0))
        .h(px(260.0))
        .rounded(px(12.0))
        .border_1()
        .border_dashed()
        .border_color(look.line)
        .child(title.child("No designs yet"))
        .child(
            div()
                .max_w(px(330.0))
                .text_center()
                .text_color(look.mute)
                .child(words),
        )
}

fn heading(words: &'static str) -> gpui_kit::Div {
    div()
        .font_weight(FontWeight::SEMIBOLD)
        .pb(px(8.0))
        .child(words)
}

impl Render for Home {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let title = div()
            .text_size(px(LARGE))
            .line_height(px(LARGE * 1.2))
            .font_weight(FontWeight::BOLD)
            .child("Zoba");
        let about = div()
            .text_color(look.mute)
            .child("Draw it yourself, or have your agents draw it.");
        // Until it is known which agents there are, there is nothing to say.
        let has_agents = self.connect.read(cx).is_known();
        let left = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(LEFT))
            .gap(px(30.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(title)
                    .child(about),
            )
            .child(draw_begin(look))
            .when(has_agents, |own| {
                let agents = div().child(heading("Agents"));
                own.child(agents.child(self.connect.clone()))
            });
        let right = div().flex_1().min_w_0().when(self.has_looked, |own| {
            own.child(self.draw_heading(look, window, cx))
                .child(self.draw_designs(look, cx))
        });
        let mark = cx.listener(|home: &mut Self, _: &MouseDownEvent, _, cx| {
            home.was_typing = home.typist.read(cx).id().is_some();
        });
        div()
            .id("home")
            .capture_any_mouse_down(mark)
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .bg(look.panel)
            .child(
                div()
                    .flex()
                    .gap(px(SPACE))
                    .px(px(SIDE))
                    .py(px(52.0))
                    .child(left)
                    .child(right),
            )
    }
}

#[cfg(test)]
#[path = "home_tests.rs"]
mod tests;
