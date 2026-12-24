//
//  Zoba
//  ramps.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The colours of a gradient along a line, and those of a mesh where they are
//! in it.

use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent,
    ParentElement as _, Role, SharedString, StatefulInteractiveElement as _, Styled as _, div,
    hsla, prelude::FluentBuilder as _, px,
};
use zoba_doc::GradientStop;
use zoba_file::Color;
use zoba_panel::inspect::{Pot, Shade, Sort};

use super::{
    Drag, Paintbox, WIDE,
    tints::{knob, line, share},
};
use crate::{
    look::{Look, SIDE, paint},
    ui::{known, press, swatch::patch},
};

/// How long the line of a gradient is. The rest is for the buttons.
const LONG: f32 = WIDE - 52.0;
const THICK: f32 = 14.0;
/// How large the mark of a colour on it is.
const MARK: (f32, f32) = (14.0, 22.0);
/// How tall the picture of a mesh is.
const TALL: f32 = 110.0;
/// How large the mark of a point in it is.
const DOT: f32 = 12.0;

impl Paintbox {
    /// What the colours are of, when there are several.
    pub(super) fn draw_ramp(
        &self,
        pot: &Pot,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let shades = pot.shades();
        match pot.sort() {
            sort if sort.is_gradient() => Some(self.draw_line(&shades, look, cx)),
            Sort::Mesh => Some(self.draw_mesh(pot, &shades, look, cx)),
            _ => None,
        }
    }

    fn draw_line(
        &self,
        shades: &[Shade],
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let stops = shades.iter().map(|shade| GradientStop {
            color: shade.color,
            at: share(shade.at.0),
        });
        // The first and the last colour are as wide as half their marks.
        let long = LONG - MARK.0;
        let strip = known("paint/line")
            .role(Role::Button)
            .aria_label("Add a colour here")
            .absolute()
            .top(px((MARK.1 - THICK) / 2.0))
            .left(px(MARK.0 / 2.0))
            .cursor_copy()
            .child(patch(&[line(stops.collect())], (long, THICK), 4.0, cx))
            .child(self.spots.ramp.mark());
        let strip = strip.on_mouse_down(
            MouseButton::Left,
            cx.listener(|own, event: &MouseDownEvent, window, cx| {
                window.prevent_default();
                window.focus(&own.focus, cx);
                cx.stop_propagation();
                if let Some(pot) = own.pot() {
                    own.grab(Drag::New(Box::new(pot)), event.position, cx);
                }
            }),
        );
        let now = self.stop.get();
        let mut marks: Vec<_> = shades.iter().enumerate().collect();
        // The one that is selected is over the others.
        marks.sort_by_key(|(at, _)| *at == now);
        let marks: Vec<_> = marks
            .into_iter()
            .map(|(at, shade)| Self::draw_mark(at, shade, long, at == now, look, cx))
            .collect();
        let count = shades.len();
        let reverse = press::small(
            "paint/reverse",
            "arrow-left-right",
            "Turn it the other way round",
            cx,
        )
        .size(px(24.0))
        .on_click(cx.listener(|own, _, _, cx| own.reverse(cx)));
        let remove = press::keyed(
            "paint/remove",
            "minus",
            "Remove this colour",
            Some("⌫".to_owned()),
            cx,
        )
        .size(px(24.0))
        .when(count < 3, |own| own.opacity(0.4))
        .on_click(cx.listener(|own, _, _, cx| own.remove(cx)));
        div()
            .flex()
            .flex_none()
            .items_center()
            .px(px(SIDE))
            .pb(px(12.0))
            .child(
                div()
                    .relative()
                    .flex_none()
                    .w(px(LONG))
                    .h(px(MARK.1))
                    .mr(px(4.0))
                    .child(strip)
                    .children(marks),
            )
            .child(reverse)
            .child(remove)
            .into_any_element()
    }

    /// The mark of a colour on the line.
    fn draw_mark(
        at: usize,
        shade: &Shade,
        long: f32,
        is_now: bool,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ring = if is_now {
            look.pick
        } else {
            hsla(0.0, 0.0, 1.0, 1.0)
        };
        let place = (shade.at.0 * 100.0).round();
        known(("paint/stop", at))
            .role(Role::Slider)
            .aria_label(SharedString::from(shade.color.to_string()))
            .aria_value(SharedString::from(format!("{place}%")))
            .aria_selected(is_now)
            .absolute()
            .left(px(share(shade.at.0) * long))
            .top_0()
            .w(px(MARK.0))
            .h(px(MARK.1))
            .rounded(px(5.0))
            .border_2()
            .border_color(ring)
            .bg(paint(shade.color.with_alpha(u8::MAX)))
            .shadow_md()
            .cursor_ew_resize()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |own, event: &MouseDownEvent, window, cx| {
                    window.prevent_default();
                    window.focus(&own.focus, cx);
                    cx.stop_propagation();
                    own.pick(at, cx);
                    own.grasp(event.position, cx);
                }),
            )
            .into_any_element()
    }

    fn draw_mesh(
        &self,
        pot: &Pot,
        shades: &[Shade],
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let now = self.stop.get();
        let dots: Vec<_> = shades
            .iter()
            .enumerate()
            .map(|(at, shade)| Self::draw_dot(at, shade, at == now, look, cx))
            .collect();
        // The marks reach over its edges.
        div()
            .flex_none()
            .px(px(SIDE))
            .pt(px(6.0))
            .pb(px(18.0))
            .child(
                div()
                    .relative()
                    .child(patch(&[pot.fill()], (WIDE, TALL), 6.0, cx))
                    .children(dots),
            )
            .into_any_element()
    }

    /// The mark of a point of a mesh.
    fn draw_dot(
        at: usize,
        shade: &Shade,
        is_now: bool,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Points can be outside the layer.
        let (x, y) = (shade.at.0.clamp(0.0, 1.0), shade.at.1.clamp(0.0, 1.0));
        let color: Color = shade.color;
        let size = if is_now { DOT + 4.0 } else { DOT };
        let dot = knob((size / 2.0, size / 2.0), size, color)
            .when(is_now, |own| own.border_color(look.pick));
        known(("paint/stop", at))
            .role(Role::Button)
            .aria_label(SharedString::from(color.to_string()))
            .aria_selected(is_now)
            .absolute()
            .left(px(share(x) * WIDE - size / 2.0))
            .top(px(share(y) * TALL - size / 2.0))
            .size(px(size))
            .cursor_pointer()
            .child(dot)
            .on_click(cx.listener(move |own, _, _, cx| own.pick(at, cx)))
            .into_any_element()
    }
}
