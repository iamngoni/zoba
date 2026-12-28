//
//  Zoba
//  cards.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The designs on the start screen: a picture of each, and a menu with what
//! can be done with it.

use std::{
    path::{Path as FilePath, PathBuf},
    sync::Arc,
};

use gpui_kit::{
    AnyElement, App, ClickEvent, Context, FontWeight, InteractiveElement as _, IntoElement as _,
    MouseButton, MouseDownEvent, ObjectFit, ParentElement as _, Pixels, Point, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window,
    component::menu::{PopupMenu, PopupMenuItem},
    div, img,
    prelude::FluentBuilder as _,
    px,
};
use jiff::tz::TimeZone;
use zoba_engine::Known;
use zoba_panel::when::when;

use super::{Home, Wish, draw_nothing};
use crate::{
    keys,
    look::{FIELD, Look, SMALL, paint},
    ui::{
        floats::{Place, open_menu},
        icon, known,
        typist::{self, Start},
    },
};

/// How large a cover is.
const COVER: (f32, f32) = (224.0, 148.0);

/// How wide a card is, with the room around its cover.
pub(super) const WIDE: f32 = COVER.0 + 12.0;
/// How far they are from each other.
pub(super) const GAP: f32 = 14.0;

/// The field with the name of a file, and the menu about it.
fn key_of(path: &FilePath) -> SharedString {
    format!("design/{}", path.display()).into()
}

impl Home {
    /// Somebody has typed another name for a file.
    pub(super) fn name(&mut self, id: &str, words: &str, cx: &mut Context<Self>) {
        let mut all = self.recent.iter();
        let own = all.find(|own| key_of(&own.path) == id);
        let words = words.trim();
        if let Some(own) = own.filter(|_| !words.is_empty()) {
            let (path, words) = (own.path.clone(), SharedString::from(words.to_owned()));
            self.renaming = Some((path.clone(), format!("{words}.zob").into()));
            cx.emit(Wish::Rename(path, words));
        }
    }

    fn begin_to_name(&self, path: &FilePath, window: &mut Window, cx: &mut Context<Self>) {
        let start = Start {
            id: key_of(path),
            words: path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
                .into(),
            hint: "Name".into(),
            ..Start::default()
        };
        self.typist
            .update(cx, |typist, cx| typist.begin(start, window, cx));
    }

    /// Where a file is by now that got another name while its menu was open.
    fn now_at(&self, path: PathBuf) -> PathBuf {
        let is_here = self.recent.iter().any(|own| own.path == path);
        match &self.renamed {
            Some((from, to)) if !is_here && *from == path => to.clone(),
            _ => path,
        }
    }

    fn open_menu(
        &self,
        path: PathBuf,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let home = cx.entity();
        let key = key_of(&path);
        let build = move |menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
            let item = |words: &'static str, wish: fn(PathBuf) -> Wish| {
                let (home, path) = (home.clone(), path.clone());
                PopupMenuItem::new(words).on_click(move |_, _, cx| {
                    home.update(cx, |home, cx| cx.emit(wish(home.now_at(path.clone()))));
                })
            };
            let (own, named) = (home.clone(), path.clone());
            let rename = PopupMenuItem::new("Rename").on_click(move |_, window, cx| {
                let (own, path) = (own.clone(), named.clone());
                // The menu has to go first.
                window.defer(cx, move |window, cx| {
                    own.update(cx, |home, cx| {
                        home.begin_to_name(&home.now_at(path), window, cx);
                    });
                });
            });
            let (own, opened) = (home.clone(), path.clone());
            let open = PopupMenuItem::new("Open").on_click(move |_, window, cx| {
                own.update(cx, |home, cx| {
                    home.open(home.now_at(opened.clone()), window, cx);
                });
            });
            menu.item(open)
                .item(rename)
                .item(item("Duplicate", Wish::Copy))
                .separator()
                .item(item(keys::SHOW_FILE, Wish::Show))
                .item(item("Copy path", Wish::CopyPath))
                .separator()
                .item(item("Remove from this list", Wish::LeaveOut))
                .item(item(keys::THROW_AWAY, Wish::Throw).danger())
        };
        open_menu(&self.floats, key, Place::At(at), window, cx, build);
    }

    fn draw_name(
        &self,
        path: &FilePath,
        file: SharedString,
        look: &'static Look,
        cx: &mut App,
    ) -> AnyElement {
        let label = SharedString::from("The design's name");
        let row = div()
            .flex()
            .items_center()
            .h(px(FIELD - 4.0))
            .mt(px(5.0))
            .font_weight(FontWeight::MEDIUM);
        match typist::editor(&self.typist, &key_of(path), &label, cx) {
            Some(typed) => row
                .px(px(2.0))
                .rounded(px(5.0))
                .border_1()
                .border_color(look.pick)
                .bg(look.panel)
                .child(typed),
            None => row
                .px(px(3.0))
                .child(div().min_w_0().truncate().child(file)),
        }
        .into_any_element()
    }

    fn draw_card(
        &self,
        at: usize,
        own: &Known,
        is_next: bool,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let now = self.desk.engine().now() / 1000;
        let file = match &self.renaming {
            Some((path, name)) if *path == own.path => name.clone(),
            _ => {
                let file = own.path.file_name().unwrap_or_default();
                SharedString::from(file.to_string_lossy().into_owned())
            }
        };
        let folder = own.path.parent().and_then(FilePath::file_name);
        let folder = folder.unwrap_or_default().to_string_lossy();
        let opened = when(own.opened / 1000, now, &TimeZone::system());
        let has_menu = self.floats.read(cx).has(&key_of(&own.path));
        let (path, second) = (own.path.clone(), own.path.clone());
        let paper = div()
            .w(px(COVER.0))
            .h(px(COVER.1))
            .flex_none()
            .overflow_hidden()
            .rounded(px(9.0))
            .border_1()
            .border_color(if is_next { look.pick } else { look.line })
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
            .aria_label(file.clone())
            .flex()
            .flex_col()
            .w(px(WIDE))
            .p(px(6.0))
            .rounded(px(13.0))
            .aria_selected(is_next)
            .when(has_menu || is_next, |own| own.bg(look.raise))
            .when(is_next, |own| own.relative().child(self.follow()))
            .hover(move |own| own.bg(look.raise))
            .child(paper)
            .child(self.draw_name(&own.path, file, look, cx))
            .child(
                div()
                    .px(px(3.0))
                    .pb(px(2.0))
                    .truncate()
                    .text_size(px(SMALL))
                    .text_color(look.mute)
                    .child(SharedString::from(format!("{folder}, {opened}"))),
            )
            .on_click(cx.listener(move |home, event: &ClickEvent, window, cx| {
                let is_press = !matches!(event, ClickEvent::Keyboard(_));
                if !(is_press && home.was_typing) {
                    home.open(path.clone(), window, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |home, event: &MouseDownEvent, window, cx| {
                    home.open_menu(second.clone(), event.position, window, cx);
                    // The menu keeps the keyboard.
                    cx.stop_propagation();
                }),
            )
            .into_any_element()
    }

    pub(super) fn draw_designs(&self, look: &'static Look, cx: &mut Context<Self>) -> AnyElement {
        if self.recent.is_empty() {
            return draw_nothing(look).into_any_element();
        }
        let shown = self.shown(cx);
        if shown.is_empty() {
            return self.draw_none(look, cx);
        }
        // The one that ⏎ opens.
        let next = self.is_looking(cx).then(|| self.seek.read(cx).at());
        let cards = shown.iter().enumerate();
        let cards: Vec<_> = cards
            .map(|(at, own)| self.draw_card(at, own, next == Some(at), look, cx))
            .collect();
        let all = div()
            .flex()
            .flex_wrap()
            .gap(px(GAP))
            // The cards' own edges only show under the pointer.
            .mx(px(-6.0))
            .children(cards);
        div()
            .child(all)
            .children(self.draw_more(look, cx))
            .into_any_element()
    }
}

#[cfg(test)]
#[path = "cards_tests.rs"]
mod tests;
