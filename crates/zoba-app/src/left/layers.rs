//
//  Zoba
//  layers.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The layers of a page, and finding one.

use std::{
    collections::{HashMap, HashSet},
    ops::Range,
    sync::Arc,
};

use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Context, DragMoveEvent, Entity, EntityId,
    EventEmitter, FontWeight, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent,
    ParentElement as _, Pixels, Render, Role, ScrollStrategy, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, UniformListScrollHandle, Window,
    div, prelude::FluentBuilder as _, px, uniform_list,
};
use zoba_engine::Worker;
use zoba_file::{Color, Id, Path};
use zoba_hand::{Act, Busy, Hand};
use zoba_panel::{
    rows::{Landing, Over, Row, found, holders, landing, rows},
    search::Wanted,
};

use crate::{
    board::Board,
    keys::is_command,
    look::{Look, ROW, SIDE, paint},
    menus,
    ui::{
        floats::{Floats, Place, open_menu},
        icon, known, press,
        typist::{self, Start, Typed, Typist},
    },
};

/// How far in each step is.
const STEP: f32 = 18.0;
/// The name of the field one looks for layers in.
const FIND: &str = "find";

/// The keyboard should go back to the canvas.
pub struct Leave;

/// Rows that are dragged to another place.
struct Dragged {
    name: SharedString,
}

impl Render for Dragged {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        div()
            .px(px(8.0))
            .py(px(4.0))
            .rounded(px(6.0))
            .bg(look.pick)
            .text_color(look.on_pick)
            .opacity(0.9)
            .child(self.name.clone())
    }
}

/// The layers of a page.
pub struct Layers {
    board: Option<Entity<Board>>,
    watch: Option<Subscription>,
    typist: Entity<Typist>,
    floats: Entity<Floats>,
    /// The layers whose rows are shown, for each design.
    open: HashMap<EntityId, HashSet<Path>>,
    rows: Vec<Row>,
    /// What somebody looks for.
    wanted: Option<Wanted>,
    /// The same as it was typed.
    words: SharedString,
    /// What was selected when this was last looked at, and on which page.
    seen: (Option<Id>, Vec<Path>),
    /// The row that ⇧ selects from.
    anchor: Option<Path>,
    /// Where dragged rows would go.
    over: Option<(usize, Over, Landing)>,
    scroll: UniformListScrollHandle,
    _heard: Subscription,
}

impl EventEmitter<Leave> for Layers {}

impl std::fmt::Debug for Layers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Layers")
            .field("rows", &self.rows.len())
            .finish_non_exhaustive()
    }
}

impl Layers {
    /// Without a design yet.
    pub fn new(floats: Entity<Floats>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let typist = cx.new(|cx| Typist::new(window, cx));
        cx.observe(&typist, |layers, typist, cx| {
            if typist.read(cx).is_in(FIND) {
                let words = typist.read(cx).typed(cx);
                layers.find(words, cx);
            }
            cx.notify();
        })
        .detach();
        let heard = cx.subscribe_in(&typist, window, |layers, _, event, _, cx| match event {
            Typed::Done { id, words } => layers.typed(id, words, cx),
            Typed::Over { is_taken } => {
                let first = layers.rows.first().map(|row| row.path.clone());
                let is_found = *is_taken && !layers.words.is_empty();
                if layers.wanted.take().is_some() {
                    // ⏎ selects the first one.
                    if let Some(path) = first.filter(|_| is_found) {
                        layers.go_to(&path, cx);
                    }
                    layers.refresh(cx);
                }
                cx.emit(Leave);
            }
            Typed::Step { .. } | Typed::Next { .. } => {}
        });
        Self {
            board: None,
            watch: None,
            typist,
            floats,
            open: HashMap::new(),
            rows: Vec::new(),
            wanted: None,
            words: SharedString::default(),
            seen: (None, Vec::new()),
            anchor: None,
            over: None,
            scroll: UniformListScrollHandle::new(),
            _heard: heard,
        }
    }

    /// The rows it shows.
    #[must_use]
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Shows the layers of another design, or none.
    pub fn show(&mut self, board: Option<Entity<Board>>, cx: &mut Context<Self>) {
        self.watch = board
            .as_ref()
            .map(|board| cx.observe(board, |layers, _, cx| layers.refresh(cx)));
        self.board = board;
        self.seen = (None, Vec::new());
        self.wanted = None;
        self.refresh(cx);
    }

    /// Forgets a design that is closed.
    pub fn forget(&mut self, board: EntityId) {
        self.open.remove(&board);
    }

    /// Looks at the design again.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let Some(own) = self.board.clone() else {
            self.rows.clear();
            cx.notify();
            return;
        };
        let board = own.read(cx);
        let (doc, page) = (board.doc().clone(), board.hand().page());
        let picked = board.hand().picked().to_vec();
        let open = self.open.entry(own.entity_id()).or_default();
        let is_new = self.seen.1 != picked || self.seen.0 != Some(page);
        if is_new {
            // What is selected can be seen in the list.
            for path in &picked {
                open.extend(holders(&doc, path));
            }
        }
        self.rows = match &self.wanted {
            Some(wanted) if wanted.is_anything() => rows(&doc, page, open),
            Some(wanted) => found(&doc, page, wanted),
            None => rows(&doc, page, open),
        };
        if is_new && self.wanted.is_none() {
            let first = picked.first();
            let at = first.and_then(|path| self.rows.iter().position(|row| row.path == *path));
            if let Some(at) = at {
                self.scroll.scroll_to_item(at, ScrollStrategy::Nearest);
            }
        }
        self.seen = (Some(page), picked);
        cx.notify();
    }

    /// Lets somebody type what they look for.
    pub fn begin_to_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.wanted.is_none() {
            self.words = SharedString::default();
        }
        let start = Start {
            id: FIND.into(),
            words: self.words.clone(),
            hint: "Find a layer".into(),
            ..Start::default()
        };
        self.wanted = Some(Wanted::new(&self.words));
        self.typist
            .update(cx, |typist, cx| typist.begin(start, window, cx));
    }

    fn find(&mut self, words: SharedString, cx: &mut Context<Self>) {
        self.wanted = Some(Wanted::new(&words));
        self.words = words;
        self.refresh(cx);
    }

    /// Shows all layers again.
    fn stop_looking(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.wanted = None;
        self.typist
            .update(cx, |typist, cx| typist.drop_it(window, cx));
        self.refresh(cx);
        cx.emit(Leave);
    }

    fn typed(&mut self, id: &str, words: &SharedString, cx: &mut Context<Self>) {
        if id == FIND {
            // What was found stays until somebody is done with it.
            return;
        }
        let row = self.rows.iter().find(|row| row.path.to_string() == id);
        if let Some(path) = row.map(|row| row.path.clone()) {
            self.with(cx, |hand| hand.name(&path, words));
        }
    }

    fn with(&self, cx: &mut Context<Self>, work: impl FnOnce(&mut Hand)) {
        if let Some(board) = &self.board {
            board.update(cx, |board, cx| board.with(cx, work));
        }
    }

    /// Selects a layer, on whichever page it is, and shows it.
    pub fn go_to(&self, path: &Path, cx: &mut Context<Self>) {
        let Some(board) = &self.board else { return };
        board.update(cx, |board, cx| {
            if let Some(page) = board.doc().page_of(path.first()) {
                board.turn_to(page, cx);
            }
            board.with(cx, |hand| {
                hand.pick(vec![path.clone()]);
                hand.bring_into_view(path);
            });
        });
    }

    /// Lets somebody give a layer another name.
    pub fn begin_to_name(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        if self.wanted.take().is_some() {
            self.refresh(cx);
        }
        let Some(at) = self.rows.iter().position(|row| row.path == *path) else {
            return;
        };
        self.scroll.scroll_to_item(at, ScrollStrategy::Nearest);
        let start = Start {
            id: path.to_string().into(),
            words: self.rows[at].name.to_string().into(),
            ..Start::default()
        };
        self.typist
            .update(cx, |typist, cx| typist.begin(start, window, cx));
    }

    fn click(
        &mut self,
        row: &Row,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.click_count() > 1 {
            self.begin_to_name(&row.path, window, cx);
            return;
        }
        // The keyboard is for what is selected from now on.
        self.typist
            .update(cx, |typist, cx| typist.finish(window, cx));
        cx.emit(Leave);
        if self.wanted.is_some() {
            self.go_to(&row.path, cx);
            return;
        }
        let keys = event.modifiers();
        let path = row.path.clone();
        let now = self.seen.1.clone();
        let picked = if is_command(keys) {
            let mut picked = now;
            if let Some(at) = picked.iter().position(|own| *own == path) {
                picked.remove(at);
            } else {
                picked.push(path.clone());
            }
            self.anchor = Some(path);
            picked
        } else if keys.shift && !now.is_empty() {
            let place = |path: &Path| self.rows.iter().position(|row| row.path == *path);
            let from = self.anchor.as_ref().or(now.first()).and_then(place);
            let (from, to) = (from.unwrap_or_default(), place(&path).unwrap_or_default());
            let between = self.rows.get(from.min(to)..=from.max(to));
            between
                .unwrap_or_default()
                .iter()
                .map(|row| row.path.clone())
                .collect()
        } else {
            self.anchor = Some(path.clone());
            vec![path]
        };
        self.with(cx, |hand| hand.pick(picked));
    }

    fn toggle(&mut self, path: &Path, is_all: bool, cx: &mut Context<Self>) {
        let Some(board) = self.board.clone() else {
            return;
        };
        let doc = board.read(cx).doc().clone();
        let open = self.open.entry(board.entity_id()).or_default();
        if open.contains(path) {
            open.retain(|own| own != path && !(is_all && holders(&doc, own).contains(path)));
        } else {
            open.insert(path.clone());
            if is_all && let Some(id) = path.as_id() {
                doc.walk(&id.into(), &mut |layer, _| {
                    open.insert(layer.id.into());
                    true
                });
            }
        }
        self.refresh(cx);
    }

    /// Hides everything that is in anything.
    pub fn close_all(&mut self, cx: &mut Context<Self>) {
        if let Some(board) = &self.board {
            self.open.remove(&board.entity_id());
        }
        self.refresh(cx);
    }

    fn open_menu(
        &mut self,
        path: &Path,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.seen.1.contains(path) {
            let path = path.clone();
            self.with(cx, |hand| hand.pick(vec![path]));
        }
        let Some(board) = self.board.clone() else {
            return;
        };
        // The canvas does what is chosen.
        cx.emit(Leave);
        let floats = self.floats.clone();
        let place = Place::At(event.position);
        window.defer(cx, move |window, cx| {
            open_menu(&floats, "layers", place, window, cx, move |menu, _, cx| {
                menus::layers(menu, board.read(cx).hand())
            });
        });
    }

    /// Rows are dragged over one of them.
    fn drag_over(&mut self, at: usize, event: &DragMoveEvent<Path>, cx: &mut Context<Self>) {
        let (bounds, pointer) = (event.bounds, event.event.position);
        if !bounds.contains(&pointer) {
            return;
        }
        let (Some(row), Some(board)) = (self.rows.get(at), &self.board) else {
            return;
        };
        let part = (pointer.y - bounds.top()) / bounds.size.height;
        let over = match part {
            ..0.3 => Over::Top,
            0.7.. => Over::Bottom,
            _ => Over::Middle,
        };
        let doc = board.read(cx).doc();
        let picked = &self.seen.1;
        let is_itself = picked.contains(&row.path)
            || holders(doc, &row.path)
                .iter()
                .any(|own| picked.contains(own));
        let landing = (!is_itself).then(|| landing(doc, row, over)).flatten();
        let next = landing.map(|landing| (at, over, landing));
        if self.over != next {
            self.over = next;
            cx.notify();
        }
    }

    fn drop(&mut self, cx: &mut Context<Self>) {
        if let Some((.., landing)) = self.over.take() {
            // Somebody wants to see where it has gone.
            if let Some(board) = &self.board {
                let open = self.open.entry(board.entity_id()).or_default();
                open.insert(landing.into.clone());
            }
            self.with(cx, |hand| hand.put_in(&landing.into, landing.at));
        }
        cx.notify();
    }

    fn draw_rows(
        &mut self,
        range: Range<usize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let look = Look::of(cx);
        let (workers, hovered) = self.board.as_ref().map_or_default(|board| {
            let board = board.read(cx);
            let now = board.desk().engine().now();
            let workers = board.workers().iter();
            let workers: Vec<Worker> = workers.filter(|own| own.is_busy(now)).cloned().collect();
            (workers, board.hand().hovered().cloned())
        });
        let rows = self.rows.get(range.clone()).unwrap_or_default().to_vec();
        let mut all = Vec::with_capacity(rows.len());
        for (at, row) in range.zip(rows) {
            let id = row.path.as_id();
            let worker = id.and_then(|id| workers.iter().find(|own| own.on.contains(&id)));
            let dot = worker.map(|own| Busy::color_of(&own.who.to_string()));
            let is_hovered = hovered.as_ref() == Some(&row.path);
            all.push(self.draw_row(at, &row, dot, is_hovered, look, cx));
        }
        all
    }

    /// What marks where dragged rows would go.
    fn draw_landing(&self, at: usize, depth: usize, look: &'static Look) -> Option<AnyElement> {
        let (own, over, _) = self.over.as_ref()?;
        if *own != at {
            return None;
        }
        let line = div().absolute().right_0().bg(look.pick).h(px(2.0));
        let line = line.left(indent(depth));
        Some(match over {
            Over::Top => line.top(px(-1.0)).into_any_element(),
            Over::Bottom => line.bottom(px(-1.0)).into_any_element(),
            Over::Middle => div()
                .absolute()
                .inset_0()
                .border_1()
                .border_color(look.pick)
                .into_any_element(),
        })
    }

    fn draw_row(
        &self,
        at: usize,
        row: &Row,
        dot: Option<Color>,
        is_hovered: bool,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = SharedString::from(format!("row/{}", row.path));
        let name = SharedString::from(Arc::clone(&row.name));
        let is_picked = self.seen.1.contains(&row.path);
        let picked = &self.seen.1;
        let is_near = !is_picked
            && picked
                .iter()
                .any(|own| row.path.starts_with(own) && row.path != *own);
        let ink = match () {
            () if row.is_hidden || row.is_faint => look.faint,
            () if is_picked || row.depth == 0 => look.text,
            () => look.mute,
        };
        let label = SharedString::from("The layer's name");
        let typed = typist::editor(&self.typist, &row.path.to_string(), &label, cx);
        let is_typed = typed.is_some();
        let (own, menu, hover) = (row.clone(), row.path.clone(), row.path.clone());
        known(id.clone())
            .group(id.clone())
            .role(Role::TreeItem)
            .aria_label(name.clone())
            .aria_level(row.depth + 1)
            .aria_selected(is_picked)
            .when_some(
                row.opens,
                gpui_kit::StatefulInteractiveElement::aria_expanded,
            )
            .relative()
            .flex()
            .items_center()
            .gap(px(8.0))
            .w_full()
            .h(px(ROW))
            .pl(indent(row.depth))
            .pr(px(12.0))
            .text_color(ink)
            .whitespace_nowrap()
            .when(is_near, |own| own.bg(look.near_row))
            .when(is_hovered && !is_picked, |own| own.bg(look.raise))
            .when(is_picked, |own| own.bg(look.row))
            .children(Self::draw_twist(row, &id, look, cx))
            .child(
                div()
                    .flex_none()
                    .text_color(if row.mark.is_reuse() && !row.is_hidden {
                        look.reuse
                    } else {
                        look.faint
                    })
                    .child(icon(row.mark.icon(), 14.0)),
            )
            .child(match typed {
                Some(typed) => typed,
                None => div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(name.clone())
                    .into_any_element(),
            })
            .when(!is_typed, |own| {
                own.children(row.note.clone().map(|note| {
                    div()
                        .flex_none()
                        .max_w(px(110.0))
                        .truncate()
                        .text_color(look.faint)
                        .child(SharedString::from(note))
                }))
                .children(draw_marks(row, &id))
                .children(dot.map(|dot| {
                    let dot = div().size(px(7.0)).rounded_full().bg(paint(dot));
                    dot.flex_none()
                }))
                .child(self.draw_ends(row, &id, look, cx))
            })
            .children(self.draw_landing(at, row.depth, look))
            .on_hover(cx.listener(move |layers, is_over: &bool, _, cx| {
                let path = is_over.then(|| hover.clone());
                layers.with(cx, |hand| hand.point_at(path));
            }))
            .on_click(cx.listener(move |layers, event, window, cx| {
                layers.click(&own, event, window, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |layers, event, window, cx| {
                    layers.open_menu(&menu, event, window, cx);
                }),
            )
            .map(|own| self.draggable(own, at, row, name, cx))
            .into_any_element()
    }

    fn draggable(
        &self,
        own: crate::ui::Known,
        at: usize,
        row: &Row,
        name: SharedString,
        cx: &mut Context<Self>,
    ) -> crate::ui::Known {
        let is_part = row.path.as_id().is_none();
        if is_part || self.wanted.is_some() {
            return own;
        }
        let layers = cx.weak_entity();
        own.on_drag(row.path.clone(), move |path, _, _, cx| {
            let path = path.clone();
            layers
                .update(cx, |layers, cx| {
                    if !layers.seen.1.contains(&path) {
                        layers.with(cx, |hand| hand.pick(vec![path]));
                    }
                })
                .ok();
            cx.new(|_| Dragged { name: name.clone() })
        })
        .on_drag_move(
            cx.listener(move |layers, event: &DragMoveEvent<Path>, _, cx| {
                layers.drag_over(at, event, cx);
            }),
        )
        .on_drop(cx.listener(|layers, _: &Path, _, cx| layers.drop(cx)))
    }

    /// The arrow that opens a row, which shows with the pointer over it.
    fn draw_twist(
        row: &Row,
        group: &SharedString,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let is_open = row.opens?;
        let path = row.path.clone();
        let own = known(SharedString::from(format!("{group}/open")))
            .role(Role::Button)
            .aria_label(if is_open { "Close" } else { "Open" })
            .absolute()
            .left(indent(row.depth) - px(13.0))
            .top_0()
            .h_full()
            .w(px(13.0))
            .flex()
            .items_center()
            .text_color(look.faint)
            .hover(move |own| own.text_color(look.text))
            .invisible()
            .group_hover(group.clone(), gpui_kit::Styled::visible)
            .child(icon(
                if is_open {
                    "chevron-down"
                } else {
                    "chevron-right"
                },
                10.0,
            ))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |layers, event: &ClickEvent, _, cx| {
                layers.toggle(&path, event.modifiers().alt, cx);
                cx.stop_propagation();
            }));
        Some(own.into_any_element())
    }

    /// The buttons that lock and hide, which show with the pointer over the
    /// row, on top of what else is at its end.
    fn draw_ends(
        &self,
        row: &Row,
        group: &SharedString,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ends = [
            (
                row.is_locked,
                Act::Lock,
                "lock",
                "lock-open",
                "Unlock",
                "Lock",
            ),
            (row.is_hidden, Act::Hide, "eye-off", "eye", "Show", "Hide"),
        ];
        let end = |(is_on, act, on, off, undo, title): (
            bool,
            Act,
            &str,
            &str,
            &'static str,
            &'static str,
        )| {
            let path = row.path.clone();
            press::small(
                SharedString::from(format!("{group}/{on}")),
                if is_on { on } else { off },
                if is_on { undo } else { title },
                cx,
            )
            .size(px(20.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |layers, _, _, cx| {
                cx.stop_propagation();
                let path = path.clone();
                layers.with(cx, |hand| {
                    let before = hand.picked().to_vec();
                    hand.pick(vec![path]);
                    hand.act(act);
                    hand.pick(before);
                });
            }))
            .into_any_element()
        };
        let is_picked = self.seen.1.contains(&row.path);
        div()
            .absolute()
            .right(px(SIDE - 6.0))
            .top_0()
            .h_full()
            .pl(px(6.0))
            .flex()
            .items_center()
            .bg(if is_picked { look.row } else { look.raise })
            .invisible()
            .group_hover(group.clone(), gpui_kit::Styled::visible)
            .children(ends.into_iter().map(end))
            .into_any_element()
    }

    fn draw_heading(&self, look: &'static Look, cx: &mut Context<Self>) -> AnyElement {
        let label = SharedString::from("Find a layer");
        let typed = typist::editor(&self.typist, FIND, &label, cx);
        // One can go on with what was found while nobody types.
        let typed = typed.or_else(|| {
            self.wanted.as_ref()?;
            let own = known("find/words")
                .role(Role::TextInput)
                .aria_label(label.clone())
                .aria_value(self.words.clone())
                .flex_1()
                .min_w_0()
                .truncate()
                .cursor_text()
                .child(self.words.clone())
                .on_click(cx.listener(|layers, _, window, cx| layers.begin_to_find(window, cx)));
            Some(own.into_any_element())
        });
        let head = div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(39.0))
            .pt(px(6.0))
            .px(px(SIDE));
        match typed {
            Some(typed) => head
                .gap(px(8.0))
                .child(div().text_color(look.faint).child(icon("search", 13.0)))
                .child(typed)
                .child(
                    press::small("find/close", "x", "Stop looking", cx).on_click(
                        cx.listener(|layers, _, window, cx| layers.stop_looking(window, cx)),
                    ),
                )
                .into_any_element(),
            None => head
                .justify_between()
                .child(div().font_weight(FontWeight::SEMIBOLD).child("Layers"))
                .child(press::word("find", "Find a layer", cx).on_click(
                    cx.listener(|layers, _, window, cx| layers.begin_to_find(window, cx)),
                ))
                .into_any_element(),
        }
    }
}

/// What says that a layer is locked or hidden while the pointer is elsewhere.
fn draw_marks(row: &Row, group: &SharedString) -> Vec<AnyElement> {
    let marks = [(row.is_locked, "lock"), (row.is_hidden, "eye-off")];
    marks
        .into_iter()
        .filter(|(is_on, _)| *is_on)
        .map(|(_, name)| {
            div()
                .flex_none()
                .group_hover(group.clone(), gpui_kit::Styled::invisible)
                .child(icon(name, 13.0))
                .into_any_element()
        })
        .collect()
}

/// Where a row's icon is.
fn indent(depth: usize) -> Pixels {
    #[expect(clippy::cast_precision_loss, reason = "nothing is that deep")]
    let depth = depth.min(12) as f32;
    px(SIDE + STEP * depth)
}

impl Render for Layers {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        if !cx.has_active_drag() {
            self.over = None;
        }
        let count = self.rows.len();
        let nothing = match &self.wanted {
            Some(wanted) if !wanted.is_anything() => "No layer is called that",
            _ => "Draw something, or ask an agent to",
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(self.draw_heading(look, cx))
            .map(|own| {
                if count == 0 {
                    return own.child(
                        div()
                            .px(px(SIDE))
                            .py(px(6.0))
                            .text_color(look.faint)
                            .child(nothing),
                    );
                }
                own.child(
                    uniform_list(
                        "layers",
                        count,
                        cx.processor(|layers, range, window, cx| {
                            layers.draw_rows(range, window, cx)
                        }),
                    )
                    .track_scroll(&self.scroll)
                    .flex_1(),
                )
            })
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|layers, _, _, cx| {
                    if layers.over.take().is_some() {
                        cx.notify();
                    }
                }),
            )
    }
}

/// Whether anybody types in the list.
impl Layers {
    /// Whether somebody types a name, or looks for a layer.
    #[must_use]
    pub fn is_typing(&self, cx: &App) -> bool {
        self.typist.read(cx).id().is_some()
    }
}

#[cfg(test)]
#[path = "layers_tests.rs"]
mod tests;
