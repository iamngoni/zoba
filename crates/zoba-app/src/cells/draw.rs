//
//  Zoba
//  draw.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What each kind of cell looks like.

use std::sync::Arc;

use gpui_kit::{
    AnyElement, App, Context, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    MouseButton, MouseDownEvent, ParentElement as _, Pixels, Point, Render, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
    accesskit::Toggled,
    component::menu::{PopupMenu, PopupMenuItem},
    div,
    prelude::FluentBuilder as _,
    px,
};
use zoba_hand::Act;
use zoba_panel::inspect::{
    Add, Button, Cell, Coat, Did, Field, Links, Room, Section, Shows, Spots,
};

use super::{Cells, Wish, sections, share_of, spots};
use crate::{
    look::{FIELD, Look, SIDE},
    ui::{
        Known, Spot,
        ask::Question,
        floats::{Place, open_menu},
        follow::follow,
        icon, known, press,
        swatch::swatch,
        tip::tip,
        typist,
    },
};

/// What a cell says when layers differ in it.
const MIXED: &str = "Mixed";

impl Render for Cells {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let mut all = div().flex().flex_col();
        for (at, section) in sections(self.panel()).iter().enumerate() {
            all = all.child(self.draw_section(at, section, look, window, cx));
        }
        let own = cx.entity();
        all.when(self.is_scrubbing(), |all| {
            all.child(follow(&own, Self::scrubbed))
        })
        .on_mouse_down_out(cx.listener(|cells, event: &MouseDownEvent, _, cx| {
            cells.pressed_elsewhere(event.position, cx);
        }))
    }
}

impl Cells {
    fn draw_section(
        &mut self,
        at: usize,
        section: &Section,
        look: &'static Look,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let is_first = at == 0;
        let mut cells = div().grid().grid_cols(2).gap(px(7.0));
        for cell in &section.cells {
            let drawn = self.draw_cell(cell, look, window, cx);
            cells = cells.child(
                div()
                    .min_w_0()
                    .when(cell.room == Room::Whole, |own| own.col_span(2))
                    .child(drawn),
            );
        }
        let has_title = !section.title.is_empty();
        div()
            .px(px(SIDE))
            .pt(px(if is_first && !has_title { 2.0 } else { 12.0 }))
            .pb(px(12.0))
            .border_b_1()
            .border_color(look.line)
            .when(has_title, |own| {
                own.child(
                    div()
                        .flex()
                        .justify_between()
                        .when(!section.cells.is_empty(), |own| own.mb(px(9.0)))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(SharedString::from(Arc::clone(&section.title))),
                        )
                        .children(Self::draw_add(section, cx)),
                )
            })
            .when(!section.cells.is_empty(), |own| own.child(cells))
    }

    /// What can be added, at the end of a section's heading.
    fn draw_add(section: &Section, cx: &mut Context<Self>) -> Option<AnyElement> {
        let adds = section.adds.clone();
        if adds.is_empty() {
            return None;
        }
        let id = SharedString::from(format!("add/{}", section.id));
        let spot = Spot::default();
        let mark = spot.mark();
        let label = match &adds[..] {
            [one] => SharedString::from(Arc::clone(&one.title)),
            _ => format!("Add to {}", section.title.to_lowercase()).into(),
        };
        let own = press::word(id.clone(), "Add", cx)
            .aria_label(label)
            .relative()
            .child(mark)
            .on_click(cx.listener(move |cells, _, window, cx| {
                cells.finish(cx);
                if let [one] = &adds[..] {
                    cells.add(one, cx);
                    return;
                }
                let (adds, own) = (adds.clone(), cx.entity());
                let floats = cells.floats().clone();
                let place = Place::UnderRight(spot.bounds());
                open_menu(&floats, id.clone(), place, window, cx, move |menu, _, _| {
                    adds_menu(menu, adds, &own)
                });
            }));
        Some(own.into_any_element())
    }

    fn draw_cell(
        &mut self,
        cell: &Cell,
        look: &'static Look,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match &cell.shows {
            Shows::Field(field) => self.draw_field(cell, field, look, cx),
            Shows::Words(field) => self.draw_words(cell, field, look, cx),
            Shows::Pick { now, options } => Self::draw_pick(cell, *now, options, look, cx),
            Shows::Buttons(buttons) => Self::draw_buttons(cell, buttons, look, cx),
            Shows::Switch(is_on) => Self::draw_switch(cell, *is_on, look, cx),
            Shows::Coat(coat) => self.draw_coat(cell, coat, look, cx),
            Shows::Spots(own) => Self::draw_spots(cell, own, look, window, cx),
            Shows::Head { is_hidden } => Self::draw_head(cell, *is_hidden, look, cx),
            Shows::Acts(acts) => Self::draw_acts(cell, acts, look, cx),
            Shows::Note => div()
                .text_color(look.mute)
                .child(SharedString::from(Arc::clone(&cell.label)))
                .into_any_element(),
        }
    }

    /// The box that a cell is in.
    fn draw_box(cell: &Cell, look: &'static Look, cx: &mut Context<Self>) -> Known {
        let id = Arc::clone(&cell.id);
        known(SharedString::from(Arc::clone(&cell.id)))
            .group(SharedString::from(Arc::clone(&cell.id)))
            .relative()
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(px(FIELD))
            .px(px(9.0))
            .rounded(px(6.0))
            .bg(look.raise)
            .whitespace_nowrap()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |cells, event: &MouseDownEvent, window, cx| {
                    cells.open_links(&id, event.position, window, cx);
                    cx.stop_propagation();
                }),
            )
    }

    /// The faint words in front of a value. A number changes when they are
    /// dragged.
    fn draw_label(
        cell: &Cell,
        step: Option<f64>,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if cell.label.is_empty() {
            return None;
        }
        let id = Arc::clone(&cell.id);
        let label = known(SharedString::from(format!("{}/label", cell.id)))
            .flex_none()
            .min_w(px(12.0))
            .text_color(look.faint)
            .child(SharedString::from(Arc::clone(&cell.label)));
        let label = if step.is_some() {
            label.cursor_ew_resize().on_mouse_down(
                MouseButton::Left,
                cx.listener(move |cells, event: &MouseDownEvent, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                    cells.begin_scrub(&id, false, event.position, cx);
                }),
            )
        } else {
            label
        };
        Some(label.into_any_element())
    }

    /// What a field says while nobody types in it.
    fn draw_said(field: &Field, look: &'static Look) -> Div {
        let (words, ink) = if field.is_mixed {
            (SharedString::from(MIXED), look.faint)
        } else if field.text.is_empty() {
            (SharedString::from(Arc::clone(&field.hint)), look.faint)
        } else {
            let ink = if field.is_off { look.faint } else { look.text };
            (SharedString::from(Arc::clone(&field.text)), ink)
        };
        div().min_w_0().truncate().text_color(ink).child(words)
    }

    fn draw_field(
        &mut self,
        cell: &Cell,
        field: &Field,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = SharedString::from(Arc::clone(&cell.id));
        let about = SharedString::from(Arc::clone(&cell.about));
        let step = field.step.filter(|_| !field.is_off);
        let square = field.swatch.as_ref().map(|own| {
            let square = swatch(&own.0, 15.0, cx);
            let (spot, id) = (Spot::default(), Arc::clone(&cell.id));
            let is_off = field.is_off;
            known(SharedString::from(format!("{}/color", cell.id)))
                .role(Role::Button)
                .aria_label("Choose a colour")
                .relative()
                .flex_none()
                .child(square)
                .child(spot.mark())
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |_, _, _, cx| {
                    if !is_off {
                        cx.emit(Wish::Color(Arc::clone(&id), spot.bounds()));
                    }
                }))
        });
        let typed = typist::editor(&self.typist, &id, &about, cx);
        let is_typed = typed.is_some();
        let says_more = !field.is_mixed && !field.text.is_empty() && !field.hint.is_empty();
        let chevron = (cell.has_offers() && !field.is_off && !is_typed)
            .then(|| Self::draw_chevron(cell, look, cx));
        let begin = id.clone();
        let own = Self::draw_box(cell, look, cx)
            .role(Role::TextInput)
            .aria_label(about.clone())
            .aria_value(said(field))
            .when(!field.is_off, |own| {
                own.cursor_text()
                    .hover(move |own| own.bg(look.over))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |cells, _, window, cx| {
                            window.prevent_default();
                            cx.stop_propagation();
                            cells.begin(begin.clone(), false, window, cx);
                        }),
                    )
            })
            .when(is_typed, |own| {
                own.border_1().border_color(look.pick).px(px(8.0))
            })
            .children(square)
            .children(Self::draw_label(cell, step, look, cx))
            .map(|own| match typed {
                Some(typed) => own.child(typed),
                None => own
                    .child(Self::draw_said(field, look))
                    .when(says_more, |own| {
                        own.child(
                            div()
                                .flex_none()
                                .text_color(look.faint)
                                .child(SharedString::from(Arc::clone(&field.hint))),
                        )
                    }),
            })
            .children(chevron)
            .when(!is_typed && cell.label.is_empty(), |own| {
                own.tooltip(tip(about.clone(), None))
            });
        Self::with_offers(own, &self.typist, &id, cx)
    }

    /// A cell and what it offers while somebody types in it.
    fn with_offers(
        own: Known,
        typist: &Entity<typist::Typist>,
        id: &str,
        cx: &mut App,
    ) -> AnyElement {
        match typist::offers(typist, id, cx) {
            Some(offers) => div()
                .child(own)
                .child(div().h(px(0.0)).child(offers))
                .into_any_element(),
            None => own.into_any_element(),
        }
    }

    /// Shows what there is to choose from.
    fn draw_chevron(cell: &Cell, look: &'static Look, cx: &mut Context<Self>) -> AnyElement {
        let id = SharedString::from(Arc::clone(&cell.id));
        known(SharedString::from(format!("{id}/offers")))
            .role(Role::Button)
            .aria_label(format!("Choose the {}", cell.about.to_lowercase()))
            .invisible()
            .group_hover(id.clone(), gpui_kit::Styled::visible)
            .ml_auto()
            .flex_none()
            .mr(px(-3.0))
            .text_color(look.faint)
            .hover(move |own| own.text_color(look.text))
            .cursor_default()
            .child(icon("chevron-down", 13.0))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |cells, _, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                    cells.begin(id.clone(), true, window, cx);
                }),
            )
            .into_any_element()
    }

    fn draw_words(
        &mut self,
        cell: &Cell,
        field: &Field,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = SharedString::from(Arc::clone(&cell.id));
        let about = SharedString::from(Arc::clone(&cell.about));
        let typed = typist::editor(&self.typist, &id, &about, cx);
        let is_typed = typed.is_some();
        let begin = id.clone();
        Self::draw_box(cell, look, cx)
            .role(Role::MultilineTextInput)
            .aria_label(about)
            .aria_value(said(field))
            .h_auto()
            .min_h(px(FIELD))
            .py(px(6.0))
            .items_start()
            .whitespace_normal()
            .when(!field.is_off, |own| {
                own.cursor_text()
                    .hover(move |own| own.bg(look.over))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |cells, _, window, cx| {
                            window.prevent_default();
                            cx.stop_propagation();
                            cells.begin(begin.clone(), false, window, cx);
                        }),
                    )
            })
            .when(is_typed, |own| {
                own.border_1()
                    .border_color(look.pick)
                    .px(px(8.0))
                    .py(px(5.0))
            })
            .children(Self::draw_label(cell, None, look, cx))
            .map(|own| match typed {
                Some(typed) => own.child(typed),
                None => own.child(
                    Self::draw_said(field, look)
                        .whitespace_normal()
                        .line_clamp(6),
                ),
            })
            .into_any_element()
    }

    fn draw_pick(
        cell: &Cell,
        now: Option<usize>,
        options: &[Arc<str>],
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = SharedString::from(Arc::clone(&cell.id));
        let words = now
            .and_then(|now| options.get(now))
            .map_or(SharedString::from(MIXED), |own| {
                SharedString::from(Arc::clone(own))
            });
        let ink = if now.is_some() { look.text } else { look.faint };
        let spot = Spot::default();
        let mark = spot.mark();
        let options = options.to_vec();
        Self::draw_box(cell, look, cx)
            .role(Role::ComboBox)
            .aria_label(SharedString::from(Arc::clone(&cell.about)))
            .aria_value(words.clone())
            .hover(move |own| own.bg(look.over))
            .children(Self::draw_label(cell, None, look, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(ink)
                    .child(words),
            )
            .child(
                div()
                    .invisible()
                    .group_hover(id.clone(), gpui_kit::Styled::visible)
                    .flex_none()
                    .mr(px(-3.0))
                    .text_color(look.faint)
                    .child(icon("chevron-down", 13.0)),
            )
            .child(mark)
            .on_click(cx.listener(move |cells, _, window, cx| {
                cells.finish(cx);
                let (own, id) = (cx.entity(), id.clone());
                let options = options.clone();
                let floats = cells.floats().clone();
                let place = Place::Under(spot.bounds());
                open_menu(&floats, id.clone(), place, window, cx, move |menu, _, _| {
                    options_menu(menu, &options, now, move |at, cx| {
                        own.update(cx, |cells, cx| cells.answer(&id, &Did::Chose(at), cx));
                    })
                });
            }))
            .into_any_element()
    }

    fn draw_buttons(
        cell: &Cell,
        buttons: &[Button],
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut own = Self::draw_box(cell, look, cx).px(px(2.0)).gap(px(2.0));
        for (at, button) in buttons.iter().enumerate() {
            let id = Arc::clone(&cell.id);
            own = own.child(
                known(SharedString::from(format!("{id}/{at}")))
                    .role(Role::Button)
                    .aria_label(button.title)
                    .aria_toggled(if button.is_on {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                    .flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .h(px(FIELD - 4.0))
                    .rounded(px(4.0))
                    .text_color(look.faint)
                    .when(button.is_on, |own| own.bg(look.over).text_color(look.text))
                    .hover(move |own| own.text_color(look.text))
                    .tooltip(tip(button.title, None))
                    .child(icon(button.icon, 14.0))
                    .on_click(cx.listener(move |cells, _, _, cx| {
                        cells.finish(cx);
                        cells.answer(&id, &Did::Chose(at), cx);
                    })),
            );
        }
        own.into_any_element()
    }

    fn draw_acts(
        cell: &Cell,
        acts: &[Act],
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut own = div().flex().justify_between().mx(px(-4.0)).mb(px(2.0));
        for (at, act) in acts.iter().enumerate() {
            let id = Arc::clone(&cell.id);
            let key = act.keys().first().map(|key| crate::keys::shown(key));
            own = own.child(
                press::keyed(
                    SharedString::from(format!("{id}/{at}")),
                    icon_of(*act),
                    act.title(),
                    key,
                    cx,
                )
                .size(px(26.0))
                .text_color(look.mute)
                .on_click(cx.listener(move |cells, _, _, cx| {
                    cells.finish(cx);
                    cells.answer(&id, &Did::Chose(at), cx);
                })),
            );
        }
        own.into_any_element()
    }

    fn draw_switch(
        cell: &Cell,
        is_on: Option<bool>,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = Arc::clone(&cell.id);
        let label = SharedString::from(Arc::clone(&cell.label));
        let next = !is_on.unwrap_or(false);
        Self::draw_box(cell, look, cx)
            .role(Role::Switch)
            .aria_label(SharedString::from(Arc::clone(&cell.about)))
            .aria_toggled(match is_on {
                Some(true) => Toggled::True,
                Some(false) => Toggled::False,
                None => Toggled::Mixed,
            })
            .hover(move |own| own.bg(look.over))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(look.mute)
                    .child(label),
            )
            .child(switch(is_on, look))
            .on_click(cx.listener(move |cells, _, _, cx| {
                cells.finish(cx);
                cells.answer(&id, &Did::Switched(next), cx);
            }))
            .into_any_element()
    }

    /// The eye and the bin at the end of a line, which show with the pointer
    /// over it. The eye stays when something isn't shown.
    fn draw_ends(cell: &Cell, is_hidden: Option<bool>, cx: &mut Context<Self>) -> Div {
        let group = SharedString::from(Arc::clone(&cell.id));
        let (see, go) = (Arc::clone(&cell.id), Arc::clone(&cell.id));
        let hidden = is_hidden == Some(true);
        let eye = is_hidden.map(|is_hidden| {
            press::small(
                SharedString::from(format!("{}/eye", cell.id)),
                if is_hidden { "eye-off" } else { "eye" },
                if is_hidden { "Show" } else { "Hide" },
                cx,
            )
            .when(!is_hidden, |own| {
                own.invisible()
                    .group_hover(group.clone(), gpui_kit::Styled::visible)
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |cells, _, _, cx| {
                cells.finish(cx);
                cells.answer(&see, &Did::Switched(hidden), cx);
            }))
        });
        let bin = cell.can_go.then(|| {
            press::small(
                SharedString::from(format!("{}/remove", cell.id)),
                "minus",
                "Remove",
                cx,
            )
            .invisible()
            .group_hover(group.clone(), gpui_kit::Styled::visible)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |cells, _, _, cx| {
                cells.finish(cx);
                cells.answer(&go, &Did::Removed, cx);
            }))
        });
        div()
            .flex()
            .flex_none()
            .mr(px(-5.0))
            .children(eye)
            .children(bin)
    }

    fn draw_head(
        cell: &Cell,
        is_hidden: Option<bool>,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = Arc::clone(&cell.id);
        known(SharedString::from(Arc::clone(&cell.id)))
            .group(SharedString::from(Arc::clone(&cell.id)))
            .flex()
            .items_center()
            .h(px(20.0))
            .mt(px(2.0))
            .text_color(if is_hidden == Some(true) {
                look.faint
            } else {
                look.mute
            })
            .child(
                div()
                    .flex_1()
                    .child(SharedString::from(Arc::clone(&cell.label))),
            )
            .child(Self::draw_ends(cell, is_hidden, cx))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |cells, event: &MouseDownEvent, window, cx| {
                    cells.open_links(&id, event.position, window, cx);
                    cx.stop_propagation();
                }),
            )
            .into_any_element()
    }

    fn draw_coat(
        &mut self,
        cell: &Cell,
        coat: &Coat,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = SharedString::from(Arc::clone(&cell.id));
        let share = share_of(&id);
        let about = SharedString::from(Arc::clone(&cell.about));
        let fills = coat.field.swatch.clone().unwrap_or_default().0;
        let spot = Spot::default();
        let (own_coat, name) = (coat.coat.clone(), Arc::clone(&cell.id));
        let square = known(SharedString::from(format!("{id}/paint")))
            .role(Role::Button)
            .aria_label("Change the paint")
            .relative()
            .flex_none()
            .child(swatch(&fills, 15.0, cx))
            .child(spot.mark())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |cells, _, _, cx| {
                cells.finish(cx);
                let wish = Wish::Paint(Arc::clone(&name), own_coat.clone(), spot.bounds());
                cx.emit(wish);
            }));
        let typed = typist::editor(&self.typist, &id, &about, cx);
        let solidity = SharedString::from("How solid it is");
        let typed_share = typist::editor(&self.typist, &share, &solidity, cx);
        let (is_typed, is_share) = (typed.is_some(), typed_share.is_some());
        let begin = id.clone();
        let own = Self::draw_box(cell, look, cx)
            .role(Role::TextInput)
            .aria_label(about)
            .aria_value(said(&coat.field))
            .when(is_typed || is_share, |own| {
                own.border_1().border_color(look.pick).px(px(8.0))
            })
            .hover(move |own| own.bg(look.over))
            .when(coat.is_hidden, |own| own.text_color(look.faint))
            .child(square)
            .child(
                div()
                    .id("name")
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .items_center()
                    .cursor_text()
                    .when(!coat.field.is_off, |own| {
                        own.on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |cells, _, window, cx| {
                                window.prevent_default();
                                cx.stop_propagation();
                                cells.begin(begin.clone(), false, window, cx);
                            }),
                        )
                    })
                    .child(match typed {
                        Some(typed) => typed,
                        None => Self::draw_said(&coat.field, look)
                            .when(coat.is_hidden, |own| own.text_color(look.faint))
                            .into_any_element(),
                    }),
            )
            .when(!is_typed && !is_share, |own| {
                own.child(Self::draw_ends(cell, Some(coat.is_hidden), cx))
            })
            .child(Self::draw_share(cell, coat, typed_share, look, cx));
        Self::with_offers(own, &self.typist, &id, cx)
    }

    /// How solid a coat is, at the end of its line.
    fn draw_share(
        cell: &Cell,
        coat: &Coat,
        typed: Option<AnyElement>,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = Arc::clone(&cell.id);
        let words = said(&coat.share);
        known(share_of(&cell.id))
            .role(Role::TextInput)
            .aria_label("How solid it is")
            .aria_value(words.clone())
            .flex()
            .flex_none()
            .items_center()
            .justify_end()
            .h_full()
            .when(typed.is_some(), |own| own.w(px(44.0)))
            .text_color(look.faint)
            .cursor_ew_resize()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |cells, event: &MouseDownEvent, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                    cells.begin_scrub(&id, true, event.position, cx);
                }),
            )
            .map(|own| match typed {
                Some(typed) => own.child(typed),
                None => own.child(words),
            })
            .into_any_element()
    }

    fn draw_spots(
        cell: &Cell,
        own: &Spots,
        look: &'static Look,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = Arc::clone(&cell.id);
        let spot = Spot::default();
        let words = SharedString::from(Arc::clone(&own.words));
        Self::draw_box(cell, look, cx)
            .role(Role::Button)
            .aria_label(SharedString::from(Arc::clone(&cell.about)))
            .aria_value(words.clone())
            .hover(move |own| own.bg(look.over))
            .children(Self::draw_label(cell, None, look, cx))
            .child(div().flex_1().min_w_0().truncate().child(words))
            .child(spots::small(own.spot, look))
            .child(spot.mark())
            .on_click(cx.listener(move |cells, _, window, cx| {
                cells.finish(cx);
                spots::open(cells, &id, spot.bounds(), window, cx);
            }))
            .into_any_element()
    }
}

/// What a field says, for whoever can't see it.
fn said(field: &Field) -> SharedString {
    if field.is_mixed {
        MIXED.into()
    } else {
        SharedString::from(Arc::clone(&field.text))
    }
}

/// A small switch.
pub fn switch(is_on: Option<bool>, look: &'static Look) -> Div {
    let on = is_on == Some(true);
    div()
        .flex()
        .flex_none()
        .items_center()
        .w(px(26.0))
        .h(px(16.0))
        .p(px(2.0))
        .rounded(px(8.0))
        .bg(if on { look.pick } else { look.line })
        .when(on, gpui_kit::Styled::justify_end)
        .when(is_on.is_none(), gpui_kit::Styled::justify_center)
        .child(
            div()
                .size(px(12.0))
                .rounded(px(6.0))
                .bg(if on { look.on_pick } else { look.mute }),
        )
}

/// A menu of one of a few.
pub fn options_menu(
    menu: PopupMenu,
    options: &[Arc<str>],
    now: Option<usize>,
    take: impl Fn(usize, &mut App) + Clone + 'static,
) -> PopupMenu {
    options.iter().enumerate().fold(menu, |menu, (at, option)| {
        let take = take.clone();
        menu.item(
            PopupMenuItem::new(SharedString::from(Arc::clone(option)))
                .checked(now == Some(at))
                .on_click(move |_, _, cx| take(at, cx)),
        )
    })
}

fn adds_menu(menu: PopupMenu, adds: Vec<Add>, cells: &Entity<Cells>) -> PopupMenu {
    adds.into_iter().fold(menu, |menu, add| {
        let cells = cells.clone();
        menu.item(
            PopupMenuItem::new(SharedString::from(Arc::clone(&add.title))).on_click(
                move |_, _, cx| {
                    cells.update(cx, |cells, cx| cells.add(&add, cx));
                },
            ),
        )
    })
}

/// What a cell has to do with variables and components.
pub(super) fn links_menu(
    menu: PopupMenu,
    cell: &Cell,
    links: Links,
    cells: &Entity<Cells>,
    at: Point<Pixels>,
) -> PopupMenu {
    let id = Arc::clone(&cell.id);
    let answers = |did: Did| {
        let (cells, id) = (cells.clone(), Arc::clone(&id));
        move |_: &gpui_kit::ClickEvent, _: &mut Window, cx: &mut App| {
            cells.update(cx, |cells, cx| cells.answer(&id, &did, cx));
        }
    };
    let mut menu = menu;
    if cell.can_follow() {
        let (cells, id) = (cells.clone(), Arc::clone(&id));
        menu = menu.item(PopupMenuItem::new("Follow a variable…").on_click(
            move |_, window, cx| {
                cells.update(cx, |cells, cx| cells.begin_with_variables(&id, window, cx));
            },
        ));
    }
    if links.can_name {
        let (cells, id) = (cells.clone(), Arc::clone(&id));
        let name = cell.about.to_lowercase();
        menu = menu.item(PopupMenuItem::new("Make a variable of it…").on_click(
            move |_, window, cx| {
                let question = Question {
                    title: "A new variable".into(),
                    words: name.clone().into(),
                    hint: "Its name".into(),
                    yes: "Make it".into(),
                };
                cells.update(cx, |cells, cx| {
                    cells.ask_name(&id, question, at, Did::Named, window, cx);
                });
            },
        ));
    }
    if let Some(name) = &cell.follows {
        let words = format!("Stop following {name}");
        menu = menu.item(PopupMenuItem::new(words).on_click(answers(Did::Unfollow)));
    }
    if links.can_promise {
        let (cells, id) = (cells.clone(), Arc::clone(&id));
        let name = cell.about.to_lowercase();
        let words = "Let each use have its own…";
        menu = menu.item(PopupMenuItem::new(words).on_click(move |_, window, cx| {
            let question = Question {
                title: "A property of the component".into(),
                words: name.clone().into(),
                hint: "Its name".into(),
                yes: "Add it".into(),
            };
            cells.update(cx, |cells, cx| {
                cells.ask_name(&id, question, at, Did::Promised, window, cx);
            });
        }));
    }
    if links.can_reset {
        let words = "Back to what the component says";
        menu = menu.item(PopupMenuItem::new(words).on_click(answers(Did::Reset)));
    }
    if cell.can_go {
        menu = menu
            .separator()
            .item(PopupMenuItem::new("Move up").on_click(answers(Did::Moved(1))))
            .item(PopupMenuItem::new("Move down").on_click(answers(Did::Moved(-1))))
            .item(PopupMenuItem::new("Remove").on_click(answers(Did::Removed)));
    }
    menu
}

/// The icon of something that lines layers up or spaces them out.
const fn icon_of(act: Act) -> &'static str {
    match act {
        Act::AlignLeft => "align-start-vertical",
        Act::AlignCenter => "align-center-vertical",
        Act::AlignRight => "align-end-vertical",
        Act::AlignTop => "align-start-horizontal",
        Act::AlignMiddle => "align-center-horizontal",
        Act::AlignBottom => "align-end-horizontal",
        Act::SpaceAcross => "align-horizontal-space-between",
        Act::SpaceDown => "align-vertical-space-between",
        _ => "ellipsis",
    }
}
