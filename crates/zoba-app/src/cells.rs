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
mod lines;
mod links;
mod spots;

use std::{cell::Cell as Kept, collections::HashSet, rc::Rc, sync::Arc};

use gpui_kit::{
    App, AppContext as _, Bounds, Context, Entity, EventEmitter, FocusHandle, Modifiers, Pixels,
    Point, ScrollHandle, ScrollStrategy, SharedString, Subscription, UniformListScrollHandle,
    Window, point, px,
};
use zoba_hand::{Coat, Hand};
use zoba_panel::inspect::{Add, Cell, Change, Did, Form, Goes, Panel, Section, Shows};

pub use self::lines::wide;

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

/// Gives what there is to show of a design, and only what fits these words
/// when somebody looks for something.
pub type Source = Rc<dyn Fn(&mut Hand, &str) -> Option<Panel>>;

/// Something somebody wants that isn't in the cells.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    /// To change a coat of paint, whose square is there.
    Paint(Arc<str>, Option<Coat>, Bounds<Pixels>),
    /// To change a colour, whose square is there.
    Color(Arc<str>, Bounds<Pixels>),
    /// To go where something leads.
    Go(Goes),
    /// To export the way it was done the last time or, with a place, to choose
    /// how in a box beside that.
    Export(Option<Bounds<Pixels>>),
    /// To look at the canvas, where something else is selected now.
    Look,
    /// To see everything again, and not only what they looked for.
    All,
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
    /// What somebody looks for.
    words: SharedString,
    board: Option<Entity<Board>>,
    panel: Option<Panel>,
    typist: Entity<Typist>,
    floats: Entity<Floats>,
    scrub: Option<Scrub>,
    /// Who has the keyboard when nobody types.
    home: FocusHandle,
    /// The lists of which every line is shown, however long they are.
    open: HashSet<&'static str>,
    /// A cell that somebody gave another name, by which it goes in code as
    /// well: the old one and the new one.
    renamed: Option<(Arc<str>, Arc<str>)>,
    /// The line of a table that the keyboard is on.
    at_row: Option<usize>,
    /// Goes with what the cells are in, when that is longer than what shows
    /// of it.
    scroll: ScrollHandle,
    /// The same for the lines of a table.
    rows: UniformListScrollHandle,
    /// Whether the field that somebody types in still has to come into view.
    is_wanted: Rc<Kept<bool>>,
    /// Whether nothing is under the last section.
    is_alone: bool,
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

/// Which part of a cell somebody types in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    /// What it is.
    Value,
    /// How solid it is, when that is a coat.
    Share,
    /// What it is called.
    Name,
}

impl Part {
    /// What typing in it comes to.
    fn typed(self, words: &str) -> Did {
        let words = words.to_owned();
        match self {
            Self::Value => Did::Typed(words),
            Self::Share => Did::Share(words),
            Self::Name => Did::Renamed(words),
        }
    }
}

/// The name of the field that says how solid a coat is.
fn share_of(id: &str) -> SharedString {
    format!("{id}/share").into()
}

/// The name of the field that says what a cell is called.
fn name_of(id: &str) -> SharedString {
    format!("{id}:name").into()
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
            words: SharedString::default(),
            board: None,
            panel: None,
            typist,
            floats,
            scrub: None,
            home,
            open: HashSet::new(),
            renamed: None,
            at_row: None,
            scroll: ScrollHandle::new(),
            rows: UniformListScrollHandle::new(),
            is_wanted: Rc::default(),
            is_alone: false,
            _watches: watches,
        }
    }

    /// The same with nothing under them, so that no line is needed there.
    #[must_use]
    pub fn alone(self) -> Self {
        Self {
            is_alone: true,
            ..self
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

    /// Goes with what the cells are in, when that is longer than what shows
    /// of it.
    #[must_use]
    pub const fn scroll(&self) -> &ScrollHandle {
        &self.scroll
    }

    /// Says which line of a table the keyboard is on, if any.
    pub fn stand_on(&mut self, row: Option<usize>, cx: &mut Context<Self>) {
        if self.at_row != row {
            self.at_row = row;
            if let Some(row) = row {
                self.rows.scroll_to_item(row, ScrollStrategy::Nearest);
            }
            cx.notify();
        }
    }

    /// Is about another design from now on, or none.
    pub fn show(&mut self, board: Option<Entity<Board>>, cx: &mut Context<Self>) {
        self.board = board;
        self.refresh(cx);
    }

    /// Looks at the design again.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let (source, words) = (&self.source, &self.words);
        let panel = self
            .board
            .as_ref()
            .and_then(|board| board.update(cx, |board, _| board.look(|hand| source(hand, words))));
        self.panel = panel;
        self.set_order(cx);
        cx.notify();
    }

    /// Says which fields the tab key goes through.
    fn set_order(&self, cx: &mut Context<Self>) {
        let now = self.typist.read(cx).id().cloned();
        let order = self.panel.as_ref();
        let order = order.map_or_default(|panel| order_of(panel, now.as_deref()));
        self.typist.update(cx, |typist, _| typist.set_order(order));
    }

    /// Only shows what fits some words from now on.
    pub fn look_for(&mut self, words: &SharedString, cx: &mut Context<Self>) {
        self.words = words.clone();
        self.refresh(cx);
    }

    /// Makes the change that an answer comes to.
    pub fn answer(&mut self, id: &str, did: &Did, cx: &mut Context<Self>) {
        let change = self.cell(id).and_then(|cell| cell.write(did));
        let is_made = change.is_some();
        self.make(change, cx);
        if is_made && *did == Did::Found {
            cx.emit(Wish::Look);
        }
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

    /// Adds something to a section, and goes on with it.
    pub fn add(&mut self, add: &Add, window: &mut Window, cx: &mut Context<Self>) {
        if !self.words.is_empty() {
            // What is new doesn't have to fit what somebody looked for.
            self.words = SharedString::default();
            cx.emit(Wish::All);
        }
        self.make(add.add(), cx);
        if let Some(goes) = &add.goes {
            cx.emit(Wish::Go(goes.clone()));
        }
        if let Some(then) = &add.then {
            self.begin(SharedString::from(Arc::clone(then)), false, window, cx);
        }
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

    /// Which cell a field belongs to, and which part of that it is.
    fn part_of<'a>(&self, id: &'a str) -> (&'a str, Part) {
        // The name of a variable can end in the same letters.
        if self.cell(id).is_some() {
            return (id, Part::Value);
        }
        if let Some(own) = id.strip_suffix("/share") {
            return (own, Part::Share);
        }
        match id.strip_suffix(":name") {
            Some(own) => (own, Part::Name),
            None => (id, Part::Value),
        }
    }

    /// Where a cell is: in which section, and the how manieth of that.
    fn place_of(&self, id: &str) -> Option<(usize, usize)> {
        let sections = self.panel.as_ref()?.sections.iter();
        sections.enumerate().find_map(|(section, own)| {
            let at = own.cells.iter().position(|cell| *cell.id == *id)?;
            Some((section, at))
        })
    }

    /// Takes what was typed in a field.
    fn take(&mut self, id: &str, words: &str, cx: &mut Context<Self>) {
        let (id, part) = self.part_of(id);
        let place = self.place_of(id).filter(|_| part == Part::Name);
        self.answer(id, &part.typed(words), cx);
        if let Some((section, at)) = place {
            let sections = self.panel.as_ref().map(|panel| &panel.sections);
            let cell = sections.and_then(|all| all.get(section)?.cells.get(at));
            let new = cell.map(|cell| Arc::clone(&cell.id));
            self.renamed = new.map(|new| (id.into(), new));
        }
    }

    /// Starts to type in a cell, once what is typed now has been heard.
    pub fn begin(
        &mut self,
        id: impl Into<SharedString>,
        is_listed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.finish(cx);
        if let Some(start) = self.start(&id.into(), is_listed) {
            self.go_in(start, window, cx);
        }
    }

    /// Types there from now on. The field comes into view if it isn't.
    fn go_in(&mut self, start: Start, window: &mut Window, cx: &mut Context<Self>) {
        let place = self.place_of(self.part_of(&start.id).0);
        let sections = self.panel.as_ref().map(|panel| &panel.sections);
        if let Some((section, at)) = place
            && let Some(section) = sections.and_then(|all| all.get(section))
        {
            match &section.form {
                Form::Fields => {}
                Form::List => {
                    if at >= lines::shown(section, false) {
                        self.open.insert(section.id);
                    }
                }
                Form::Table(titles) => {
                    let row = at / titles.len().max(1);
                    self.rows.scroll_to_item(row, ScrollStrategy::Nearest);
                }
            }
        }
        self.is_wanted.set(true);
        self.typist
            .update(cx, |typist, cx| typist.begin(start, window, cx));
        self.set_order(cx);
    }

    /// Moves what shows until a field that is there can be seen.
    fn bring_into_view(&self, field: Bounds<Pixels>, cx: &mut Context<Self>) {
        let all = self.scroll.bounds();
        let space = px(10.0);
        let by = if field.top() < all.top() + space {
            all.top() + space - field.top()
        } else if field.bottom() > all.bottom() - space {
            all.bottom() - space - field.bottom()
        } else {
            return;
        };
        if all.size.height > px(0.0) {
            let to = self.scroll.offset() + point(px(0.0), by);
            self.scroll.set_offset(to.min(&Point::default()));
            cx.notify();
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
        self.go_in(start, window, cx);
    }

    /// What typing in a field starts from.
    fn start(&self, id: &SharedString, is_listed: bool) -> Option<Start> {
        let (name, part) = self.part_of(id);
        let cell = self.cell(name)?;
        if part == Part::Name {
            return cell.links().can_rename.then(|| Start {
                id: id.clone(),
                words: SharedString::from(Arc::clone(&cell.label)),
                hint: "Its name".into(),
                ..Start::default()
            });
        }
        let field = match &cell.shows {
            Shows::Coat(coat) if part == Part::Share => &coat.share,
            _ => cell.field()?,
        };
        if field.is_off {
            return None;
        }
        let has_offers = cell.has_offers() || cell.can_follow();
        let offers = (part == Part::Value && has_offers).then(|| {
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
                let (name, part) = self.part_of(id);
                let did = if part == Part::Share {
                    Did::ShareBy(*by)
                } else {
                    Did::By(*by)
                };
                self.answer(name, &did, cx);
                if let Some(start) = self.start(id, false) {
                    self.typist.update(cx, |typist, cx| {
                        typist.rewrite(start.words, window, cx);
                    });
                }
            }
            Typed::Next { id } => {
                let renamed = self.renamed.take();
                let new = renamed.filter(|(old, _)| **old == **id);
                let id = new.map_or_else(|| id.clone(), |(_, new)| SharedString::from(new));
                self.begin(id, false, window, cx);
            }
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
        if !links::has_any(&cell) {
            return;
        }
        let cells = cx.entity();
        let floats = self.floats.clone();
        open_menu(
            &floats,
            "links",
            Place::At(at),
            window,
            cx,
            move |menu, _, _| links::menu(menu, &cell, &cells, at),
        );
    }

    /// Asks for some words, and does something with them.
    fn ask(
        &mut self,
        id: &Arc<str>,
        question: Question,
        at: Point<Pixels>,
        did: fn(String) -> Did,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (id, cells) = (Arc::clone(id), cx.weak_entity());
        let place = Place::At(at);
        ask(
            &self.floats,
            place,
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
    }
}

/// The fields of a panel in the order of the tab key. The name of something
/// is only one of them while somebody is typing in it: `now`.
fn order_of(panel: &Panel, now: Option<&str>) -> Vec<SharedString> {
    let mut order = Vec::new();
    for cell in panel.sections.iter().flat_map(|own| &own.cells) {
        let id = SharedString::from(Arc::clone(&cell.id));
        let name = now.filter(|now| now.strip_suffix(":name") == Some(&*id));
        order.extend(name.map(SharedString::new));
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
