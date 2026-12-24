//
//  Zoba
//  inspector.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The panel on the right: what is selected, its last changes, and a way to
//! make a file of it.

use std::{rc::Rc, sync::Arc, time::Duration};

use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, EventEmitter, FocusHandle, FontWeight,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, Window, div,
    prelude::FluentBuilder as _, px,
};
use jiff::tz::TimeZone;
use zoba_engine::Note;
use zoba_file::Id;
use zoba_hand::{Act, Busy, Hand};
use zoba_panel::{inspect::Panel, when::when};

use crate::{
    board::Board,
    cells::{self, Cells},
    keys::Export,
    look::{Look, SIDE, paint},
    ui::{floats::Floats, known, press},
};

/// How many of the last changes are told.
const TOLD: usize = 3;
/// How long the selection has to stay before they are looked up.
const PAUSE: Duration = Duration::from_millis(120);

/// The panel on the right.
pub struct Inspector {
    board: Option<Entity<Board>>,
    watch: Option<Subscription>,
    cells: Entity<Cells>,
    /// The last changes, and what they are of: layers, and the version of the
    /// design.
    changes: Vec<Note>,
    of: (Vec<Id>, u64),
    looking: Option<Task<()>>,
    _heard: Subscription,
}

impl EventEmitter<cells::Wish> for Inspector {}

impl std::fmt::Debug for Inspector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Inspector")
            .field("cells", &self.cells)
            .finish_non_exhaustive()
    }
}

/// What there is to say about what a hand has selected.
fn panel_of(hand: &mut Hand) -> Option<Panel> {
    let letters = hand.text_style();
    Panel::of(hand, letters)
}

impl Inspector {
    /// Without a design yet. `home` gets the keyboard back when somebody is
    /// done typing.
    pub fn new(
        floats: Entity<Floats>,
        home: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let cells = cx.new(|cx| Cells::new(Rc::new(panel_of), floats, home, window, cx));
        let heard = cx.subscribe(&cells, |_, _, wish: &cells::Wish, cx| cx.emit(wish.clone()));
        Self {
            board: None,
            watch: None,
            cells,
            changes: Vec::new(),
            of: (Vec::new(), 0),
            looking: None,
            _heard: heard,
        }
    }

    /// The cells in it.
    #[must_use]
    pub const fn cells(&self) -> &Entity<Cells> {
        &self.cells
    }

    /// Is about another design, or none.
    pub fn show(&mut self, board: Option<Entity<Board>>, cx: &mut Context<Self>) {
        self.watch = board
            .as_ref()
            .map(|board| cx.observe(board, |inspector, _, cx| inspector.refresh(cx)));
        self.cells
            .update(cx, |cells, cx| cells.show(board.clone(), cx));
        self.board = board;
        self.refresh(cx);
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.cells.update(cx, Cells::refresh);
        self.look_up_changes(cx);
        cx.notify();
    }

    /// Finds the last changes of what is selected. The history may have to be
    /// read for that, so it is done beside the window.
    fn look_up_changes(&mut self, cx: &mut Context<Self>) {
        let Some(board) = &self.board else {
            self.changes.clear();
            return;
        };
        let board = board.read(cx);
        let picked = board.hand().picked();
        let mut ids: Vec<Id> = picked.iter().map(zoba_file::Path::first).collect();
        ids.dedup();
        let design = board.design().clone();
        let of = (ids, design.now().revision);
        if self.of == of {
            return;
        }
        if self.of.0 != of.0 {
            self.changes.clear();
        }
        self.of = of.clone();
        if of.0.is_empty() {
            self.looking = None;
            return;
        }
        self.looking = Some(cx.spawn(async move |inspector, cx| {
            cx.background_executor().timer(PAUSE).await;
            let ids = of.0.clone();
            let found = cx.background_spawn(async move { design.changes_of(&ids, TOLD) });
            let found = found.await;
            let done = inspector.update(cx, |inspector, cx| {
                if inspector.of == of && inspector.changes != found {
                    inspector.changes = found;
                    cx.notify();
                }
            });
            // The window may be gone by now.
            done.ok();
        }));
    }

    fn draw_heading(panel: &Panel, look: &'static Look, cx: &mut Context<Self>) -> AnyElement {
        let of = panel.of.clone().map(|of| {
            let name = SharedString::from(of);
            known("component")
                .role(gpui_kit::Role::Link)
                .aria_label(format!("Go to {name}"))
                .flex_none()
                .max_w(px(120.0))
                .truncate()
                .text_color(look.reuse)
                .hover(gpui_kit::Styled::underline)
                .child(name)
                .on_click(cx.listener(|inspector, _, _, cx| {
                    if let Some(board) = &inspector.board {
                        board.update(cx, |board, cx| board.act(Act::GoToComponent, cx));
                    }
                }))
        });
        div()
            .flex()
            .flex_none()
            .justify_between()
            .gap(px(10.0))
            .px(px(SIDE))
            .pt(px(SIDE))
            .pb(px(8.0))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(SharedString::from(Arc::clone(&panel.title))),
            )
            .children(of)
            .into_any_element()
    }

    fn draw_changes(&self, look: &'static Look, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.changes.is_empty() {
            return None;
        }
        let now = self
            .board
            .as_ref()
            .map(|board| board.read(cx).desk().engine().now())?;
        let zone = TimeZone::system();
        let rows = self.changes.iter().map(|note| {
            let name = note.by.to_string();
            let (who, ink) = if note.by.is_user() {
                ("You".to_owned(), look.text)
            } else {
                let color = paint(Busy::color_of(&name));
                (name, color)
            };
            let at = when(note.at / 1000, now / 1000, &zone);
            let rest = format!(" {}, {at}", small_first(&note.what));
            div()
                .flex()
                .child(
                    div()
                        .flex_none()
                        .text_color(ink)
                        .child(SharedString::from(who)),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(SharedString::from(rest.replacen(' ', "\u{a0}", 1))),
                )
        });
        let rows: Vec<_> = rows.collect();
        let own = div()
            .px(px(SIDE))
            .py(px(12.0))
            .border_b_1()
            .border_color(look.line)
            .child(
                div()
                    .mb(px(9.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Last changes"),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .text_color(look.mute)
                    .children(rows),
            );
        Some(own.into_any_element())
    }

    fn draw_export(count: usize, look: &'static Look, cx: &mut Context<Self>) -> AnyElement {
        let words = if count == 1 {
            "Export this layer".to_owned()
        } else {
            format!("Export these {count} layers")
        };
        div()
            .flex()
            .flex_none()
            .justify_between()
            .px(px(SIDE))
            .py(px(12.0))
            .border_t_1()
            .border_color(look.line)
            .child(
                press::word("export/these", words, cx)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.text)
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(Export), cx)),
            )
            .into_any_element()
    }
}

/// With a small first letter, to go on in a sentence.
fn small_first(words: &str) -> String {
    let mut letters = words.chars();
    let first = letters.next();
    let second = letters.clone().next();
    // Names such as `PDF` stay as they are.
    if second.is_some_and(char::is_uppercase) {
        return words.to_owned();
    }
    let first = first.into_iter().flat_map(char::to_lowercase);
    first.chain(letters).collect()
}

impl Render for Inspector {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let panel = self.cells.read(cx).panel().cloned();
        let count = self
            .board
            .as_ref()
            .map_or(0, |board| board.read(cx).hand().picked().len());
        div()
            .flex()
            .flex_col()
            .size_full()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|inspector, _, _, cx| {
                    inspector.cells.update(cx, Cells::finish);
                    cx.emit(cells::Wish::Leave);
                }),
            )
            .when_some(panel, |own, panel| {
                own.child(Self::draw_heading(&panel, look, cx)).child(
                    div()
                        .id("cells")
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .child(self.cells.clone())
                        .children(self.draw_changes(look, cx)),
                )
            })
            .when(count > 0, |own| {
                own.child(Self::draw_export(count, look, cx))
            })
    }
}

#[cfg(test)]
#[path = "inspector_tests.rs"]
mod tests;
