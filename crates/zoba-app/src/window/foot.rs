//
//  Zoba
//  foot.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The line at the bottom: how close the page is, and whether everything is
//! safe.

use gpui_kit::{
    AnyElement, Context, IntoElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, component::menu::PopupMenuItem, div, px,
};
use jiff::tz::TimeZone;
use zoba_engine::BACKED_UP;
use zoba_hand::Act;
use zoba_panel::when::when;

use super::Shell;
use crate::{
    keys::{Do, History},
    look::Look,
    ui::{
        Spot,
        floats::{Place, open_menu},
        press,
    },
};

/// The sizes one can go to at once.
const SIZES: [f64; 6] = [0.25, 0.5, 1.0, 2.0, 4.0, 8.0];

impl Shell {
    pub(super) fn draw_foot(&self, look: &'static Look, cx: &mut Context<Self>) -> AnyElement {
        let foot = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(22.0))
            .h(px(30.0))
            .px(px(14.0))
            .bg(look.panel)
            .border_t_1()
            .border_color(look.line)
            .text_color(look.mute);
        let Some(own) = self.board().cloned() else {
            return foot.into_any_element();
        };
        let (zoom, design) = {
            let board = own.read(cx);
            (board.hand().camera().zoom, board.design().clone())
        };
        let (now, zone) = (self.desk.engine().now() / 1000, TimeZone::system());
        let at = |at: i64| when(at / 1000, now, &zone);
        let troubles = design.troubles();
        let saved = if design.is_saved() {
            format!("Saved {}", at(design.saved_at()))
        } else {
            "Saving".to_owned()
        };
        let copied = design
            .backed_up_at()
            .map(|own| format!("{BACKED_UP} {}", at(own)));
        let (spot, floats) = (Spot::default(), self.floats.clone());
        let mark = spot.mark();
        foot.child(
            press::word("zoom", format!("{:.0}%", zoom * 100.0), cx)
                .aria_label("How close the page is")
                .text_color(look.mute)
                .relative()
                .child(mark)
                .on_click(move |_, window, cx| {
                    let own = own.clone();
                    let place = Place::Over(spot.bounds());
                    open_menu(&floats, "zoom", place, window, cx, move |menu, _, _| {
                        let menu = menu
                            .menu(Act::ShowAll.title(), Box::new(Do(Act::ShowAll)))
                            .menu(Act::ShowPicked.title(), Box::new(Do(Act::ShowPicked)))
                            .menu(Act::ZoomIn.title(), Box::new(Do(Act::ZoomIn)))
                            .menu(Act::ZoomOut.title(), Box::new(Do(Act::ZoomOut)))
                            .separator();
                        SIZES.iter().fold(menu, |menu, size| {
                            let own = own.clone();
                            menu.item(
                                PopupMenuItem::new(format!("{:.0}%", size * 100.0))
                                    .checked((zoom - size).abs() < 0.001)
                                    .on_click(move |_, _, cx| {
                                        own.update(cx, |board, cx| {
                                            board.with(cx, |hand| hand.zoom_to(*size));
                                        });
                                    }),
                            )
                        })
                    });
                }),
        )
        .children(if troubles.is_empty() {
            let mut all = vec![div().child(SharedString::from(saved))];
            all.extend(copied.map(|own| div().child(SharedString::from(own))));
            all
        } else {
            let mut all = vec![];
            for trouble in &troubles {
                all.push(
                    div()
                        .truncate()
                        .text_color(look.bad)
                        .child(SharedString::from(first_big(&trouble.to_string()))),
                );
            }
            all
        })
        .child(div().flex_1())
        .child(
            press::word("history", "History", cx)
                .text_color(look.mute)
                .on_click(|_, window, cx| window.dispatch_action(Box::new(History), cx)),
        )
        .into_any_element()
    }
}

/// With a capital first letter.
fn first_big(words: &str) -> String {
    let mut letters = words.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}
