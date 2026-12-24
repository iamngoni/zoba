//
//  Zoba
//  palette.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Finds anything by a few letters: what is in the menus, layers, pages and
//! designs.

mod commands;

use std::{cmp::Reverse, ops::Range, path::PathBuf, rc::Rc};

use gpui_kit::{
    Action, AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle,
    Focusable, HighlightStyle, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    Role, SharedString, StatefulInteractiveElement as _, Styled as _, StyledText, Subscription,
    Window, div, prelude::FluentBuilder as _, px, uniform_list,
};
use zoba_doc::words_of;
use zoba_file::{Id, Path};
use zoba_mcp::Desk;
use zoba_panel::{
    rows::{Mark, fitting},
    search::Wanted,
};

use crate::{
    board::Board,
    look::{Look, SMALL},
    settings,
    ui::{
        floats::{Floating, Leave},
        icon, known, rule,
        seek::{Seek, Sought},
    },
};

/// How wide it is.
const WIDE: f32 = 580.0;
/// How tall a line is.
const ROW: f32 = 34.0;
/// How many lines are seen at once.
const ROWS: usize = 11;
/// How far the lines are from the edges.
const SIDE: f32 = 6.0;
/// The most layers that are listed. Nobody goes through more.
const LAYERS: usize = 40;
/// How many of the things done last come first the next time.
const LAST: usize = 6;

/// What comes of choosing something.
#[derive(Debug)]
pub enum Does {
    /// What it does from the menus as well.
    Act(Box<dyn Action>),
    /// Goes to a layer, on whichever page it is.
    Layer(Path),
    /// Goes to a page.
    Page(Id),
    /// Opens a design, or goes to its tab.
    Design(PathBuf),
}

/// Something that can be found.
#[derive(Debug)]
pub struct Entry {
    title: SharedString,
    /// What else it is found by.
    words: SharedString,
    icon: &'static str,
    /// Whether it is a component, or the use of one.
    is_reuse: bool,
    /// What or where it is.
    note: SharedString,
    /// The keys that do the same.
    key: Option<String>,
    /// Whether it is possible now.
    can: bool,
    /// Whether it is about what is selected.
    is_for_layers: bool,
    does: Does,
}

impl Entry {
    /// How a thing to do is remembered.
    fn name(&self) -> Option<String> {
        match &self.does {
            Does::Act(action) => Some(commands::name_of(&**action)),
            _ => None,
        }
    }
}

/// Somebody has chosen something.
#[derive(Clone, Debug)]
pub struct Chosen(pub Rc<Entry>);

impl Chosen {
    /// What comes of it.
    #[must_use]
    pub fn does(&self) -> &Does {
        &self.0.does
    }
}

/// One line: what was found, and which letters of its name were looked for.
#[derive(Clone, Debug)]
struct Found {
    entry: Rc<Entry>,
    letters: Vec<Range<usize>>,
}

/// The field, and what fits it.
pub struct Palette {
    seek: Entity<Seek>,
    board: Option<Entity<Board>>,
    /// What there is besides layers: things to do first, then pages and
    /// designs.
    all: Vec<Rc<Entry>>,
    found: Vec<Found>,
    _watches: [Subscription; 2],
}

impl EventEmitter<Leave> for Palette {}
impl EventEmitter<Chosen> for Palette {}

impl Floating for Palette {}

impl std::fmt::Debug for Palette {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Palette")
            .field("found", &self.found.len())
            .finish_non_exhaustive()
    }
}

impl Focusable for Palette {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.seek.focus_handle(cx)
    }
}

/// The pages one can go to, which is none when there is only this one.
fn pages(board: &Board) -> Vec<Rc<Entry>> {
    let now = board.hand().page();
    let others = board.doc().pages().iter().filter(|page| page.id != now);
    let entry = |page: &zoba_file::Page| {
        Rc::new(Entry {
            title: page.name.to_string().into(),
            words: "page".into(),
            icon: "file",
            is_reuse: false,
            note: "Page".into(),
            key: None,
            can: true,
            is_for_layers: false,
            does: Does::Page(page.id),
        })
    };
    others.map(entry).collect()
}

impl Palette {
    /// For the design in front, if there is any.
    pub fn new(
        desk: &Desk,
        board: Option<&Entity<Board>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let hint = match board {
            Some(_) => "Find anything: something to do, a layer, a page or a design",
            None => "Find something to do, or a design",
        };
        let seek = cx.new(|cx| Seek::new(hint, 1, window, cx));
        let watches = [
            cx.subscribe(&seek, |own, _, sought: &Sought, cx| match sought {
                Sought::Words(_) => own.look_up(cx),
                Sought::Taken(at) => own.choose(*at, cx),
                Sought::Gone => cx.emit(Leave),
            }),
            cx.observe(&seek, |_, _, cx| cx.notify()),
        ];
        let mut all: Vec<Rc<Entry>> = Vec::new();
        {
            let board = board.map(|board| board.read(cx));
            all.extend(commands::all(board).into_iter().map(Rc::new));
            all.extend(board.map_or_default(pages));
        }
        let mut own = Self {
            seek,
            board: board.cloned(),
            all,
            found: Vec::new(),
            _watches: watches,
        };
        own.look_up(cx);
        own.look_for_designs(desk, cx);
        own
    }

    /// Finds out which designs there were, which are listed in a file.
    fn look_for_designs(&self, desk: &Desk, cx: &mut Context<Self>) {
        let engine = desk.engine().clone();
        let front = self.board.as_ref().map(|own| own.read(cx).design().path());
        let read = cx.background_spawn(async move { engine.recent() });
        cx.spawn(async move |own, cx| {
            let recent = read.await.into_iter();
            let others = recent.filter(|known| front.as_ref() != Some(&known.path));
            let entry = |path: PathBuf| {
                let name = path.file_stem().unwrap_or_default().to_string_lossy();
                let folder = path.parent().and_then(std::path::Path::file_name);
                let folder = folder.unwrap_or_default().to_string_lossy();
                Rc::new(Entry {
                    title: name.into_owned().into(),
                    words: format!("design file {folder}").into(),
                    icon: "pen-tool",
                    is_reuse: false,
                    note: format!("Design in {folder}").into(),
                    key: None,
                    can: true,
                    is_for_layers: false,
                    does: Does::Design(path),
                })
            };
            let entries: Vec<_> = others.map(|known| entry(known.path)).collect();
            let done = own.update(cx, |own: &mut Self, cx| {
                own.all.extend(entries);
                own.look_up(cx);
            });
            // Nobody looks for anything any more.
            done.ok();
        })
        .detach();
    }

    fn look_up(&mut self, cx: &mut Context<Self>) {
        let words = self.seek.read(cx).words(cx);
        let wanted = Wanted::new(&words);
        self.found = if wanted.is_anything() {
            self.usual(cx)
        } else {
            self.fitting(&wanted, cx)
        };
        // What can't be done now is at the end, and only there to be seen.
        let count = self.found.iter().filter(|own| own.entry.can).count();
        self.seek.update(cx, |seek, cx| seek.found(count, cx));
        cx.notify();
    }

    /// Before somebody types anything: what they did last, what can be done
    /// with what is selected, and everything else that is possible now.
    fn usual(&self, cx: &App) -> Vec<Found> {
        let last = settings::of(cx).done;
        let place = |entry: &Entry| {
            let name = entry.name()?;
            last.iter().position(|own| *own == name)
        };
        let acts = self.all.iter();
        let acts = acts.filter(|own| own.can && matches!(own.does, Does::Act(_)));
        let mut acts: Vec<_> = acts.cloned().collect();
        acts.sort_by_key(|own| (place(own).unwrap_or(LAST), !own.is_for_layers));
        let found = |entry| Found {
            entry,
            letters: Vec::new(),
        };
        acts.into_iter().map(found).collect()
    }

    /// Everything that fits, the best first.
    fn fitting(&self, wanted: &Wanted, cx: &App) -> Vec<Found> {
        let mut all: Vec<(i32, Found)> = Vec::new();
        for entry in &self.all {
            let Some(fit) = wanted.fit(&entry.title, &entry.words) else {
                continue;
            };
            // There can be many layers with the name of something to do, and
            // that is rather meant.
            let more = match entry.does {
                _ if !entry.can => -1000,
                Does::Act(_) => 12,
                Does::Page(_) | Does::Design(_) => 8,
                Does::Layer(_) => 0,
            };
            let entry = Rc::clone(entry);
            let letters = fit.letters;
            all.push((fit.score + more, Found { entry, letters }));
        }
        if let Some(board) = &self.board {
            let board = board.read(cx);
            for (row, fit) in fitting(board.doc(), board.hand().page(), wanted, LAYERS) {
                let is_reuse = row.mark.is_reuse();
                // It has another name than what somebody looks for.
                let layer = row.path.as_id().and_then(|id| board.doc().layer(id));
                let said = layer.and_then(|own| words_of(own));
                let said = said.filter(|_| fit.letters.is_empty()).map(|own| {
                    let words: Vec<&str> = own.split_whitespace().collect();
                    format!("“{}”", words.join(" "))
                });
                let note = match (said, &row.note, row.mark) {
                    (Some(said), Some(note), _) => format!("{said} on {note}"),
                    (Some(said), None, _) => said,
                    (None, Some(note), _) => format!("On {note}"),
                    (None, None, Mark::Component | Mark::Variants) => "Component".to_owned(),
                    (None, None, _) => "Layer".to_owned(),
                };
                let entry = Entry {
                    title: row.name.into(),
                    words: SharedString::default(),
                    icon: row.mark.icon(),
                    is_reuse,
                    note: note.into(),
                    key: None,
                    can: true,
                    is_for_layers: false,
                    does: Does::Layer(row.path),
                };
                let (entry, letters) = (Rc::new(entry), fit.letters);
                all.push((fit.score, Found { entry, letters }));
            }
        }
        all.sort_by_key(|(score, _)| Reverse(*score));
        all.into_iter().map(|(_, found)| found).collect()
    }

    fn choose(&self, at: usize, cx: &mut Context<Self>) {
        let Some(found) = self.found.get(at).filter(|own| own.entry.can) else {
            return;
        };
        if let Some(name) = found.entry.name() {
            settings::change(cx, |own| {
                own.done.retain(|other| *other != name);
                own.done.insert(0, name);
                own.done.truncate(LAST);
            });
        }
        cx.emit(Chosen(Rc::clone(&found.entry)));
        cx.emit(Leave);
    }

    fn draw_row(&self, ix: usize, look: &'static Look, cx: &mut Context<Self>) -> AnyElement {
        let Found { entry, letters } = &self.found[ix];
        let is_at = entry.can && self.seek.read(cx).at() == ix;
        let ink = if entry.can { look.text } else { look.faint };
        let sign = if entry.is_reuse {
            look.reuse
        } else {
            look.faint
        };
        let lit = HighlightStyle {
            color: Some(if entry.can { look.pick } else { look.mute }),
            ..HighlightStyle::default()
        };
        let marked = letters.iter().map(|own| (own.clone(), lit));
        let title = StyledText::new(entry.title.clone()).with_highlights(marked);
        let end = |words: SharedString| {
            div()
                .flex_none()
                .max_w(px(260.0))
                .truncate()
                .text_size(px(SMALL))
                .text_color(look.faint)
                .child(words)
        };
        let key = entry.key.clone().map(SharedString::from);
        let line = known(("found", ix))
            .role(Role::ListBoxOption)
            .aria_label(entry.title.clone())
            .aria_selected(is_at)
            .flex()
            .items_center()
            .gap(px(10.0))
            .h(px(ROW))
            .px(px(10.0))
            .rounded(px(7.0))
            .whitespace_nowrap()
            .text_color(ink)
            .when(is_at, |own| own.bg(look.row))
            .when(entry.can && !is_at, |own| {
                own.hover(move |own| own.bg(look.raise))
            })
            .child(
                div()
                    .flex_none()
                    .text_color(sign)
                    .child(icon(entry.icon, 15.0)),
            )
            .child(div().flex_1().min_w_0().truncate().child(title))
            .when(!entry.note.is_empty(), |own| {
                own.child(end(entry.note.clone()))
            })
            .children(key.map(end))
            .on_click(cx.listener(move |own, _, _, cx| own.choose(ix, cx)));
        div().w_full().px(px(SIDE)).child(line).into_any_element()
    }
}

impl Render for Palette {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let count = self.found.len();
        #[expect(clippy::cast_precision_loss, reason = "there are a few of them")]
        let high = count.min(ROWS) as f32 * ROW;
        let list = uniform_list(
            "found",
            count,
            cx.processor(move |own: &mut Self, range: Range<usize>, _, cx| {
                range.map(|ix| own.draw_row(ix, look, cx)).collect()
            }),
        )
        .track_scroll(self.seek.read(cx).scroll())
        .w_full()
        .h(px(high));
        div()
            .flex()
            .flex_col()
            .w(px(WIDE))
            .child(self.seek.clone())
            .child(rule(cx))
            .child(if count == 0 {
                div()
                    .px(px(SIDE + 10.0))
                    .py(px(14.0))
                    .text_color(look.mute)
                    .child("Nothing here is called that.")
                    .into_any_element()
            } else {
                div().py(px(SIDE)).child(list).into_any_element()
            })
    }
}

#[cfg(test)]
#[path = "palette_tests.rs"]
mod tests;
