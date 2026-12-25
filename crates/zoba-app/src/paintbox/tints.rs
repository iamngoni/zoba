//
//  Zoba
//  tints.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Picking one colour: from a field with all of a hue, from the variables of
//! the design, from what the page uses already, or from anywhere on the
//! screen.

use std::sync::Arc;

use gpui_kit::{
    AnyElement, Context, Div, Hsla, InteractiveElement as _, IntoElement, MouseButton,
    MouseDownEvent, ParentElement as _, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, hsla, linear_color_stop, linear_gradient,
    prelude::FluentBuilder as _, px,
};
use zoba_doc::{Fill, FillKind, GradientStop};
use zoba_file::{Blend, Color};
use zoba_panel::{
    inspect::{Cell, Did, Offer},
    tint::Tint,
};

use super::{Drag, Paintbox, TINT, WIDE};
use crate::{
    look::{Look, SIDE, SMALL, paint},
    sampler::{is_there, sample},
    ui::{Known, known, press, swatch::patch, tip::tip},
};

/// How tall the field of colours is.
const TALL: f32 = 140.0;
/// How thick the lines are along which one slides.
const THICK: f32 = 12.0;
/// How large what is dragged on them is.
const KNOB: f32 = 16.0;
/// How large the square of a colour to take is.
const SQUARE: f32 = 18.0;
/// How long the lines are. The rest is for the button beside them.
const LONG: f32 = WIDE - 38.0;

const WHITE: Hsla = hsla(0.0, 0.0, 1.0, 1.0);
const BLACK: Hsla = hsla(0.0, 0.0, 0.0, 1.0);

/// Colours from left to right.
pub(super) fn line(stops: Vec<GradientStop>) -> Fill {
    Fill {
        kind: FillKind::Linear {
            from: [0.0, 0.5],
            to: [1.0, 0.5],
            stretch: false,
            stops,
        },
        opacity: 1.0,
        blend: Blend::Normal,
    }
}

/// All hues there are.
fn hues() -> Fill {
    let stops = (0..=6_u8).map(|at| {
        let tint = Tint {
            hue: f64::from(at) * 60.0,
            strong: 1.0,
            bright: 1.0,
            solid: 1.0,
        };
        GradientStop {
            color: tint.into(),
            at: f32::from(at) / 6.0,
        }
    });
    line(stops.collect())
}

#[expect(clippy::cast_possible_truncation, reason = "from 0 to 1")]
pub(super) const fn share(part: f64) -> f32 {
    part as f32
}

/// Something round to take hold of, with its middle at a point.
pub(super) fn knob((x, y): (f32, f32), size: f32, color: Color) -> Div {
    div()
        .absolute()
        .left(px(x - size / 2.0))
        .top(px(y - size / 2.0))
        .size(px(size))
        .rounded_full()
        .border_2()
        .border_color(WHITE)
        .bg(paint(color.with_alpha(u8::MAX)))
        .shadow_md()
}

impl Paintbox {
    /// Starts to drag something when it is pressed.
    pub(super) fn grabbing(own: Known, drag: fn() -> Drag, cx: &mut Context<Self>) -> Known {
        own.on_mouse_down(
            MouseButton::Left,
            cx.listener(
                move |own, event: &MouseDownEvent, window: &mut Window, cx| {
                    window.prevent_default();
                    window.focus(&own.focus, cx);
                    cx.stop_propagation();
                    own.grab(drag(), event.position, cx);
                },
            ),
        )
    }

    /// Everything one hue can be: stronger to the right, and brighter to the
    /// top.
    pub(super) fn draw_field(&self, cx: &mut Context<Self>) -> AnyElement {
        let tint = self.tint;
        let pure = paint(tint.pure());
        let at = (share(tint.strong) * WIDE, share(1.0 - tint.bright) * TALL);
        let shade = linear_gradient(
            180.0,
            linear_color_stop(BLACK.opacity(0.0), 0.0),
            linear_color_stop(BLACK, 1.0),
        );
        let field = known("paint/field")
            .role(Role::Slider)
            .aria_label("How strong and how bright the colour is")
            .aria_value(SharedString::from(Color::from(tint).to_string()))
            .relative()
            .w(px(WIDE))
            .h(px(TALL))
            .rounded(px(6.0))
            .cursor_crosshair()
            .bg(linear_gradient(
                90.0,
                linear_color_stop(WHITE, 0.0),
                linear_color_stop(pure, 1.0),
            ))
            .child(div().absolute().inset_0().rounded(px(6.0)).bg(shade))
            .child(self.spots.field.mark())
            .child(knob(at, KNOB, tint.into()));
        div()
            .flex_none()
            .px(px(SIDE))
            .pb(px(12.0))
            .child(Self::grabbing(field, || Drag::Field, cx))
            .into_any_element()
    }

    /// Which hue it is, and how solid.
    pub(super) fn draw_sliders(&self, cx: &mut Context<Self>) -> AnyElement {
        let tint = self.tint;
        let color = Color::from(tint).with_alpha(u8::MAX);
        let clear = [(0, 0.0), (u8::MAX, 1.0)].map(|(alpha, at)| GradientStop {
            color: color.with_alpha(alpha),
            at,
        });
        let strip = |fill: Fill, cx: &mut Context<Self>| patch(&[fill], (LONG, THICK), 6.0, cx);
        let middle = THICK / 2.0;
        let hue = known("paint/hue")
            .role(Role::Slider)
            .aria_label("Hue")
            .aria_value(SharedString::from(format!("{}°", tint.hue.round())))
            .relative()
            .w(px(LONG))
            .cursor_pointer()
            .child(strip(hues(), cx))
            .child(self.spots.hue.mark())
            .child(knob(
                (share(tint.hue / 360.0) * LONG, middle),
                KNOB,
                tint.pure(),
            ));
        let solid = known("paint/clear")
            .role(Role::Slider)
            .aria_label("How solid it is")
            .aria_value(SharedString::from(format!(
                "{}%",
                (tint.solid * 100.0).round()
            )))
            .relative()
            .w(px(LONG))
            .cursor_pointer()
            .child(strip(line(clear.to_vec()), cx))
            .child(self.spots.solid.mark())
            .child(knob((share(tint.solid) * LONG, middle), KNOB, color));
        let sampler = is_there().then(|| {
            press::small(
                "paint/sampler",
                "pipette",
                "Take a colour from the screen",
                cx,
            )
            .size(px(28.0))
            .on_click(cx.listener(|own, _, window, cx| own.sample(window, cx)))
        });
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .px(px(SIDE))
            .pb(px(12.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(Self::grabbing(hue, || Drag::Hue, cx))
                    .child(Self::grabbing(solid, || Drag::Solid, cx)),
            )
            .children(sampler)
            .into_any_element()
    }

    /// Lets somebody point at a colour anywhere on the screen.
    fn sample(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.cells.update(cx, crate::cells::Cells::finish);
        let taken = sample();
        cx.spawn_in(window, async move |own, cx| {
            // Nothing comes when somebody changes their mind.
            if let Ok(Some(color)) = taken.await {
                own.update(cx, |own, cx| own.take_sample(color, cx)).ok();
            }
        })
        .detach();
    }

    /// Takes a colour from the screen, which is as solid as the old one was.
    pub(super) fn take_sample(&mut self, color: Color, cx: &mut Context<Self>) {
        let old = Color::from(self.tint);
        self.answer(&Did::Dyed(color.with_alpha(old.a)), cx);
    }

    /// The variables that are colours, and the colours of the page.
    pub(super) fn draw_swatches(
        &self,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let tint = self.cells.read(cx).cell(TINT).cloned()?;
        let variables = tint.variables("");
        let row = || div().flex().flex_wrap().gap(px(6.6));
        let title = |words: &'static str| {
            div()
                .pt(px(10.0))
                .pb(px(7.0))
                .text_size(px(SMALL))
                .text_color(look.faint)
                .child(words)
        };
        let mut all = div().flex_none().px(px(SIDE)).pb(px(SIDE));
        if !variables.is_empty() {
            let own: Vec<_> = variables
                .iter()
                .map(|offer| Self::draw_variable(offer, &tint, look, cx))
                .collect();
            all = all.child(title("Variables")).child(row().children(own));
        }
        if !self.used.is_empty() {
            let now = Color::from(self.tint);
            let own = self.used.iter().enumerate();
            let own: Vec<_> = own
                .map(|(at, color)| {
                    let color = *color;
                    let is_now = tint.follows.is_none() && color == now;
                    framed(("paint/used", at), color.to_string(), is_now, look)
                        .child(patch(&[plain(color)], (SQUARE, SQUARE), 5.0, cx))
                        .on_click(
                            cx.listener(move |own, _, _, cx| own.answer(&Did::Dyed(color), cx)),
                        )
                        .into_any_element()
                })
                .collect();
            all = all.child(title("On this page")).child(row().children(own));
        }
        let is_empty = variables.is_empty() && self.used.is_empty();
        (!is_empty).then(|| all.into_any_element())
    }

    fn draw_variable(
        offer: &Offer,
        tint: &Cell,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = Arc::clone(&offer.title);
        let is_now = tint.follows.as_deref() == Some(&*name);
        let id = SharedString::from(format!("paint/variable/{name}"));
        let fills = offer.swatch.clone().unwrap_or_default().0;
        framed(id, name.to_string(), is_now, look)
            .child(patch(&fills, (SQUARE, SQUARE), SQUARE / 2.0, cx))
            .on_click(cx.listener(move |own, _, _, cx| {
                own.answer(&Did::Follow(Arc::clone(&name)), cx);
            }))
            .into_any_element()
    }
}

fn plain(color: Color) -> Fill {
    Fill {
        kind: FillKind::Solid(color),
        opacity: 1.0,
        blend: Blend::Normal,
    }
}

/// The place of a colour that can be taken, with a ring around the one that is
/// there now.
fn framed(
    id: impl Into<gpui_kit::ElementId>,
    title: String,
    is_now: bool,
    look: &'static Look,
) -> Known {
    let title = SharedString::from(title);
    known(id)
        .role(Role::Button)
        .aria_label(title.clone())
        .aria_selected(is_now)
        .relative()
        .flex_none()
        .cursor_pointer()
        .tooltip(tip(title, None))
        .when(is_now, |own| {
            own.child(
                div()
                    .absolute()
                    .inset(px(-3.0))
                    .rounded(px(8.0))
                    .border_2()
                    .border_color(look.pick),
            )
        })
}
