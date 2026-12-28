//
//  Zoba
//  search.rs
//
//  Created by Ngonidzashe Mangudya on 29/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Looking for a design on the start screen, by its name and its folder.

use std::{
    path::{Path as FilePath, PathBuf},
    rc::Rc,
};

use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, Focusable as _, IntoElement as _,
    ParentElement as _, Pixels, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    canvas, div, point, prelude::FluentBuilder as _, px,
};
use zoba_engine::Known;
use zoba_panel::search::{Wanted, best};

use super::{Home, LEFT, MOST, SIDE, SPACE, Wish, cards};
use crate::{
    covers,
    keys::{FindLayer, key_of},
    look::{Look, SMALL},
    ui::{frame, known, press, seek::Sought},
};

/// How wide the field is.
const WIDE: f32 = 260.0;
/// How far a design stays from the edges of the window when the arrow keys go
/// to it.
const NEAR: f32 = 24.0;

/// The name of a design without its ending, and the folder it is in.
fn words_of(path: &FilePath) -> (String, String) {
    let text = |own: Option<&std::ffi::OsStr>| {
        let own = own.unwrap_or_default();
        own.to_string_lossy().into_owned()
    };
    let folder = path.parent().and_then(FilePath::file_name);
    (text(path.file_stem()), text(folder))
}

/// Those that fit, the best first, or all of them as they are.
fn fitting<'a>(recent: &'a [Known], words: &str) -> Vec<&'a Known> {
    let found = best(&Wanted::new(words), recent, |own| words_of(&own.path));
    found.into_iter().map(|(own, _)| own).collect()
}

/// How many cards are side by side where there is so much room.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a window has a few of them"
)]
fn across(room: Pixels) -> usize {
    let one = cards::WIDE + cards::GAP;
    ((f32::from(room) + cards::GAP) / one).floor().max(1.0) as usize
}

/// How far something has to move down to be in view.
fn way(own: Bounds<Pixels>, view: Bounds<Pixels>) -> Pixels {
    let near = px(NEAR);
    let over = view.top() + near - own.top();
    if over > px(0.0) {
        over
    } else {
        (view.bottom() - near - own.bottom()).min(px(0.0))
    }
}

impl Home {
    /// What somebody looks for.
    fn wanted(&self, cx: &App) -> SharedString {
        self.seek.read(cx).words(cx)
    }

    /// Whether somebody looks for anything.
    pub(super) fn is_looking(&self, cx: &App) -> bool {
        !self.wanted(cx).trim().is_empty()
    }

    /// The designs that are shown now.
    pub(super) fn shown(&self, cx: &App) -> Vec<Known> {
        let found = fitting(&self.recent, &self.wanted(cx));
        found.into_iter().take(MOST).cloned().collect()
    }

    /// Lets somebody type what they look for.
    pub fn begin_to_find(&self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.recent.is_empty() {
            window.focus(&self.seek.focus_handle(cx), cx);
        }
    }

    /// Shows all of them again.
    pub(super) fn stop_looking(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.seek
            .update(cx, |seek, cx| seek.start_again(window, cx));
    }

    /// Opens one. Whoever comes back sees all of them again.
    pub(super) fn open(&self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.stop_looking(window, cx);
        cx.emit(Wish::Open(path));
    }

    pub(super) fn sought(&mut self, sought: &Sought, window: &mut Window, cx: &mut Context<Self>) {
        match sought {
            Sought::Words(_) => self.look_up(cx),
            Sought::Taken(at) => {
                let own = self.shown(cx).into_iter().nth(*at);
                if let Some(own) = own.filter(|_| self.is_looking(cx)) {
                    self.open(own.path, window, cx);
                }
            }
            // The first time only the words go.
            Sought::Gone if self.wanted(cx).is_empty() => cx.emit(Wish::Leave),
            Sought::Gone => self.stop_looking(window, cx),
        }
    }

    /// Something else fits now.
    pub(super) fn look_up(&self, cx: &mut Context<Self>) {
        let shown = self.shown(cx);
        let count = if self.is_looking(cx) { shown.len() } else { 0 };
        self.seek.update(cx, |seek, cx| seek.found(count, cx));
        self.scroll.set_offset(point(px(0.0), px(0.0)));
        cx.notify();
        // Those that aren't shown otherwise have no pictures yet.
        let has_none = shown.into_iter().map(|own| own.path);
        let has_none: Vec<PathBuf> = has_none
            .filter(|path| !self.covers.contains_key(path))
            .collect();
        if has_none.is_empty() {
            return;
        }
        let (look, folder) = (self.looks, covers::folder(self.desk.engine().places()));
        let read = cx.background_spawn(async move { covers::read(&folder, &has_none) });
        cx.spawn(async move |home, cx| {
            let covers = read.await;
            let done = home.update(cx, |home, cx| {
                if home.looks == look && !covers.is_empty() {
                    home.covers.extend(covers);
                    cx.notify();
                }
            });
            // The window may be gone by now.
            done.ok();
        })
        .detach();
    }

    /// Goes into the card of the design that ⏎ opens. Once somebody has gone
    /// there, it brings that into view.
    pub(super) fn follow(&self) -> impl gpui_kit::IntoElement + use<> {
        let (has_gone, scroll) = (Rc::clone(&self.has_gone), self.scroll.clone());
        let look = move |own: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
            if !has_gone.take() {
                return;
            }
            let by = way(own, scroll.bounds());
            if by != px(0.0) {
                let to = (scroll.offset().y + by).min(px(0.0));
                let scroll = scroll.clone();
                // This frame is being drawn already.
                window.defer(cx, move |window, _| {
                    scroll.set_offset(point(px(0.0), to));
                    window.refresh();
                });
            }
        };
        canvas(look, |_, (), _, _| {}).absolute().inset_0()
    }

    /// The heading over the designs, with the field beside it.
    pub(super) fn draw_heading(
        &self,
        look: &'static Look,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let room = frame(window).size.width - px(LEFT + 2.0 * SIDE + SPACE);
        self.seek
            .update(cx, |seek, _| seek.set_across(across(room + px(12.0))));
        let is_typing = self.seek.focus_handle(cx).is_focused(window);
        let is_empty = self.wanted(cx).is_empty();
        let end = if is_empty {
            let key = key_of(&FindLayer).filter(|_| !is_typing);
            key.map(|key| div().text_color(look.faint).child(key).into_any_element())
        } else {
            let stop = press::small("home/all", "x", "Show all designs", cx).on_click(cx.listener(
                |home, _, window, cx| {
                    home.stop_looking(window, cx);
                    home.begin_to_find(window, cx);
                },
            ));
            Some(stop.into_any_element())
        };
        let field = known("home/find")
            .flex()
            .flex_none()
            .items_center()
            .w(px(WIDE))
            .rounded(px(8.0))
            .border_1()
            .border_color(if is_typing { look.pick } else { look.line })
            .bg(look.raise)
            .child(div().flex_1().min_w_0().child(self.seek.clone()))
            .children(end.map(|end| div().flex_none().pr(px(8.0)).child(end)));
        div()
            .flex()
            .items_center()
            .justify_between()
            .pb(px(10.0))
            // The field is as tall as that, and what it is beside begins there.
            .mt(px(-8.0))
            .child(super::heading("Designs").pb(px(0.0)))
            .when(!self.recent.is_empty(), |own| own.child(field))
            .into_any_element()
    }

    /// What stands there when nothing fits.
    pub(super) fn draw_none(&self, look: &'static Look, cx: &App) -> AnyElement {
        let words = format!("No design fits “{}”", self.wanted(cx).trim());
        let words = SharedString::from(words);
        known("home/none")
            .aria_label(words.clone())
            .flex()
            .justify_center()
            .items_center()
            .h(px(260.0))
            .text_color(look.mute)
            .child(words)
            .into_any_element()
    }

    /// Says that there are more of them than one sees.
    pub(super) fn draw_more(&self, look: &'static Look, cx: &App) -> Option<AnyElement> {
        let left = fitting(&self.recent, &self.wanted(cx)).len();
        let left = left.checked_sub(MOST).filter(|left| *left > 0)?;
        let designs = if left == 1 { "design" } else { "designs" };
        let words = SharedString::from(format!("Search finds {left} more {designs}."));
        let own = known("home/more")
            .aria_label(words.clone())
            .pt(px(16.0))
            .text_size(px(SMALL))
            .text_color(look.faint)
            .child(words);
        Some(own.into_any_element())
    }
}

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;
