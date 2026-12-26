//
//  Zoba
//  home.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What the window shows while no design is in front: where to begin, the
//! designs there were, and the agents that can draw here.

use std::{
    collections::HashMap,
    path::{Path as FilePath, PathBuf},
    sync::Arc,
};

use gpui_kit::{
    Action, AnyElement, AppContext as _, Context, Entity, EventEmitter, FontWeight,
    InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _, Render, RenderImage, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window, div, img,
    prelude::FluentBuilder as _, px,
};
use jiff::tz::TimeZone;
use zoba_engine::Known;
use zoba_mcp::Desk;
use zoba_panel::when::when;

use crate::{
    connect::Connect,
    covers,
    keys::{Import, ImportPage, NewDesign, OpenDesign, key_of},
    look::{Look, SMALL, paint},
    ui::{icon, known},
};

/// How many designs are shown.
const MOST: usize = 60;
/// How wide the part with the buttons is.
const LEFT: f32 = 264.0;
/// How large a cover is.
const COVER: (f32, f32) = (224.0, 148.0);
/// How large the name is.
const LARGE: f32 = 26.0;

/// Somebody wants to open a design.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open(pub PathBuf);

/// The start screen.
pub struct Home {
    desk: Desk,
    connect: Entity<Connect>,
    recent: Vec<Known>,
    covers: HashMap<PathBuf, Arc<RenderImage>>,
    /// Whether it is known which designs there were.
    has_looked: bool,
}

impl EventEmitter<Open> for Home {}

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
    #[must_use]
    pub fn new(desk: &Desk, connect: Entity<Connect>) -> Self {
        Self {
            desk: desk.clone(),
            connect,
            recent: Vec::new(),
            covers: HashMap::new(),
            has_looked: false,
        }
    }

    /// How many designs have a picture.
    #[cfg(test)]
    pub(crate) fn covers(&self) -> usize {
        self.covers.len()
    }

    /// Looks which designs there were.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let engine = self.desk.engine().clone();
        let read = cx.background_spawn(async move {
            let mut recent = engine.recent();
            recent.truncate(MOST);
            let paths: Vec<PathBuf> = recent.iter().map(|own| own.path.clone()).collect();
            let covers = covers::read(&covers::folder(engine.places()), &paths);
            (recent, covers)
        });
        cx.spawn(async move |home, cx| {
            let (recent, covers) = read.await;
            let done = home.update(cx, |home, cx| {
                home.recent = recent;
                home.covers = covers;
                home.has_looked = true;
                cx.notify();
            });
            // The window may be gone by now.
            done.ok();
        })
        .detach();
    }

    fn draw_card(
        &self,
        at: usize,
        own: &Known,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let now = self.desk.engine().now() / 1000;
        let file = own.path.file_name().unwrap_or_default().to_string_lossy();
        let folder = own.path.parent().and_then(FilePath::file_name);
        let folder = folder.unwrap_or_default().to_string_lossy();
        let opened = when(own.opened / 1000, now, &TimeZone::system());
        let path = own.path.clone();
        let paper = div()
            .w(px(COVER.0))
            .h(px(COVER.1))
            .flex_none()
            .overflow_hidden()
            .rounded(px(9.0))
            .border_1()
            .border_color(look.line)
            .bg(paint(look.canvas))
            .flex()
            .items_center()
            .justify_center();
        let paper = match self.covers.get(&own.path) {
            Some(cover) => paper.child(
                img(Arc::clone(cover))
                    .size_full()
                    .rounded(px(8.0))
                    .object_fit(ObjectFit::Cover),
            ),
            None => paper.text_color(look.faint).child(icon("pen-tool", 22.0)),
        };
        known(("recent", at))
            .role(Role::Button)
            .aria_label(SharedString::from(file.to_string()))
            .flex()
            .flex_col()
            .w(px(COVER.0 + 12.0))
            .p(px(6.0))
            .rounded(px(13.0))
            .hover(move |own| own.bg(look.raise))
            .child(paper)
            .child(
                div()
                    .px(px(3.0))
                    .pt(px(8.0))
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(SharedString::from(file.to_string())),
            )
            .child(
                div()
                    .px(px(3.0))
                    .pb(px(2.0))
                    .truncate()
                    .text_size(px(SMALL))
                    .text_color(look.mute)
                    .child(SharedString::from(format!("{folder}, {opened}"))),
            )
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(Open(path.clone()))))
            .into_any_element()
    }

    fn draw_designs(&self, look: &'static Look, cx: &mut Context<Self>) -> AnyElement {
        if self.recent.is_empty() {
            return draw_nothing(look).into_any_element();
        }
        let cards = self.recent.iter().enumerate();
        let cards: Vec<_> = cards
            .map(|(at, own)| self.draw_card(at, own, look, cx))
            .collect();
        div()
            .flex()
            .flex_wrap()
            .gap(px(14.0))
            // The cards' own edges only show under the pointer.
            .mx(px(-6.0))
            .children(cards)
            .into_any_element()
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
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
            own.child(heading("Designs"))
                .child(self.draw_designs(look, cx))
        });
        div()
            .id("home")
            .size_full()
            .overflow_y_scroll()
            .bg(look.panel)
            .child(
                div()
                    .flex()
                    .gap(px(72.0))
                    .px(px(56.0))
                    .py(px(52.0))
                    .child(left)
                    .child(right),
            )
    }
}

#[cfg(test)]
#[path = "home_tests.rs"]
mod tests;
