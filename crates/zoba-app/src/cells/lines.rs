//
//  Zoba
//  lines.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Cells that stand under each other without boxes: a list, such as of the
//! variables, and a table of what these are in every theme.

use std::{ops::Range, sync::Arc};

use gpui_kit::{
    AnyElement, ClickEvent, Context, Div, FontWeight, InteractiveElement as _, IntoElement as _,
    MouseButton, MouseDownEvent, ParentElement as _, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, accesskit::Toggled, div,
    prelude::FluentBuilder as _, px, uniform_list,
};
use zoba_file::Color;
use zoba_hand::Busy;
use zoba_panel::inspect::{Cell, Did, Goes, Lead, Line, Section, Shows};

use super::{Cells, Wish, draw::said, draw::switch, name_of};
use crate::{
    look::{FIELD, Look, ROW, SMALL, paint},
    ui::{Known, icon, known, press, tip::tip, typist},
};

/// How many lines of a list are shown before somebody wants to see them all.
const FEW: usize = 12;
/// How far a line goes beyond what is above and below it, so that the words
/// are under each other while it is lit.
const OUT: f32 = 6.0;
/// How much of a line its value can take.
const VALUE: f32 = 124.0;
/// How wide the names in a table are.
const NAMES: f32 = 200.0;
/// How wide each of its other columns is.
const COLUMN: f32 = 150.0;
/// How much of a window is there for other things than the lines of a table.
const AROUND: f32 = 330.0;

/// How many lines of a list are shown. When it is a little longer than the
/// few, a line says how many more there are.
pub(super) fn shown(section: &Section, is_open: bool) -> usize {
    let count = section.cells.len();
    if is_open || count <= FEW {
        count
    } else {
        FEW - 2
    }
}

/// How wide a table with so many columns is, the names among them.
#[must_use]
pub fn wide(columns: usize) -> f32 {
    #[expect(clippy::cast_precision_loss, reason = "there are a few")]
    let others = columns.saturating_sub(1) as f32;
    NAMES + others * COLUMN
}

impl Cells {
    /// The lines of a list.
    pub(super) fn draw_list(
        &self,
        section: &Section,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> Div {
        let count = section.cells.len();
        let is_open = self.open.contains(section.id);
        let shown = shown(section, is_open);
        let mut all = div().flex().flex_col().mx(px(-OUT));
        for cell in &section.cells[..shown] {
            all = all.child(self.draw_line(cell, look, cx));
        }
        if count <= FEW {
            return all;
        }
        let words = if is_open {
            "Show fewer".to_owned()
        } else {
            format!("{} more", count - shown)
        };
        let id = section.id;
        all.child(
            press::word(SharedString::from(format!("rest/{id}")), words, cx)
                .flex()
                .items_center()
                .h(px(ROW))
                .px(px(OUT))
                .on_click(cx.listener(move |cells, _, _, cx| {
                    if !cells.open.remove(id) {
                        cells.open.insert(id);
                    }
                    cx.notify();
                })),
        )
    }

    /// A comment: what it says, and under that when somebody wrote it.
    fn draw_remark(
        cell: &Cell,
        line: &Line,
        goes: Goes,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let words = SharedString::from(Arc::clone(&cell.label));
        let then = SharedString::from(Arc::clone(&line.field.text));
        known(SharedString::from(Arc::clone(&cell.id)))
            .role(Role::Link)
            .aria_label(words.clone())
            .aria_value(then.clone())
            .flex()
            .gap(px(8.0))
            .px(px(OUT))
            .py(px(5.0))
            .rounded(px(6.0))
            .cursor_pointer()
            .hover(move |own| own.bg(look.raise))
            .child(Self::draw_lead(cell, line, look, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .line_clamp(2)
                            .when(line.is_faint, |own| own.text_color(look.faint))
                            .child(words),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(SMALL))
                            .text_color(look.faint)
                            .child(then),
                    ),
            )
            .on_click(cx.listener(move |cells, _, _, cx| {
                cells.finish(cx);
                cx.emit(Wish::Go(goes.clone()));
            }))
            .into_any_element()
    }

    /// One of a list: what stands in front, its name, and what it is.
    pub(super) fn draw_line(
        &self,
        cell: &Cell,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Shows::Line(line) = &cell.shows else {
            return div().into_any_element();
        };
        if let Some(goes @ Goes::Comment(_)) = cell.goes.clone() {
            return Self::draw_remark(cell, line, goes, look, cx);
        }
        let id = SharedString::from(Arc::clone(&cell.id));
        let own = Self::draw_row(cell, look, cx)
            .role(Role::ListItem)
            .aria_label(SharedString::from(Arc::clone(&cell.label)))
            .aria_value(said(&line.field))
            .px(px(OUT))
            .rounded(px(6.0))
            .hover(move |own| own.bg(look.raise))
            .child(Self::draw_lead(cell, line, look, cx))
            .child(self.draw_name(cell, line, look, cx))
            .child(Self::draw_ends(cell, None, cx))
            .child(self.draw_value(cell, line, look, cx).max_w(px(VALUE)));
        Self::with_offers(own, &self.typist, &id, cx)
    }

    /// What a line is on.
    fn draw_row(cell: &Cell, look: &'static Look, cx: &mut Context<Self>) -> Known {
        let id = Arc::clone(&cell.id);
        known(SharedString::from(Arc::clone(&cell.id)))
            .group(SharedString::from(Arc::clone(&cell.id)))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.0))
            .h(px(ROW))
            .whitespace_nowrap()
            .text_color(look.text)
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |cells, event: &MouseDownEvent, window, cx| {
                    cells.open_links(&id, event.position, window, cx);
                    cx.stop_propagation();
                }),
            )
    }

    /// What stands in front of a line: its colour, an icon, or a letter. That
    /// of a number can be dragged.
    fn draw_lead(
        cell: &Cell,
        line: &Line,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let Some(square) = Self::draw_square(cell, &line.field, cx) {
            return square;
        }
        let place = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(15.0));
        match line.lead {
            Lead::Letter(letter, color) => {
                let ink = Busy::ink_on(color, Color::WHITE);
                place
                    .rounded_full()
                    .bg(paint(color))
                    .text_color(paint(ink))
                    .text_size(px(9.5))
                    .font_weight(FontWeight::BOLD)
                    .child(SharedString::from(letter.to_uppercase().to_string()))
                    .into_any_element()
            }
            Lead::Icon(name) => {
                let place = place.text_color(look.faint).child(icon(name, 14.0));
                if line.field.step.is_none() || line.field.is_off {
                    return place.into_any_element();
                }
                let id = Arc::clone(&cell.id);
                known(SharedString::from(format!("{}/label", cell.id)))
                    .flex_none()
                    .cursor_ew_resize()
                    .child(place)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |cells, event: &MouseDownEvent, window, cx| {
                            window.prevent_default();
                            cx.stop_propagation();
                            cells.begin_scrub(&id, false, event.position, cx);
                        }),
                    )
                    .into_any_element()
            }
        }
    }

    /// What a line is called, or the field in which somebody changes that.
    fn draw_name(
        &self,
        cell: &Cell,
        line: &Line,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let field = name_of(&cell.id);
        let label = SharedString::from(Arc::clone(&cell.label));
        let about = SharedString::from(format!("The name of {label}"));
        if let Some(typed) = typist::editor(&self.typist, &field, &about, cx) {
            return self.draw_typed(typed, look, cx).flex_1().into_any_element();
        }
        // It is done with, or can't be found.
        let is_faint = line.is_faint && line.field.is_off;
        let words = match &cell.note {
            Some(note) => format!("{label}: {note}").into(),
            None => label.clone(),
        };
        let begin = field.clone();
        known(field)
            .flex_1()
            .min_w_0()
            .truncate()
            .text_color(if is_faint { look.faint } else { look.text })
            .tooltip(tip(words, None))
            .child(label)
            .on_click(cx.listener(move |cells, event: &ClickEvent, window, cx| {
                if event.click_count() > 1 {
                    cells.begin(begin.clone(), false, window, cx);
                }
            }))
            .into_any_element()
    }

    /// The box around what is typed in a line.
    fn draw_typed(&self, typed: AnyElement, look: &'static Look, cx: &mut Context<Self>) -> Div {
        div()
            .relative()
            .flex()
            .items_center()
            .min_w_0()
            .h(px(FIELD - 5.0))
            .mx(px(-5.0))
            .px(px(4.0))
            .rounded(px(5.0))
            .bg(look.panel)
            .border_1()
            .border_color(look.pick)
            .child(self.mark(cx))
            .child(typed)
    }

    /// What a line is: something to type, a switch, or something to read.
    fn draw_value(
        &self,
        cell: &Cell,
        line: &Line,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = SharedString::from(Arc::clone(&cell.id));
        let about = SharedString::from(Arc::clone(&cell.about));
        let place = div().flex().flex_none().min_w_0().items_center();
        if let Some(is_on) = line.is_on {
            let own = Arc::clone(&cell.id);
            let switch = known(SharedString::from(format!("{id}/value")))
                .role(Role::Switch)
                .aria_label(about)
                .aria_toggled(if is_on { Toggled::True } else { Toggled::False })
                .when(line.is_faint, |own| own.opacity(0.5))
                .child(switch(Some(is_on), look))
                .on_click(cx.listener(move |cells, _, _, cx| {
                    cells.finish(cx);
                    cells.answer(&own, &Did::Switched(!is_on), cx);
                }));
            return place.child(switch);
        }
        if let Some(typed) = typist::editor(&self.typist, &id, &about, cx) {
            return place.child(self.draw_typed(typed, look, cx).w(px(VALUE)));
        }
        let field = &line.field;
        let begin = id.clone();
        let own = known(SharedString::from(format!("{id}/value")))
            .aria_label(about)
            .aria_value(said(field))
            .flex()
            .min_w_0()
            .items_center()
            .gap(px(5.0))
            .h(px(FIELD - 5.0))
            .mx(px(-5.0))
            .px(px(5.0))
            .rounded(px(5.0))
            .text_color(look.mute)
            .child(
                Self::draw_said(field, look)
                    .when(!field.text.is_empty(), |own| own.text_color(look.mute)),
            )
            .when(!field.text.is_empty() && !field.hint.is_empty(), |own| {
                let hint = SharedString::from(Arc::clone(&field.hint));
                own.child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(look.faint)
                        .child(hint),
                )
            });
        let own = if !field.is_off {
            own.role(Role::TextInput)
                .cursor_text()
                .hover(move |own| own.bg(look.over))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |cells, _, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                        cells.begin(begin.clone(), false, window, cx);
                    }),
                )
        } else if let Some(goes @ Goes::Library(_)) = cell.goes.clone() {
            own.role(Role::Link)
                .cursor_pointer()
                .hover(move |own| own.underline().text_color(look.text))
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(Wish::Go(goes.clone()))))
        } else {
            own
        };
        place.child(own)
    }

    /// A table, whose first cell of each line is what the others are about.
    pub(super) fn draw_table(
        &self,
        at: usize,
        section: &Section,
        titles: &[Arc<str>],
        look: &'static Look,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let across = titles.len().max(1);
        let count = section.cells.len() / across;
        if count == 0 {
            return div()
                .pb(px(8.0))
                .text_color(look.faint)
                .child("Nothing is called that.");
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "there are a few thousand at most"
        )]
        let tall = count as f32 * ROW;
        let room = f32::from(window.viewport_size().height) - AROUND;
        let head = titles.iter().enumerate().map(|(at, title)| {
            column(at)
                .px(px(OUT))
                .truncate()
                .child(SharedString::from(Arc::clone(title)))
        });
        let head = div()
            .flex()
            .h(px(22.0))
            .text_size(px(SMALL))
            .text_color(look.faint)
            .children(head);
        let rows = uniform_list(
            ("rows", at),
            count,
            cx.processor(move |cells: &mut Self, range: Range<usize>, _, cx| {
                let rows = range.map(|row| cells.draw_table_row(at, row, across, cx));
                rows.collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.rows)
        .w_full()
        .h(px(tall.min(room.max(4.0 * ROW))));
        div().mx(px(-OUT)).child(
            div().id("table").overflow_x_scroll().child(
                div()
                    .w_full()
                    .min_w(px(wide(across) + OUT * 2.0))
                    .child(head)
                    .child(rows),
            ),
        )
    }

    /// One variable, for example, and what it is in every theme.
    fn draw_table_row(
        &mut self,
        section: usize,
        row: usize,
        across: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let look = Look::of(cx);
        let sections = self.panel().map(|panel| &panel.sections);
        let cells = sections.and_then(|all| {
            let all = &all.get(section)?.cells;
            Some(all.get(row * across..)?.get(..across)?.to_vec())
        });
        let own = div()
            .id(("row", row))
            .flex()
            .w_full()
            .h(px(ROW))
            .rounded(px(6.0))
            .when(self.at_row == Some(row), |own| own.bg(look.row))
            .hover(move |own| own.bg(look.raise));
        let Some(cells) = cells else {
            return own.into_any_element();
        };
        let cells = cells.iter().enumerate().map(|(at, cell)| {
            let Shows::Line(line) = &cell.shows else {
                return div().into_any_element();
            };
            let id = SharedString::from(Arc::clone(&cell.id));
            let own = Self::draw_row(cell, look, cx).px(px(OUT));
            let own = if at == 0 {
                own.aria_label(SharedString::from(Arc::clone(&cell.label)))
                    .child(Self::draw_lead(cell, line, look, cx))
                    .child(self.draw_name(cell, line, look, cx))
                    .child(div().pr(px(OUT)).child(Self::draw_ends(cell, None, cx)))
            } else {
                own.children(Self::draw_square(cell, &line.field, cx))
                    .child(
                        self.draw_value(cell, line, look, cx)
                            .max_w(px(COLUMN - 34.0)),
                    )
            };
            let own = Self::with_offers(own, &self.typist, &id, cx);
            column(at).child(own).into_any_element()
        });
        own.children(cells.collect::<Vec<_>>()).into_any_element()
    }
}

/// The place of a column of a table. The first one is as wide as it is, and
/// the others share the rest.
fn column(at: usize) -> Div {
    if at == 0 {
        div().flex_none().w(px(NAMES))
    } else {
        div().flex_1().min_w(px(COLUMN))
    }
}
