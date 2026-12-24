//
//  Zoba
//  inspector.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The panel on the right: what is selected or, when that is nothing, the
//! page; the last changes; and a way to make files of it.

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
use zoba_hand::{Act, Busy, YOU};
use zoba_mcp::Desk;
use zoba_panel::{
    inspect::{Goes, Panel},
    when::when,
};

use crate::{
    board::Board,
    cells::{self, Cells, Source},
    keys::{Export, key_of},
    look::{Look, SIDE, paint, unpaint},
    settings,
    ui::{Spot, floats::Floats, known, press, tip::tip},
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
    /// The last changes, and what they are of: layers, or all of the design
    /// when there are none, and which version of that.
    changes: Vec<Note>,
    of: Option<(Vec<Id>, u64)>,
    looking: Option<Task<()>>,
    /// Where it says how layers are exported.
    how: Spot,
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

/// What there is to say about what a hand has selected, or about the page it
/// is on.
fn source(desk: &Desk) -> Source {
    let (desk, zone) = (desk.clone(), TimeZone::system());
    Rc::new(move |hand, _| {
        let letters = hand.text_style();
        let own = Panel::of(hand, letters);
        let now = desk.engine().now() / 1000;
        Some(own.unwrap_or_else(|| Panel::of_page(hand, now, &zone)))
    })
}

impl Inspector {
    /// Without a design yet. `home` gets the keyboard back when somebody is
    /// done typing.
    pub fn new(
        desk: &Desk,
        floats: Entity<Floats>,
        home: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let cells = cx.new(|cx| Cells::new(source(desk), floats, home, window, cx));
        let heard = cx.subscribe(&cells, |_, _, wish: &cells::Wish, cx| cx.emit(wish.clone()));
        Self {
            board: None,
            watch: None,
            cells,
            changes: Vec::new(),
            of: None,
            looking: None,
            how: Spot::default(),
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
        self.changes.clear();
        self.of = None;
        self.refresh(cx);
    }

    /// Looks at the design again.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.cells.update(cx, Cells::refresh);
        self.look_up_changes(cx);
        cx.notify();
    }

    /// Finds the last changes of what is selected, or of the design. The
    /// history may have to be read for that, so it is done beside the window.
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
        let of = Some((ids.clone(), design.now().revision));
        if self.of == of {
            return;
        }
        if self.of.as_ref().is_none_or(|(before, _)| *before != ids) {
            self.changes.clear();
        }
        self.of.clone_from(&of);
        self.looking = Some(cx.spawn(async move |inspector, cx| {
            cx.background_executor().timer(PAUSE).await;
            let found = cx.background_spawn(async move {
                if ids.is_empty() {
                    let all = design.history(None, TOLD).into_iter();
                    all.filter_map(|own| own.note).collect()
                } else {
                    design.changes_of(&ids, TOLD)
                }
            });
            let found: Vec<Note> = found.await;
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
        let rows = self.changes.iter().enumerate().map(|(nth, note)| {
            let name = note.by.to_string();
            let (who, ink) = if note.by.is_user() {
                (YOU.to_owned(), look.text)
            } else {
                let color = Busy::words_in(Busy::color_of(&name), unpaint(look.panel));
                (name, paint(color))
            };
            let at = when(note.at / 1000, now / 1000, &zone);
            let rest = format!(" {}, {at}", small_first(&note.says()));
            let version = note.revision;
            known(("last", nth))
                .role(gpui_kit::Role::Link)
                .aria_label(SharedString::from(format!("{who}{rest}")))
                .flex()
                .hover(|own| own.text_color(look.text))
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(cells::Wish::Go(Goes::Change(version)));
                }))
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

    /// Exports what is selected the way it was done the last time, and says
    /// what that was.
    fn draw_export(&self, count: usize, look: &'static Look, cx: &mut Context<Self>) -> AnyElement {
        let words = match count {
            0 => "Export all screens".to_owned(),
            1 => "Export this layer".to_owned(),
            _ => format!("Export these {count} layers"),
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
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(cells::Wish::Export(None)))),
            )
            .child(
                press::word("export/how", settings::of(cx).export.of_layers(), cx)
                    .relative()
                    .child(self.how.mark())
                    .text_color(look.mute)
                    .tooltip(tip("Choose something else", key_of(&Export)))
                    .on_click(cx.listener(|inspector, _, _, cx| {
                        cx.emit(cells::Wish::Export(Some(inspector.how.bounds())));
                    })),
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
            .when_some(panel.as_ref(), |own, panel| {
                own.child(Self::draw_heading(panel, look, cx)).child(
                    div()
                        .id("cells")
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .track_scroll(self.cells.read(cx).scroll())
                        .child(self.cells.clone())
                        .children(self.draw_changes(look, cx)),
                )
            })
            .when(panel.is_some(), |own| {
                own.child(self.draw_export(count, look, cx))
            })
    }
}

#[cfg(test)]
#[path = "inspector_tests.rs"]
mod tests;
