//
//  Zoba
//  history.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Everything that was done to a design, by whom, and what it looked like
//! before and after. From here one can go back to any of it.

mod draw;
mod pictures;

use std::{ops::Range, sync::Arc, time::Duration};

use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyBinding,
    MouseDownEvent, ScrollStrategy, Subscription, Task, UniformListScrollHandle, Window, actions,
};
use jiff::tz::TimeZone;
use zoba_engine::{Author, Version};
use zoba_panel::{
    past::{Line, Step, lines, steps},
    search::Wanted as Words,
};

use self::pictures::{Maker, Shown, Wanted};
use crate::{
    board::Board,
    look::Look,
    settings,
    ui::{
        ask::{Question, ask},
        floats::{Floating, Floats, Leave, Place},
        follow::Dragged,
        frame,
        seek::{Seek, Sought},
        split,
    },
};

/// How big it is at most.
const SIZE: (f32, f32) = (1120.0, 720.0);
/// How much of the window can be seen beside it, on both sides together.
const BESIDE: f32 = 96.0;
/// How wide the list is at most, and for the width of everything.
const LIST: (f32, f32) = (330.0, 0.38);
/// How tall what stands over the pictures is, and what is under them.
const HEAD: f32 = 66.0;
const FOOT: f32 = 54.0;
/// How far pictures are from the edges.
const EDGE: f32 = 22.0;
/// How many versions are read at once, and how many at most.
const EACH: usize = 500;
const MOST: usize = 20_000;
/// How long somebody has to look at a line before its pictures are made.
const PAUSE: Duration = Duration::from_millis(80);

actions!(
    history,
    [
        /// Makes the design as it was after the change that is looked at.
        GoBack,
    ]
);

/// Lets its key work.
pub fn init(cx: &mut App) {
    const GO: &str = if cfg!(target_os = "macos") {
        "cmd-enter"
    } else {
        "ctrl-enter"
    };
    cx.bind_keys([KeyBinding::new(GO, GoBack, Some("History"))]);
}

/// What somebody wants to do about a change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wish {
    /// Make the design as it was right after it.
    GoBack(Step),
    /// Take back this one, and leave what was done since.
    TakeBack(Step),
    /// Open the design as it was right after it, as a file of its own.
    Copy(Step),
}

/// The list, and what there is to see of one of its lines.
pub struct History {
    seek: Entity<Seek>,
    board: Entity<Board>,
    floats: Entity<Floats>,
    zone: TimeZone,
    /// The versions that were read, newest first.
    versions: Vec<Version>,
    /// Whether these are all there are.
    is_whole: bool,
    /// The design's version when it was last asked for new ones.
    asked: u64,
    reading: Option<Task<()>>,
    steps: Vec<Step>,
    /// The steps that fit what somebody looks for, and the letters of their
    /// titles that do.
    found: Vec<(usize, Vec<Range<usize>>)>,
    lines: Vec<Line>,
    scroll: UniformListScrollHandle,
    /// The version to go to once it has been read.
    sought: Option<u64>,
    /// What the pictures are of, or will be.
    wanted: Option<Wanted>,
    shown: Option<Shown>,
    making: Option<Task<()>>,
    /// How wide somebody dragged the list of changes, or `None` for the usual.
    list_wide: Option<f32>,
    /// Start width and pointer x while the divider is dragged.
    sizing: Option<(f32, f32)>,
    _watches: [Subscription; 4],
}

impl EventEmitter<Leave> for History {}
impl EventEmitter<Wish> for History {}

impl Floating for History {}

impl std::fmt::Debug for History {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("History")
            .field("versions", &self.versions.len())
            .field("steps", &self.steps.len())
            .finish_non_exhaustive()
    }
}

impl Focusable for History {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.seek.focus_handle(cx)
    }
}

/// How big it is in this window.
fn size(window: &Window) -> (f32, f32) {
    let own = frame(window).size;
    let fit = |most: f32, there: f32| most.min(there - BESIDE).max(200.0);
    (
        fit(SIZE.0, f32::from(own.width)),
        fit(SIZE.1, f32::from(own.height)),
    )
}

/// How wide the list is in all of this.
fn list_of(wide: f32) -> f32 {
    LIST.0.min(wide * LIST.1)
}

impl History {
    /// Everything that was done to the design on a board. `at` is the version
    /// to look at first, or else it is the latest.
    pub fn new(
        board: &Entity<Board>,
        floats: &Entity<Floats>,
        at: Option<u64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let seek = cx.new(|cx| Seek::new("Find a change", 1, window, cx));
        let watches = [
            cx.subscribe_in(&seek, window, |own, _, sought: &Sought, window, cx| {
                match sought {
                    Sought::Words(_) => {
                        own.look_up(None, cx);
                        own.look(window, cx);
                    }
                    // Going back is only done on purpose.
                    Sought::Taken(_) => {}
                    Sought::Gone => cx.emit(Leave),
                }
            }),
            cx.observe_in(&seek, window, |own, _, window, cx| {
                own.show_line(cx);
                own.look(window, cx);
            }),
            cx.observe_in(board, window, |own, _, window, cx| own.read(window, cx)),
            cx.observe_window_bounds(window, |own, window, cx| own.look(window, cx)),
        ];
        let mut own = Self {
            seek,
            board: board.clone(),
            floats: floats.clone(),
            zone: TimeZone::system(),
            versions: Vec::new(),
            is_whole: false,
            asked: 0,
            reading: None,
            steps: Vec::new(),
            found: Vec::new(),
            lines: Vec::new(),
            scroll: UniformListScrollHandle::new(),
            sought: at,
            wanted: None,
            shown: None,
            making: None,
            list_wide: settings::of(cx).panels.history,
            sizing: None,
            _watches: watches,
        };
        own.read(window, cx);
        own
    }

    /// The step that somebody looks at.
    fn step(&self, cx: &App) -> Option<&Step> {
        let (at, _) = self.found.get(self.seek.read(cx).at())?;
        self.steps.get(*at)
    }

    fn now(&self, cx: &App) -> i64 {
        self.board.read(cx).desk().engine().now() / 1000
    }

    /// What to read next: what was done since the last time, or else what is
    /// older than everything that was read.
    fn next(&mut self, cx: &App) -> Option<(Option<u64>, usize)> {
        let now = self.board.read(cx).design().now().revision;
        let newest = self.versions.first().map(|own| own.revision);
        match newest {
            Some(newest) if now > newest.max(self.asked) => {
                self.asked = now;
                let new = usize::try_from(now - newest).unwrap_or(EACH);
                Some((None, new.min(MOST)))
            }
            Some(_) => {
                let goes_on = !self.is_whole && self.versions.len() < MOST;
                let oldest = self.versions.last().filter(|_| goes_on)?;
                Some((Some(oldest.revision), EACH))
            }
            None if self.is_whole => None,
            None => Some((None, EACH)),
        }
    }

    /// Reads everything there is, and what is new, beside the window.
    fn read(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.reading.is_some() {
            // It looks for what is new before it is done.
            return;
        }
        let design = self.board.read(cx).design().clone();
        self.reading = Some(cx.spawn_in(window, async move |own, cx| {
            loop {
                let next = own.update(cx, |own, cx| {
                    let next = own.next(cx);
                    if next.is_none() {
                        own.reading = None;
                    }
                    next
                });
                // The dialog may be gone by now.
                let Ok(Some((before, most))) = next else {
                    return;
                };
                let design = design.clone();
                let read = cx.background_spawn(async move { design.history(before, most) });
                let read = read.await;
                let done = own.update_in(cx, |own, window, cx| {
                    own.take_in(read, before.is_some() || own.versions.is_empty(), most, cx);
                    own.look(window, cx);
                });
                if done.is_err() {
                    return;
                }
            }
        }));
    }

    /// Takes in versions that were read. They are older than all the others,
    /// or newer.
    fn take_in(
        &mut self,
        read: Vec<Version>,
        are_older: bool,
        asked: usize,
        cx: &mut Context<Self>,
    ) {
        let at = self.sought.or_else(|| Some(self.step(cx)?.version()));
        if are_older {
            self.is_whole = read.len() < asked;
            self.versions.extend(read);
        } else {
            let newest = self.versions.first().map_or(0, |own| own.revision);
            let new = read.into_iter().filter(|own| own.revision > newest);
            let new: Vec<Version> = new.collect();
            self.versions.splice(0..0, new);
        }
        self.look_up(at, cx);
    }

    /// Lists what fits the words that somebody looks for, and goes to a
    /// version of these, or to the latest.
    fn look_up(&mut self, at: Option<u64>, cx: &mut Context<Self>) {
        self.steps = steps(&self.versions, self.is_whole);
        let words = Words::new(&self.seek.read(cx).words(cx));
        let fitting = self.steps.iter().enumerate().filter_map(|(at, step)| {
            if words.is_anything() {
                return Some((at, Vec::new()));
            }
            let who = step.who().unwrap_or_default();
            let fit = words.fit(step.title(), &format!("{who} {}", step.what))?;
            Some((at, fit.letters))
        });
        self.found = fitting.collect();
        let listed = self.found.iter().map(|(at, _)| &self.steps[*at]);
        self.lines = lines(listed, self.now(cx), &self.zone);
        let place = at.and_then(|at| {
            let mut own = self.found.iter();
            own.position(|(own, _)| self.steps[*own].versions.contains(&at))
        });
        if place.is_some() {
            self.sought = None;
        }
        let count = self.found.len();
        self.seek.update(cx, |seek, cx| {
            seek.found(count, cx);
            if let Some(place) = place {
                seek.go_to(place, cx);
            }
        });
        cx.notify();
    }

    /// Brings the line that somebody looks at into view, with its heading.
    fn show_line(&self, cx: &mut Context<Self>) {
        let at = self.seek.read(cx).at();
        let mut lines = self.lines.iter();
        if let Some(line) = lines.position(|own| *own == Line::Step(at)) {
            let is_first = matches!(
                line.checked_sub(1).map(|above| &self.lines[above]),
                Some(Line::Day(_))
            );
            if is_first {
                self.scroll
                    .scroll_to_item(line - 1, ScrollStrategy::Nearest);
            } else {
                self.scroll.scroll_to_item(line, ScrollStrategy::Nearest);
            }
        }
        cx.notify();
    }

    /// Has the pictures made of what somebody looks at.
    fn look(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(step) = self.step(cx) else {
            self.wanted = None;
            self.making = None;
            self.shown = None;
            return;
        };
        let (wide, high) = size(window);
        let wanted = Wanted {
            versions: (*step.versions.start(), *step.versions.end()),
            has_before: step.by.is_some(),
            room: (
                wide - self.list_width(wide) - EDGE * 2.0,
                high - HEAD - FOOT - EDGE * 2.0,
            ),
            scale: window.scale_factor(),
        };
        if self.wanted.as_ref() == Some(&wanted) {
            return;
        }
        self.wanted = Some(wanted.clone());
        let maker = self.maker(cx);
        let pause = self.shown.is_some().then_some(PAUSE);
        self.making = Some(cx.spawn(async move |own, cx| {
            if let Some(pause) = pause {
                // Somebody may go through many lines.
                cx.background_executor().timer(pause).await;
            }
            let made = cx.background_spawn(async move { maker.make(&wanted) });
            let made = made.await;
            let done = own.update(cx, |own, cx| {
                own.shown = Some(made);
                cx.notify();
            });
            done.ok();
        }));
    }

    fn maker(&self, cx: &App) -> Maker {
        let board = self.board.read(cx);
        // These go their own way, so that the canvas doesn't lose what it has.
        let mut views = board.desk().views(board.design()).branch();
        views.see_in(board.hand().view().theme().clone());
        Maker {
            design: board.design().clone(),
            views: Arc::new(views),
            page: board.hand().page(),
            folder: board.folder(),
            ground: Look::of(cx).canvas,
        }
    }

    /// Whether the design is still as it was right after the step that
    /// somebody looks at.
    fn is_now(&self, cx: &App) -> bool {
        let now = self.board.read(cx).design().now().revision;
        self.step(cx).is_some_and(|step| step.version() == now)
    }

    /// Says what somebody wants, and goes.
    fn wish(&self, wish: impl FnOnce(Step) -> Wish, cx: &mut Context<Self>) {
        if let Some(step) = self.step(cx).cloned() {
            // Whatever comes after its going isn't heard.
            cx.emit(wish(step));
            cx.emit(Leave);
        }
    }

    /// Lets somebody give the version a name, or take that away.
    fn ask_name(&self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        let Some(step) = self.step(cx) else { return };
        let (version, name) = (step.version(), step.name.clone());
        let question = Question {
            title: "What to call this version".into(),
            words: name.as_ref().map_or_default(ToString::to_string).into(),
            hint: if name.is_some() {
                "No name any more".into()
            } else {
                "Before the new home screen".into()
            },
            yes: "Keep".into(),
            can_be_empty: name.is_some(),
        };
        let own = cx.weak_entity();
        ask(
            &self.floats,
            place,
            question,
            window,
            cx,
            move |words, _, cx| {
                own.update(cx, |own, cx| own.name(version, words, cx)).ok();
            },
        );
    }

    /// Gives a version a name, or takes it away.
    fn name(&mut self, version: u64, words: String, cx: &mut Context<Self>) {
        let design = self.board.read(cx).design().clone();
        let named = cx.background_spawn(async move {
            if words.is_empty() {
                design.forget_name(version).map(|_| None)
            } else {
                let named = design.name_version_at(&Author::User, version, &words);
                named.map(|named| Some(named.name))
            }
        });
        cx.spawn(async move |own, cx| {
            let named = named.await;
            let done = own.update(cx, |own, cx| match named {
                Ok(name) => {
                    let mut all = own.versions.iter_mut();
                    if let Some(own) = all.find(|own| own.revision == version) {
                        own.name = name;
                    }
                    own.look_up(Some(version), cx);
                }
                Err(error) => {
                    let shown = own.shown.get_or_insert_default();
                    shown.trouble = Some(format!("This couldn't be named: {error}."));
                    cx.notify();
                }
            });
            done.ok();
        })
        .detach();
    }

    /// Goes to one of the lines.
    fn go_to(&self, at: usize, cx: &mut Context<Self>) {
        self.seek.update(cx, |seek, cx| seek.go_to(at, cx));
    }

    /// How wide the list of changes is inside a dialog `wide` points across.
    fn list_width(&self, wide: f32) -> f32 {
        split::history_list(self.list_wide, list_of(wide), wide)
    }

    /// Starts dragging the divider between the list and the pictures, or resets
    /// it on a double click.
    fn press_split(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.click_count >= 2 {
            self.list_wide = None;
            self.sizing = None;
            settings::change(cx, |kept| kept.panels.history = None);
            self.look(window, cx);
            cx.notify();
            return;
        }
        let (wide, _) = size(window);
        self.sizing = Some((self.list_width(wide), f32::from(event.position.x)));
        cx.notify();
    }

    /// Follows the pointer while the divider is dragged.
    fn drag_split(&mut self, dragged: Dragged, window: &mut Window, cx: &mut Context<Self>) {
        match dragged {
            Dragged::Done => {
                if self.sizing.take().is_some() {
                    let wide = self.list_wide;
                    settings::change(cx, |kept| kept.panels.history = wide);
                    self.look(window, cx);
                    cx.notify();
                }
            }
            Dragged::To(at, _) => {
                let Some((start_size, start_x)) = self.sizing else {
                    return;
                };
                let (wide, _) = size(window);
                let max = split::history_max(wide);
                let min = split::HISTORY_MIN.min(max);
                let next = split::moved(start_size, start_x, f32::from(at.x), 1.0, min, max);
                self.list_wide = Some(next);
                self.look(window, cx);
                cx.notify();
            }
        }
    }
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
