//
//  Zoba
//  draw.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What the history looks like.

use std::{ops::Range, sync::Arc};

use gpui_kit::{
    AnyElement, Context, FontWeight, HighlightStyle, InteractiveElement as _, IntoElement,
    ObjectFit, ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledImage as _, StyledText, Window, div, img, prelude::FluentBuilder as _, px,
    uniform_list,
};
use zoba_panel::{
    past::{Line, Step},
    sight::Mark,
    when::time,
};

use super::{
    FOOT, GoBack, HEAD, History, Wish,
    pictures::{GAP, Shown, Side, TITLE},
    size,
};
use crate::{
    keys::shown,
    look::{Look, SIDE, SMALL, paint},
    ui::{
        Spot,
        face::face,
        floats::Place,
        follow::follow,
        icon, known, press, rule,
        split::{self, Way},
        tip::tip,
    },
};

/// How tall a line is.
const ROW: f32 = 30.0;
/// How far a mark is from what it is around.
const OFF: f32 = 3.0;

impl History {
    fn draw_day(line: usize, day: &str, look: &'static Look) -> AnyElement {
        let day = SharedString::from(day.to_owned());
        known(("day", line))
            .role(Role::Heading)
            .aria_label(day.clone())
            .w_full()
            .h(px(ROW))
            .flex()
            .items_end()
            .px(px(SIDE))
            .pb(px(5.0))
            .text_size(px(SMALL))
            .text_color(look.faint)
            .child(day)
            .into_any_element()
    }

    /// Whoever did it, if anybody knows.
    fn draw_who(step: &Step, look: &'static Look) -> AnyElement {
        if let Some(who) = step.who() {
            return face(&who, 16.0).into_any_element();
        }
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(16.0))
            .text_color(look.faint)
            .child(icon("clock", 13.0))
            .into_any_element()
    }

    fn draw_step(&self, at: usize, look: &'static Look, cx: &mut Context<Self>) -> AnyElement {
        let (step, letters) = &self.found[at];
        let step = &self.steps[*step];
        let is_at = self.seek.read(cx).at() == at;
        let lit = HighlightStyle {
            color: Some(look.pick),
            ..HighlightStyle::default()
        };
        let title = SharedString::from(Arc::clone(step.title()));
        let marked = letters.iter().map(|own| (own.clone(), lit));
        let words = StyledText::new(title.clone()).with_highlights(marked);
        let who = step.who().unwrap_or_default();
        let row = known(("change", at))
            .role(Role::ListBoxOption)
            .aria_label(SharedString::from(format!("{who}: {title}")))
            .aria_selected(is_at)
            .flex()
            .items_center()
            .gap(px(9.0))
            .h(px(ROW))
            .px(px(SIDE - 6.0))
            .rounded(px(7.0))
            .whitespace_nowrap()
            .when(is_at, |own| own.bg(look.row))
            .when(!is_at, |own| own.hover(move |own| own.bg(look.raise)))
            .child(Self::draw_who(step, look))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(step.name.is_some(), |own| {
                        own.font_weight(FontWeight::SEMIBOLD)
                    })
                    .child(words),
            )
            .when(step.name.is_some(), |own| {
                let mark = div().flex_none().text_color(look.warn);
                own.child(mark.child(icon("bookmark", 13.0)))
            })
            .child(
                div()
                    .flex_none()
                    .text_size(px(SMALL))
                    .text_color(look.faint)
                    .child(SharedString::from(time(step.at, &self.zone))),
            )
            .on_click(cx.listener(move |own, _, _, cx| own.go_to(at, cx)));
        div().w_full().px(px(6.0)).child(row).into_any_element()
    }

    fn draw_list(&self, high: f32, look: &'static Look, cx: &mut Context<Self>) -> AnyElement {
        let count = self.lines.len();
        if count == 0 {
            let words = if self.versions.is_empty() {
                ""
            } else {
                "Nothing here is called that."
            };
            return known("history/nothing")
                .aria_label(words)
                .flex_1()
                .p(px(SIDE))
                .text_color(look.mute)
                .child(words)
                .into_any_element();
        }
        uniform_list(
            "changes",
            count,
            cx.processor(move |own: &mut Self, range: Range<usize>, _, cx| {
                range
                    .map(|line| match &own.lines[line] {
                        Line::Day(day) => Self::draw_day(line, day, look),
                        Line::Step(at) => own.draw_step(*at, look, cx),
                    })
                    .collect()
            }),
        )
        .track_scroll(&self.scroll)
        .w_full()
        .h(px(high))
        .into_any_element()
    }

    /// What it was, who did it, and when.
    fn draw_head(&self, step: &Step, look: &'static Look, cx: &Context<Self>) -> AnyElement {
        let title = SharedString::from(Arc::clone(step.title()));
        let about = step.about(self.now(cx), &self.zone);
        let page = self.shown.as_ref().and_then(|own| own.page.clone());
        let about = match page {
            Some(page) => format!("{about}, on {page}"),
            None => about,
        };
        div()
            .flex()
            .flex_col()
            .flex_none()
            .justify_center()
            .gap(px(3.0))
            .h(px(HEAD))
            .px(px(SIDE + 4.0))
            .child(
                known("history/title")
                    .aria_label(title.clone())
                    .max_w_full()
                    .truncate()
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .tooltip(tip(title.clone(), None))
                    .child(title),
            )
            .child(
                known("history/about")
                    .aria_label(SharedString::from(about.clone()))
                    .truncate()
                    .text_color(look.mute)
                    .child(SharedString::from(about)),
            )
            .into_any_element()
    }

    fn draw_side(side: &Side, look: &'static Look) -> AnyElement {
        let (wide, high) = side.size;
        #[expect(clippy::cast_possible_truncation, reason = "they are in the window")]
        let own = |place: f64| px(place as f32);
        let marks = side.marks.iter().map(|Mark { area, radius }| {
            div()
                .absolute()
                .left(own(area.x) - px(OFF))
                .top(own(area.y) - px(OFF))
                .w(own(area.w) + px(OFF * 2.0))
                .h(own(area.h) + px(OFF * 2.0))
                .rounded(own(*radius) + px(OFF))
                .border_2()
                .border_color(look.pick)
        });
        let title = side.title.unwrap_or("The page after it");
        let count = side.marks.len();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .child(
                div()
                    .h(px(TITLE))
                    .pl(own(side.margin))
                    .text_size(px(SMALL))
                    .text_color(look.mute)
                    .children(side.title),
            )
            .child(
                known(SharedString::from(format!(
                    "history/{}",
                    title.to_lowercase()
                )))
                .role(Role::Image)
                .aria_label(SharedString::from(format!("{title}, {count} marked")))
                .relative()
                .w(px(wide))
                .h(px(high))
                .child(
                    img(Arc::clone(&side.image))
                        .size_full()
                        .rounded(px(5.0))
                        .object_fit(ObjectFit::Fill),
                )
                .children(marks),
            )
            .into_any_element()
    }

    /// The pictures, or why there are none.
    fn draw_shown(shown: &Shown, is_late: bool, look: &'static Look) -> AnyElement {
        if let Some(trouble) = &shown.trouble {
            return div()
                .max_w(px(420.0))
                .text_color(look.mute)
                .text_center()
                .child(SharedString::from(trouble.clone()))
                .into_any_element();
        }
        div()
            .flex()
            .when(shown.is_stacked, gpui_kit::Styled::flex_col)
            .gap(px(GAP))
            // Until the pictures of this change are there, those of the one
            // before it are only a shade of themselves.
            .when(is_late, |own| own.opacity(0.35))
            .children(shown.sides.iter().map(|side| Self::draw_side(side, look)))
            .into_any_element()
    }

    /// What can be done about it.
    fn draw_foot(&self, step: &Step, look: &'static Look, cx: &mut Context<Self>) -> AnyElement {
        let spot = Spot::default();
        let mark = spot.mark();
        let words = if step.name.is_some() {
            "Change its name…"
        } else {
            "Name it…"
        };
        let foot = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(18.0))
            .h(px(FOOT))
            .px(px(SIDE + 4.0))
            .border_t_1()
            .border_color(look.line)
            .child(
                press::word("history/name", words, cx)
                    .relative()
                    .text_color(look.mute)
                    .child(mark)
                    .tooltip(tip("A version with a name is kept for good", None))
                    .on_click(cx.listener(move |own, _, window, cx| {
                        own.ask_name(Place::Over(spot.bounds()), window, cx);
                    })),
            )
            .child(
                press::word("history/copy", "Open as a copy", cx)
                    .text_color(look.mute)
                    .tooltip(tip("Opens it as a file of its own", None))
                    .on_click(cx.listener(|own, _, _, cx| own.wish(Wish::Copy, cx))),
            )
            .child(div().flex_1())
            .when(step.by.is_some(), |own| {
                own.child(
                    press::button("history/take", "Take back only this", cx)
                        .tooltip(tip("Everything that was done since stays", None))
                        .on_click(cx.listener(|own, _, _, cx| own.wish(Wish::TakeBack, cx))),
                )
            });
        if self.is_now(cx) {
            return foot
                .child(div().text_color(look.faint).child("This is how it is now"))
                .into_any_element();
        }
        foot.child(
            press::main("history/go", "Go back to this", cx)
                .tooltip(tip(
                    "Makes the design as it was right after this",
                    Some(shown("cmd-enter")),
                ))
                .on_click(cx.listener(|own, _, _, cx| own.wish(Wish::GoBack, cx))),
        )
        .into_any_element()
    }
}

impl Render for History {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let (wide, high) = size(window);
        let list = self.list_width(wide);
        let step = self.step(cx).cloned();
        let is_late = {
            let of = self.shown.as_ref().map(|own| own.of);
            step.as_ref().map(Step::version) != of
        };
        let side = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .border_l_1()
            .border_color(look.line);
        let side = match &step {
            None => side,
            Some(step) => side
                .child(self.draw_head(step, look, cx))
                .child(rule(cx))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .items_center()
                        .justify_center()
                        .overflow_hidden()
                        .bg(paint(look.canvas))
                        .children(
                            self.shown
                                .as_ref()
                                .map(|shown| Self::draw_shown(shown, is_late, look)),
                        ),
                )
                .child(self.draw_foot(step, look, cx)),
        };
        // The field, the line under it and the border of the dialog.
        let rows = high - 43.0;
        let is_sizing = self.sizing.is_some();
        let own = cx.entity();
        div()
            .key_context("History")
            .relative()
            .flex()
            .w(px(wide))
            .h(px(high))
            .on_action(cx.listener(|own, _: &GoBack, _, cx| {
                if !own.is_now(cx) {
                    own.wish(Wish::GoBack, cx);
                }
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .w(px(list))
                    .h_full()
                    .child(self.seek.clone())
                    .child(rule(cx))
                    .child(self.draw_list(rows, look, cx)),
            )
            .child(side)
            .child(
                split::handle(
                    "split/history",
                    "Resize changes list",
                    Way::Across,
                    is_sizing,
                    look,
                    cx.listener(Self::press_split),
                )
                .absolute()
                .top_0()
                .bottom_0()
                .left(px(list - split::HALF))
                .w(px(split::GRIP)),
            )
            .when(is_sizing, |div| {
                div.child(split::veil(Way::Across))
                    .child(follow(&own, Self::drag_split))
            })
    }
}
