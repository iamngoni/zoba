//
//  Zoba
//  variables.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! All variables of a design in one table, with what they are in every theme,
//! and the themes there are.

use std::sync::Arc;

use gpui_kit::{
    App, AppContext as _, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable,
    IntoElement, ParentElement as _, Pixels, Render, Styled as _, Subscription, Window, div, px,
};
use zoba_panel::inspect::{Did, Form, Panel, Shows};

use crate::{
    board::Board,
    cells::{Cells, Wish, wide},
    look::SIDE,
    paintbox::{self, Finder},
    ui::{
        floats::{Floating, Floats, Leave, Place},
        frame, rule,
        seek::{Seek, Sought},
    },
};

/// How wide it is at least.
const NARROW: f32 = 520.0;
/// How much of the window can be seen beside it, on both sides together.
const BESIDE: f32 = 80.0;

/// The table, with a field to find something in it.
pub struct Variables {
    seek: Entity<Seek>,
    cells: Entity<Cells>,
    board: Entity<Board>,
    floats: Entity<Floats>,
    _watches: [Subscription; 4],
}

impl EventEmitter<Leave> for Variables {}

impl Floating for Variables {}

impl std::fmt::Debug for Variables {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Variables")
            .field("cells", &self.cells)
            .finish_non_exhaustive()
    }
}

impl Focusable for Variables {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.seek.focus_handle(cx)
    }
}

/// Opens it in the middle of the window, or closes it.
pub fn open(board: &Entity<Board>, floats: &Entity<Floats>, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| Variables::new(board, floats, window, cx));
    floats.update(cx, |floats, cx| {
        floats.show("variables", Place::Middle, &view, window, cx);
    });
}

/// Finds a cell of the table again.
fn in_table(name: &Arc<str>) -> Finder {
    let name = Arc::clone(name);
    std::rc::Rc::new(move |hand| Panel::of_variables(hand, "").cell(&name).cloned())
}

impl Variables {
    fn new(
        board: &Entity<Board>,
        floats: &Entity<Floats>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let seek = cx.new(|cx| Seek::new("Find a variable", 1, window, cx));
        // Whoever is done with a cell can look for another one.
        let home = seek.focus_handle(cx);
        let cells = cx.new(|cx| {
            let source = std::rc::Rc::new(|hand: &mut zoba_hand::Hand, words: &str| {
                Some(Panel::of_variables(hand, words))
            });
            let mut cells = Cells::new(source, floats.clone(), home, window, cx).alone();
            cells.show(Some(board.clone()), cx);
            cells
        });
        let watches = [
            cx.subscribe_in(
                &seek,
                window,
                |table, _, sought: &Sought, window, cx| match sought {
                    Sought::Words(words) => {
                        table
                            .cells
                            .update(cx, |cells, cx| cells.look_for(words, cx));
                        table.count(true, cx);
                    }
                    Sought::Taken(row) => table.begin(*row, window, cx),
                    Sought::Gone => cx.emit(Leave),
                },
            ),
            cx.observe(&seek, |table, _, cx| table.stand(cx)),
            cx.subscribe_in(
                &cells,
                window,
                |table, _, wish: &Wish, window, cx| match wish {
                    Wish::Color(name, at) => table.open_paint(name, *at, window, cx),
                    Wish::All => {
                        table
                            .seek
                            .update(cx, |seek, cx| seek.start_again(window, cx));
                    }
                    Wish::Look => cx.emit(Leave),
                    Wish::Paint(..) | Wish::Go(_) | Wish::Export(_) | Wish::Leave => {}
                },
            ),
            cx.observe(board, |table, _, cx| {
                table.cells.update(cx, Cells::refresh);
                table.count(false, cx);
            }),
        ];
        let mut own = Self {
            seek,
            cells,
            board: board.clone(),
            floats: floats.clone(),
            _watches: watches,
        };
        own.count(true, cx);
        own
    }

    /// How many columns the table has, and how many lines.
    fn size(&self, cx: &App) -> (usize, usize) {
        let section = self.cells.read(cx).panel().and_then(|own| {
            let mut all = own.sections.iter();
            all.find(|own| matches!(own.form, Form::Table(_)))
        });
        let Some(section) = section else {
            return (1, 0);
        };
        let across = match &section.form {
            Form::Table(titles) => titles.len().max(1),
            _ => 1,
        };
        (across, section.cells.len() / across)
    }

    /// Says how many lines there are to go through with the arrow keys.
    fn count(&mut self, is_new: bool, cx: &mut Context<Self>) {
        let (_, lines) = self.size(cx);
        self.seek.update(cx, |seek, cx| {
            if is_new || seek.count() != lines {
                seek.found(lines, cx);
            }
        });
        self.stand(cx);
        cx.notify();
    }

    /// Lights the line that ⏎ is about.
    fn stand(&self, cx: &mut Context<Self>) {
        let at = self.seek.read(cx).at();
        self.cells
            .update(cx, |cells, cx| cells.stand_on(Some(at), cx));
    }

    /// Changes what a variable usually is.
    fn begin(&self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        let (across, _) = self.size(cx);
        self.cells.update(cx, |cells, cx| {
            let section = cells.panel().and_then(|own| own.section("variables"));
            let cell = section.and_then(|own| own.cells.get(row * across + 1));
            let Some(cell) = cell.cloned() else { return };
            match &cell.shows {
                Shows::Line(line) if line.is_on.is_some() => {
                    let did = Did::Switched(line.is_on == Some(false));
                    cells.answer(&cell.id, &did, cx);
                }
                _ => cells.begin(gpui_kit::SharedString::from(cell.id), false, window, cx),
            }
        });
    }

    fn open_paint(
        &self,
        name: &Arc<str>,
        at: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        paintbox::open(
            name,
            in_table(name),
            at.left(),
            at,
            &self.board,
            &self.floats,
            None,
            window,
            cx,
        );
    }
}

impl Render for Variables {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (across, _) = self.size(cx);
        let most = f32::from(frame(window).size.width) - BESIDE;
        let own = (wide(across) + SIDE * 2.0).min(most).max(NARROW);
        div()
            .flex()
            .flex_col()
            .w(px(own))
            .child(self.seek.clone())
            .child(rule(cx))
            .child(self.cells.clone())
    }
}

#[cfg(test)]
#[path = "variables_tests.rs"]
mod tests;
