//
//  Zoba
//  cells.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Sections of cells, as the inspector is made of. This knows how each kind
//! of cell looks and what somebody can do with it, and not what any of them
//! is for: that is in `zoba-panel`.

mod draw;
mod spots;

use std::{rc::Rc, sync::Arc};

use gpui_kit::{
    App, AppContext as _, Bounds, Context, Entity, EventEmitter, FocusHandle, Modifiers, Pixels,
    Point, SharedString, Subscription, Window,
};
use zoba_hand::{Coat, Hand};
use zoba_panel::inspect::{Add, Cell, Change, Did, Panel, Section, Shows};

use crate::{
    board::Board,
    ui::{
        ask::{Question, ask},
        floats::{Floats, Place, open_menu},
        follow::Dragged,
        typist::{Offers, Start, Typed, Typist},
    },
};

/// How far the pointer goes for one step, while a label is dragged.
const STEP: f32 = 2.0;
/// How far it goes before that is dragging, and not a click.
const STILL: f32 = 3.0;

/// Gives what there is to show of a design.
pub type Source = Rc<dyn Fn(&mut Hand) -> Option<Panel>>;

/// Something somebody wants that isn't in the cells.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    /// To change a coat of paint, whose square is there.
    Paint(Arc<str>, Option<Coat>, Bounds<Pixels>),
    /// To change a colour, whose square is there.
    Color(Arc<str>, Bounds<Pixels>),
    /// To leave the panel, with the keyboard.
    Leave,
}

/// A number whose label is dragged.
struct Scrub {
    /// The cell as it was at first. What it says is measured from there.
    cell: Cell,
    /// Whether it is about how solid a coat is.
    is_share: bool,
    step: f64,
    from: Point<Pixels>,
    has_moved: bool,
    by: f64,
}

/// Shows sections of cells, and makes the changes that come of them.
pub struct Cells {
    source: Source,
    board: Option<Entity<Board>>,
    panel: Option<Panel>,
    typist: Entity<Typist>,
    floats: Entity<Floats>,
    scrub: Option<Scrub>,
    /// Who has the keyboard when nobody types.
    home: FocusHandle,
    _watches: [Subscription; 2],
}

impl EventEmitter<Wish> for Cells {}

impl std::fmt::Debug for Cells {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cells")
            .field("panel", &self.panel)
            .finish_non_exhaustive()
    }
}

/// The name of the field that says how solid a coat is.
fn share_of(id: &str) -> SharedString {
    format!("{id}/share").into()
}

impl Cells {
    /// Cells without a design yet. `home` gets the keyboard back when
    /// somebody is done typing.
    pub fn new(
        source: Source,
        floats: Entity<Floats>,
        home: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let typist = cx.new(|cx| Typist::new(window, cx));
        let watches = [
            cx.subscribe_in(&typist, window, Self::typed),
            cx.observe(&typist, |_, _, cx| cx.notify()),
        ];
        Self {
            source,
            board: None,
            panel: None,
            typist,
            floats,
            scrub: None,
            home,
            _watches: watches,
        }
    }

    /// What it shows.
    #[must_use]
    pub const fn panel(&self) -> Option<&Panel> {
        self.panel.as_ref()
    }

    /// The cell with this name.
    #[must_use]
    pub fn cell(&self, id: &str) -> Option<&Cell> {
        self.panel.as_ref()?.cell(id)
    }

    /// What everything that floats is in.
    #[must_use]
    pub const fn floats(&self) -> &Entity<Floats> {
        &self.floats
    }

    /// Is about another design from now on, or none.
    pub fn show(&mut self, board: Option<Entity<Board>>, cx: &mut Context<Self>) {
        self.board = board;
        self.refresh(cx);
    }

    /// Looks at the design again.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let source = Rc::clone(&self.source);
        let panel = self
            .board
            .as_ref()
            .and_then(|board| board.update(cx, |board, _| board.look(|hand| source(hand))));
        let order = panel.as_ref().map_or_default(order_of);
        self.panel = panel;
        self.typist.update(cx, |typist, _| typist.set_order(order));
        cx.notify();
    }

    /// Makes the change that an answer comes to.
    pub fn answer(&mut self, id: &str, did: &Did, cx: &mut Context<Self>) {
        let change = self.cell(id).and_then(|cell| cell.write(did));
        self.make(change, cx);
    }

    /// Shows what an answer would come to, until [`Self::keep`].
    pub fn try_out(&mut self, id: &str, did: &Did, cx: &mut Context<Self>) {
        let change = self.cell(id).and_then(|cell| cell.write(did));
        if let (Some(change), Some(board)) = (change, self.board.clone()) {
            board.update(cx, |board, cx| {
                board.with(cx, |hand| change.try_out(hand));
            });
            self.refresh(cx);
        }
    }

    /// What was tried is what the design has from now on.
    pub fn keep(&mut self, cx: &mut Context<Self>) {
        if let Some(board) = self.board.clone() {
            board.update(cx, |board, cx| board.with(cx, Hand::keep_tried));
            self.refresh(cx);
        }
    }

    fn make(&mut self, change: Option<Change>, cx: &mut Context<Self>) {
        if let (Some(change), Some(board)) = (change, self.board.clone()) {
            board.update(cx, |board, cx| board.with(cx, |hand| change.make(hand)));
        }
        self.refresh(cx);
    }

    /// Adds something to a section.
    pub fn add(&mut self, add: &Add, cx: &mut Context<Self>) {
        self.make(add.add(), cx);
    }

    /// Whether this field is typed in.
    #[must_use]
    pub fn is_typing(&self, cx: &App) -> bool {
        self.typist.read(cx).id().is_some()
    }

    /// Whoever types is done, and what is typed counts at once: whatever comes
    /// next can be about something else.
    pub fn finish(&mut self, cx: &mut Context<Self>) {
        let typed = self.typist.update(cx, Typist::stop);
        if let Some((id, words)) = typed {
            self.take(&id, &words, cx);
        }
    }

    /// Somebody pressed something outside this panel.
    fn pressed_elsewhere(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        // What is offered can stick out.
        if !self.typist.read(cx).is_offered_at(at) {
            self.finish(cx);
        }
    }

    /// Takes what was typed in a field.
    fn take(&mut self, id: &str, words: &str, cx: &mut Context<Self>) {
        match id.strip_suffix("/share") {
            Some(id) => self.answer(id, &Did::Share(words.to_owned()), cx),
            None => self.answer(id, &Did::Typed(words.to_owned()), cx),
        }
    }

    /// Starts to type in a cell, once what is typed now has been heard.
    fn begin(
        &mut self,
        id: impl Into<SharedString>,
        is_listed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.finish(cx);
        if let Some(start) = self.start(&id.into(), is_listed) {
            self.typist
                .update(cx, |typist, cx| typist.begin(start, window, cx));
        }
    }

    /// The same, to choose one of the variables.
    fn begin_with_variables(&mut self, id: &Arc<str>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(cell) = self.cell(id).cloned() else {
            return;
        };
        let name = SharedString::from(Arc::clone(id));
        self.finish(cx);
        let Some(start) = self.start(&name, true) else {
            return;
        };
        let offers: Offers =
            Rc::new(move |words: &str| cell.variables(words.trim_start_matches('$')));
        let start = Start {
            offers: Some(offers),
            ..start
        };
        self.typist
            .update(cx, |typist, cx| typist.begin(start, window, cx));
    }

    /// What typing in a field starts from.
    fn start(&self, id: &SharedString, is_listed: bool) -> Option<Start> {
        let (name, is_share) = match id.strip_suffix("/share") {
            Some(name) => (name, true),
            None => (&**id, false),
        };
        let cell = self.cell(name)?;
        let field = match &cell.shows {
            Shows::Coat(coat) if is_share => &coat.share,
            _ => cell.field()?,
        };
        if field.is_off {
            return None;
        }
        let offers = (!is_share && (cell.has_offers() || cell.can_follow())).then(|| {
            let cell = cell.clone();
            let offers: Offers = Rc::new(move |words: &str| match words.strip_prefix('$') {
                Some(words) => cell.variables(words),
                None => cell.offers(words),
            });
            offers
        });
        Some(Start {
            id: id.clone(),
            words: SharedString::from(Arc::clone(&field.typed)),
            hint: if field.is_mixed {
                "Mixed".into()
            } else {
                SharedString::from(Arc::clone(&field.hint))
            },
            is_long: matches!(cell.shows, Shows::Words(_)),
            step: field.step,
            offers,
            is_listed,
        })
    }

    fn typed(
        &mut self,
        _: &Entity<Typist>,
        event: &Typed,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            Typed::Done { id, words } => self.take(id, words, cx),
            Typed::Step { id, by } => {
                match id.strip_suffix("/share") {
                    Some(id) => self.answer(id, &Did::ShareBy(*by), cx),
                    None => self.answer(id, &Did::By(*by), cx),
                }
                if let Some(start) = self.start(id, false) {
                    self.typist.update(cx, |typist, cx| {
                        typist.rewrite(start.words, window, cx);
                    });
                }
            }
            Typed::Next { id } => self.begin(id.clone(), false, window, cx),
            Typed::Over { .. } => {
                window.focus(&self.home, cx);
                cx.emit(Wish::Leave);
            }
        }
    }

    /// Somebody presses the label of a number. Dragging it changes the number,
    /// and a click is for typing.
    fn begin_scrub(&mut self, id: &str, is_share: bool, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.finish(cx);
        let Some(cell) = self.cell(id).cloned() else {
            return;
        };
        let field = match &cell.shows {
            Shows::Coat(coat) if is_share => Some(&coat.share),
            _ => cell.field(),
        };
        let step = field.filter(|field| !field.is_off).and_then(|own| own.step);
        if let Some(step) = step {
            self.scrub = Some(Scrub {
                cell,
                is_share,
                step,
                from: at,
                has_moved: false,
                by: 0.0,
            });
            cx.notify();
        }
    }

    fn scrubbed(&mut self, what: Dragged, window: &mut Window, cx: &mut Context<Self>) {
        match what {
            Dragged::To(at, keys) => self.scrub_to(at, keys, cx),
            Dragged::Done => {
                let Some(scrub) = self.scrub.take() else {
                    return;
                };
                if scrub.has_moved {
                    self.keep(cx);
                } else {
                    let id = SharedString::from(Arc::clone(&scrub.cell.id));
                    let id = if scrub.is_share { share_of(&id) } else { id };
                    self.begin(id, false, window, cx);
                }
                cx.notify();
            }
        }
    }

    fn scrub_to(&mut self, at: Point<Pixels>, keys: Modifiers, cx: &mut Context<Self>) {
        let Some(scrub) = &mut self.scrub else { return };
        let way = f32::from(at.x - scrub.from.x);
        if !scrub.has_moved && way.abs() < STILL {
            return;
        }
        scrub.has_moved = true;
        let much = if keys.shift { 10.0 } else { 1.0 };
        let by = f64::from((way / STEP).round()) * scrub.step * much;
        if (by - scrub.by).abs() < f64::EPSILON {
            return;
        }
        scrub.by = by;
        let did = if scrub.is_share {
            Did::ShareBy(by)
        } else {
            Did::By(by)
        };
        let change = scrub.cell.write(&did);
        if let (Some(change), Some(board)) = (change, self.board.clone()) {
            board.update(cx, |board, cx| {
                board.with(cx, |hand| change.try_out(hand));
            });
            self.refresh(cx);
        }
    }

    /// Whether a label is dragged.
    #[must_use]
    pub const fn is_scrubbing(&self) -> bool {
        self.scrub.is_some()
    }

    /// Opens what else can be done with a cell.
    fn open_links(
        &mut self,
        id: &Arc<str>,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.finish(cx);
        let Some(cell) = self.cell(id).cloned() else {
            return;
        };
        let links = cell.links();
        let cells = cx.entity();
        let has_any = cell.can_follow()
            || cell.follows.is_some()
            || cell.can_go
            || links.can_name
            || links.can_reset
            || links.can_promise;
        if !has_any {
            return;
        }
        let floats = self.floats.clone();
        open_menu(
            &floats,
            "links",
            Place::At(at),
            window,
            cx,
            move |menu, _, _| draw::links_menu(menu, &cell, links, &cells, at),
        );
    }

    /// Asks for a name, and does something with it.
    fn ask_name(
        &mut self,
        id: &Arc<str>,
        question: Question,
        at: Point<Pixels>,
        did: fn(String) -> Did,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (id, cells) = (Arc::clone(id), cx.weak_entity());
        let floats = self.floats.clone();
        // The menu this came from has to go first.
        window.defer(cx, move |window, cx| {
            ask(
                &floats,
                Place::At(at),
                question,
                window,
                cx,
                move |name, _, cx| {
                    let answer = did(name);
                    cells
                        .update(cx, |cells, cx| cells.answer(&id, &answer, cx))
                        .ok();
                },
            );
        });
    }
}

/// The fields of a panel in the order of the tab key.
fn order_of(panel: &Panel) -> Vec<SharedString> {
    let mut order = Vec::new();
    for cell in panel.sections.iter().flat_map(|own| &own.cells) {
        let id = SharedString::from(Arc::clone(&cell.id));
        match &cell.shows {
            Shows::Coat(coat) => {
                let share = share_of(&id);
                if !coat.field.is_off {
                    order.push(id);
                }
                order.push(share);
            }
            _ if cell.field().is_some_and(|field| !field.is_off) => order.push(id),
            _ => {}
        }
    }
    order
}

/// The sections of a panel, or none.
fn sections(panel: Option<&Panel>) -> Vec<Section> {
    panel.map_or_else(Vec::new, |panel| panel.sections.clone())
}

#[cfg(test)]
#[path = "cells_tests.rs"]
mod tests;
