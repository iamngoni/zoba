//
//  Zoba
//  exporter.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The box under "Export": everything that can be made of what is selected
//! and of the design's variables, what that looks like, and how to get it.

mod source;

use std::{sync::Arc, time::Duration};

use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, HighlightStyle, InteractiveElement as _, IntoElement, KeyBinding, ObjectFit,
    ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, StyledText, Task, Toggled, Window, actions, div, img,
    prelude::FluentBuilder as _, px, uniform_list,
};
use zoba_export::Kind;
use zoba_panel::export::{Choice, Extra, LINES, Line, Of, SCALES, Things, Tone, tones};

pub use self::source::Source;
use self::source::{Peek, Seen};
use crate::{
    board::Board,
    keys::shown,
    look::{FIELD, Look, SMALL, paint},
    settings,
    ui::{
        floats::{Floating, Leave},
        known, press, rule,
        swatch::squares,
        tip::tip,
    },
};

/// How wide it is.
const WIDE: f32 = 452.0;
/// The space at its sides.
const SIDE: f32 = 16.0;
/// How tall the first look is.
const TALL: f32 = 236.0;
/// The space around a picture in it.
const AROUND: f32 = 14.0;
/// How tall a line of code is.
const LINE: f32 = 16.0;
/// How wide the words before the kinds are.
const LABEL: f32 = 72.0;
/// How long to wait before a first look is made, while somebody goes from one
/// to the next.
const PAUSE: Duration = Duration::from_millis(60);
/// How many remarks are shown.
const REMARKS: usize = 3;

actions!(
    exporter,
    [
        /// The kind before.
        GoLeft,
        /// The kind after.
        GoRight,
        /// The line of kinds above.
        GoUp,
        /// The line of kinds below.
        GoDown,
        /// Puts the files somewhere.
        Save,
        /// Takes the only one to the clipboard.
        Copy,
    ]
);

/// The keys that work in it.
pub fn init(cx: &mut App) {
    const COPY: &str = if cfg!(target_os = "macos") {
        "cmd-c"
    } else {
        "ctrl-c"
    };
    let here = Some("Exporter");
    cx.bind_keys([
        KeyBinding::new("left", GoLeft, here),
        KeyBinding::new("right", GoRight, here),
        KeyBinding::new("up", GoUp, here),
        KeyBinding::new("down", GoDown, here),
        KeyBinding::new("enter", Save, here),
        KeyBinding::new(COPY, Copy, here),
    ]);
}

/// What somebody wants done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    /// Put the files somewhere.
    Save,
    /// Take the only one to the clipboard.
    Copy,
}

/// The box.
pub struct Exporter {
    source: Source,
    choice: Choice,
    peek: Option<Peek>,
    making: Option<Task<()>>,
    /// How many pixels a point has.
    scale: f32,
    focus: FocusHandle,
}

impl EventEmitter<Leave> for Exporter {}
impl EventEmitter<Wish> for Exporter {}
impl Floating for Exporter {}

impl std::fmt::Debug for Exporter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Exporter")
            .field("choice", &self.choice)
            .finish_non_exhaustive()
    }
}

impl Focusable for Exporter {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// What somebody chose the last time, for what there is now.
pub fn last(things: &Things, is_picked: bool, cx: &App) -> Choice {
    let mut choice = settings::of(cx).export;
    // Somebody who selects something wants that.
    if is_picked || !things.has(choice.of) {
        choice.of = Of::Layers;
    }
    if !things.has(choice.of) && things.has(Of::Variables) {
        choice.of = Of::Variables;
    }
    choice
}

impl Exporter {
    /// The box for what is selected on a board, or for its page.
    pub fn new(board: &Entity<Board>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let own = board.read(cx);
        let is_picked = !own.hand().picked().is_empty();
        let source = Source::of(own);
        let choice = last(&source.things, is_picked, cx);
        let mut own = Self {
            source,
            choice,
            peek: None,
            making: None,
            scale: window.scale_factor(),
            focus: cx.focus_handle(),
        };
        own.look(cx);
        own
    }

    /// What there is to export, and how.
    #[must_use]
    pub fn order(&self) -> (Source, Choice) {
        (self.source.clone(), self.choice.clone())
    }

    /// Changes what is chosen, and remembers it.
    fn choose(&mut self, change: impl FnOnce(&mut Choice, &Things), cx: &mut Context<Self>) {
        let mut next = self.choice.clone();
        change(&mut next, &self.source.things);
        if next == self.choice {
            return;
        }
        self.choice = next.clone();
        settings::change(cx, |own| own.export = next);
        self.look(cx);
        cx.notify();
    }

    /// Makes a first look at what is chosen, beside the window.
    fn look(&mut self, cx: &mut Context<Self>) {
        let (source, choice, scale) = (self.source.clone(), self.choice.clone(), self.scale);
        self.making = Some(cx.spawn(async move |own, cx| {
            cx.background_executor().timer(PAUSE).await;
            let room = (WIDE - 2.0 * (SIDE + AROUND), TALL - 2.0 * AROUND);
            let made = cx.background_spawn(async move { source.peek(&choice, room, scale) });
            let made = made.await;
            let done = own.update(cx, |own, cx| {
                own.peek = Some(made);
                cx.notify();
            });
            // It may be closed by now.
            done.ok();
        }));
    }

    /// Whether there is anything to make a file of.
    const fn is_ready(&self) -> bool {
        self.source.things.has(self.choice.of)
    }

    fn wish(&self, wish: Wish, cx: &mut Context<Self>) {
        let can = match wish {
            Wish::Save => self.is_ready(),
            Wish::Copy => self.choice.can_be_copied(&self.source.things),
        };
        if can {
            cx.emit(wish);
            cx.emit(Leave);
        }
    }

    /// Kinds that are alike, beside each other.
    fn draw_line(
        &self,
        line: &'static Line,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let has_any = self.source.things.has(line.of);
        let kinds = line.kinds.iter().map(|kind| {
            let (of, kind) = (line.of, *kind);
            let id = SharedString::from(format!("export/{}/{}", line.title, kind.title()));
            let own = press::choice(id, kind.title(), self.choice.is_on(of, kind), look);
            if !has_any {
                return own.opacity(0.4);
            }
            own.on_click(cx.listener(move |own, _, _, cx| {
                own.choose(|choice, _| choice.take(of, kind), cx);
            }))
        });
        let kinds: Vec<_> = kinds.collect();
        div()
            .flex()
            .items_center()
            .h(px(28.0))
            .child(
                div()
                    .flex_none()
                    .w(px(LABEL))
                    .text_color(look.faint)
                    .child(line.title),
            )
            // Their words begin where the others begin.
            .child(div().flex().gap(px(2.0)).ml(px(-8.0)).children(kinds))
            .into_any_element()
    }

    /// What the file would be.
    fn draw_peek(&self, look: &'static Look) -> AnyElement {
        let own = known("export/look")
            .role(Role::Image)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(px(TALL))
            .rounded(px(8.0))
            .border_1()
            .border_color(look.line)
            .bg(paint(look.canvas))
            .overflow_hidden();
        let Some(peek) = &self.peek else {
            return own.aria_label("On its way").into_any_element();
        };
        // Until there is one of this choice, the one before it is only a shade
        // of itself.
        let is_late = peek.of != self.choice;
        let own = own.when(is_late, |own| own.opacity(0.4));
        match &peek.seen {
            Err(why) => own
                .aria_label(SharedString::from(why.clone()))
                .px(px(40.0))
                .text_center()
                .text_color(look.mute)
                .child(SharedString::from(why.clone()))
                .into_any_element(),
            Ok(Seen::Picture { image, size }) => own
                .aria_label("What it looks like")
                .child(
                    div()
                        .relative()
                        .w(px(size.0))
                        .h(px(size.1))
                        // The last pixels of a picture may be only half there.
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .left_0()
                                .right(px(1.0 / self.scale))
                                .bottom(px(1.0 / self.scale))
                                .child(squares(look)),
                        )
                        .child(
                            img(Arc::clone(image))
                                .absolute()
                                .inset_0()
                                .size_full()
                                .object_fit(ObjectFit::Fill),
                        ),
                )
                .into_any_element(),
            Ok(Seen::Code { kind, lines }) => {
                let first = lines.first().cloned().unwrap_or_default();
                own.aria_label(first)
                    .child(Self::draw_code(*kind, lines, look))
                    .into_any_element()
            }
        }
    }

    fn draw_code(
        kind: Kind,
        lines: &Arc<[SharedString]>,
        look: &'static Look,
    ) -> impl IntoElement + use<> {
        let lines = Arc::clone(lines);
        uniform_list(
            "export/code",
            lines.len(),
            move |range: std::ops::Range<usize>, _, _| {
                let own = lines[range].iter().map(|line| {
                    let tones = tones(line, kind).into_iter().map(|(at, tone)| {
                        let color = match tone {
                            Tone::Remark => look.faint,
                            Tone::Quote => look.reuse,
                            Tone::Color => look.warn,
                        };
                        let style = HighlightStyle {
                            color: Some(color),
                            ..HighlightStyle::default()
                        };
                        (at, style)
                    });
                    div()
                        .w_full()
                        .h(px(LINE))
                        .px(px(12.0))
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .child(StyledText::new(line.clone()).with_highlights(tones))
                });
                own.collect::<Vec<_>>()
            },
        )
        .size_full()
        .py(px(8.0))
        .font_family("Menlo")
        .text_size(px(10.5))
        .line_height(px(LINE))
    }

    /// How big, and what else.
    fn draw_wants(&self, look: &'static Look, cx: &mut Context<Self>) -> Option<AnyElement> {
        let has_sizes = self.choice.of == Of::Layers && self.choice.layers.has_pixels();
        let has_page = self.source.has_page();
        let extras = self.choice.extras().iter();
        let extras: Vec<Extra> = extras
            .copied()
            .filter(|extra| has_page || *extra != Extra::Page)
            .collect();
        if !has_sizes && extras.is_empty() {
            return None;
        }
        let sizes = SCALES.map(|scale| {
            let words: &'static str = ["1x", "2x", "3x", "4x"][usize::from(scale - 1)];
            let id = SharedString::from(format!("export/{words}"));
            press::choice(id, words, self.choice.has_scale(scale), look)
                .tooltip(tip(
                    if cfg!(target_os = "macos") {
                        "Press ⇧ too to have several"
                    } else {
                        "Press Shift too to have several"
                    },
                    None,
                ))
                .on_click(
                    cx.listener(move |own, event: &gpui_kit::ClickEvent, _, cx| {
                        let is_too = event.modifiers().shift;
                        own.choose(|choice, _| choice.take_scale(scale, is_too), cx);
                    }),
                )
        });
        let extras = extras.into_iter().map(|extra| {
            let is_on = self.choice.has(extra);
            known(SharedString::from(format!("export/{}", extra.title())))
                .role(Role::Switch)
                .aria_label(extra.title())
                .aria_toggled(if is_on { Toggled::True } else { Toggled::False })
                .flex()
                .items_center()
                .gap(px(8.0))
                .h(px(FIELD))
                .text_color(look.mute)
                .hover(move |own| own.text_color(look.text))
                .tooltip(tip(extra.about(), None))
                .child(press::switch(Some(is_on), look))
                .child(extra.title())
                .on_click(cx.listener(move |own, _, _, cx| {
                    own.choose(|choice, _| choice.turn(extra), cx);
                }))
        });
        let extras: Vec<_> = extras.collect();
        let own = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(18.0))
            .pt(px(8.0))
            .when(has_sizes, |own| {
                own.child(div().flex().gap(px(2.0)).ml(px(-8.0)).children(sizes))
            })
            .children(extras);
        Some(own.into_any_element())
    }

    /// What isn't quite as it is in the design.
    fn draw_notes(&self, look: &'static Look) -> Option<AnyElement> {
        let notes = &self.peek.as_ref()?.notes;
        if notes.is_empty() {
            return None;
        }
        let mut lines: Vec<String> = notes.iter().take(REMARKS).cloned().collect();
        if notes.len() > REMARKS {
            lines.push(format!("And {} more of these.", notes.len() - REMARKS));
        }
        let lines = lines.into_iter().map(|line| {
            let line = crate::window::files::sentence(&line);
            div().child(SharedString::from(line))
        });
        let own = known("export/notes")
            .role(Role::Note)
            .flex()
            .flex_col()
            .gap(px(4.0))
            .pt(px(10.0))
            .text_size(px(SMALL))
            .text_color(look.mute)
            .children(lines);
        Some(own.into_any_element())
    }

    fn draw_foot(&self, look: &'static Look, cx: &mut Context<Self>) -> AnyElement {
        let (can_copy, is_ready) = (
            self.choice.can_be_copied(&self.source.things),
            self.is_ready(),
        );
        let copy = press::button("export/copy", "Copy", cx);
        let save = press::main("export/save", "Export…", cx);
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.0))
            .px(px(SIDE))
            .py(px(12.0))
            .border_t_1()
            .border_color(look.line)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(SMALL))
                    .text_color(look.mute)
                    .children(self.peek.as_ref().map(|peek| {
                        let about = SharedString::from(peek.about.clone());
                        known("export/about").aria_label(about.clone()).child(about)
                    })),
            )
            .child(if can_copy {
                copy.tooltip(tip("Copy it instead", Some(shown("cmd-c"))))
                    .on_click(cx.listener(|own, _, _, cx| own.wish(Wish::Copy, cx)))
            } else {
                copy.opacity(0.4).tooltip(tip(
                    "Only one picture or page of code at a time can be copied",
                    None,
                ))
            })
            .child(if is_ready {
                save.tooltip(tip("Choose where it goes", Some("⏎".to_owned())))
                    .on_click(cx.listener(|own, _, _, cx| own.wish(Wish::Save, cx)))
            } else {
                save.opacity(0.4)
            })
            .into_any_element()
    }
}

impl Render for Exporter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let title = SharedString::from(self.source.things.said(self.choice.of));
        let lines: Vec<_> = LINES
            .iter()
            .map(|line| self.draw_line(line, look, cx))
            .collect();
        let step = |across: isize, down: isize| {
            move |own: &mut Self, cx: &mut Context<Self>| {
                own.choose(|choice, things| choice.step(across, down, things), cx);
            }
        };
        let (left, right, up, down) = (step(-1, 0), step(1, 0), step(0, -1), step(0, 1));
        div()
            .key_context("Exporter")
            .track_focus(&self.focus)
            .on_action(cx.listener(move |own, _: &GoLeft, _, cx| left(own, cx)))
            .on_action(cx.listener(move |own, _: &GoRight, _, cx| right(own, cx)))
            .on_action(cx.listener(move |own, _: &GoUp, _, cx| up(own, cx)))
            .on_action(cx.listener(move |own, _: &GoDown, _, cx| down(own, cx)))
            .on_action(cx.listener(|own, _: &Save, _, cx| own.wish(Wish::Save, cx)))
            .on_action(cx.listener(|own, _: &Copy, _, cx| own.wish(Wish::Copy, cx)))
            .flex()
            .flex_col()
            .w(px(WIDE))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .px(px(SIDE))
                    .pt(px(14.0))
                    .pb(px(12.0))
                    .child(
                        known("export/title")
                            .aria_label(title.clone())
                            .pb(px(8.0))
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .children(lines)
                    .child(div().h(px(10.0)).flex_none())
                    .child(self.draw_peek(look))
                    .children(self.draw_wants(look, cx))
                    .children(self.draw_notes(look)),
            )
            .child(rule(cx).h(px(0.0)))
            .child(self.draw_foot(look, cx))
    }
}

#[cfg(test)]
#[path = "exporter_tests.rs"]
mod tests;
