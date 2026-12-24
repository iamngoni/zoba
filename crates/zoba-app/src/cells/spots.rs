//
//  Zoba
//  spots.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Where layers in a layout go: nine places to press, and how what is left
//! over is shared out.

use std::sync::Arc;

use gpui_kit::{
    App, AppContext as _, Bounds, Context, Div, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px,
};
use zoba_panel::inspect::{Did, Shows, Spots};

use super::{Cells, draw::options_menu};
use crate::{
    look::{FIELD, Look},
    ui::{
        Spot,
        floats::{Floating, Leave, Place, open_menu},
        icon, known,
    },
};

const ACROSS: [&str; 3] = ["left", "centre", "right"];
const DOWN: [&str; 3] = ["top", "middle", "bottom"];

struct Places {
    cells: Entity<Cells>,
    id: Arc<str>,
    focus: FocusHandle,
    _watch: Subscription,
}

impl EventEmitter<Leave> for Places {}

impl Floating for Places {}

impl Focusable for Places {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// Opens the nine places beside the cell.
pub(super) fn open(
    cells: &Cells,
    id: &Arc<str>,
    at: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut Context<Cells>,
) {
    let (own, id) = (cx.entity(), Arc::clone(id));
    let view = cx.new(|cx| Places {
        _watch: cx.observe(&own, |_, _, cx| cx.notify()),
        cells: own,
        id,
        focus: cx.focus_handle(),
    });
    cells.floats().update(cx, |floats, cx| {
        floats.show("spots", Place::Under(at), &view, window, cx);
    });
}

/// The nine places, too small to press.
pub(super) fn small(spot: Option<(usize, usize)>, look: &'static Look) -> Div {
    let mut all = div().flex().flex_col().flex_none().gap(px(2.0));
    for y in 0..3 {
        let mut line = div().flex().gap(px(2.0));
        for x in 0..3 {
            let is_on = spot == Some((x, y));
            line = line.child(div().size(px(3.0)).rounded(px(1.0)).bg(if is_on {
                look.pick
            } else {
                look.line
            }));
        }
        all = all.child(line);
    }
    all
}

impl Places {
    fn spots(&self, cx: &App) -> Option<Spots> {
        match &self.cells.read(cx).cell(&self.id)?.shows {
            Shows::Spots(spots) => Some(spots.clone()),
            _ => None,
        }
    }

    fn answer(&self, did: &Did, cx: &mut Context<Self>) {
        self.cells
            .update(cx, |cells, cx| cells.answer(&self.id, did, cx));
    }

    fn draw_nine(spots: &Spots, look: &'static Look, cx: &mut Context<Self>) -> Div {
        let mut all = div()
            .flex()
            .flex_col()
            .p(px(4.0))
            .rounded(px(8.0))
            .bg(look.raise);
        for (y, down) in DOWN.iter().enumerate() {
            let mut line = div().flex();
            for (x, across) in ACROSS.iter().enumerate() {
                let is_on = spots.spot == Some((x, y));
                line = line.child(
                    known(SharedString::from(format!("spot/{x}/{y}")))
                        .role(Role::RadioButton)
                        .aria_label(format!("At the {down}, {across}"))
                        .aria_selected(is_on)
                        .flex()
                        .flex_1()
                        .h(px(26.0))
                        .items_center()
                        .justify_center()
                        .rounded(px(5.0))
                        .hover(move |own| own.bg(look.over))
                        .child(
                            div()
                                .size(px(if is_on { 9.0 } else { 4.0 }))
                                .rounded(px(2.0))
                                .bg(if is_on { look.pick } else { look.faint }),
                        )
                        .on_click(
                            cx.listener(move |own, _, _, cx| own.answer(&Did::Spot(x, y), cx)),
                        ),
                );
            }
            all = all.child(line);
        }
        all
    }
}

impl Render for Places {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let own = div()
            .track_focus(&self.focus)
            .w(px(248.0))
            .p(px(10.0))
            .flex()
            .flex_col()
            .gap(px(7.0));
        let Some(spots) = self.spots(cx) else {
            return own;
        };
        let nine = Self::draw_nine(&spots, look, cx);
        let rest = spots.rest.iter().enumerate().map(|(which, pick)| {
            let words = pick
                .now
                .and_then(|now| pick.options.get(now))
                .map_or("Mixed", |own| own);
            let (now, options) = (pick.now, pick.options);
            let spot = Spot::default();
            known(SharedString::from(format!("rest/{which}")))
                .role(Role::ComboBox)
                .aria_label(pick.label)
                .aria_value(words)
                .relative()
                .flex()
                .items_center()
                .gap(px(8.0))
                .h(px(FIELD))
                .px(px(9.0))
                .rounded(px(6.0))
                .bg(look.raise)
                .hover(move |own| own.bg(look.over))
                .child(
                    div()
                        .flex_none()
                        .w(px(40.0))
                        .text_color(look.faint)
                        .child(pick.label),
                )
                .child(div().flex_1().min_w_0().truncate().child(words))
                .child(
                    div()
                        .text_color(look.faint)
                        .child(icon("chevron-down", 13.0)),
                )
                .child(spot.mark())
                .on_click(cx.listener(move |own, _, window, cx| {
                    let floats = own.cells.read(cx).floats().clone();
                    let places = cx.entity();
                    let options: Vec<Arc<str>> =
                        options.iter().map(|own| Arc::from(*own)).collect();
                    open_menu(
                        &floats,
                        SharedString::from(format!("rest/{which}")),
                        Place::Under(spot.bounds()),
                        window,
                        cx,
                        move |menu, _, _| {
                            options_menu(menu, &options, now, move |at, cx| {
                                places.update(cx, |own, cx| {
                                    own.answer(&Did::ChoseIn(which, at), cx);
                                });
                            })
                        },
                    );
                }))
        });
        let rest: Vec<_> = rest.collect();
        own.child(nine)
            .when(!rest.is_empty(), |own| own.children(rest))
    }
}
