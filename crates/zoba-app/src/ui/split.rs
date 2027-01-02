//
//  Zoba
//  split.rs
//
//  Created by Ngonidzashe Mangudya on 02/01/2027.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Draggable dividers between panels and sections, and the bounds that keep
//! every part usable.

use gpui_kit::{
    App, Div, InteractiveElement as _, MouseButton, MouseDownEvent, ParentElement as _, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};
use serde::{Deserialize, Serialize};

use crate::{
    look::Look,
    ui::{Known, known},
};

/// How wide the panel on the left is at first, at least, and at most.
pub const LEFT: f32 = 252.0;
/// The narrowest the panel on the left may get.
pub const LEFT_MIN: f32 = 180.0;
/// The widest the panel on the left may get.
pub const LEFT_MAX: f32 = 520.0;
/// How wide the panel on the right is at first, at least, and at most.
pub const RIGHT: f32 = 276.0;
/// The narrowest the panel on the right may get.
pub const RIGHT_MIN: f32 = 220.0;
/// The widest the panel on the right may get.
pub const RIGHT_MAX: f32 = 520.0;
/// How much width the canvas always keeps between the two panels.
pub const CANVAS_MIN: f32 = 240.0;
/// How tall the sections of the left panel are at least.
pub const PAGES_MIN: f32 = 76.0;
/// How much height the list of layers always keeps.
pub const LAYERS_MIN: f32 = 120.0;
/// How tall the list of agents is at least.
pub const AGENTS_MIN: f32 = 72.0;
/// How wide the list of changes in the history is at least and at most.
pub const HISTORY_MIN: f32 = 220.0;
/// The widest the list of changes in the history may get.
pub const HISTORY_MAX: f32 = 560.0;
/// How much width the pictures of a change always keep.
pub const HISTORY_PREVIEW_MIN: f32 = 320.0;
/// How wide the grab strip around a 1px divider line is.
pub const GRIP: f32 = 9.0;
/// Half of the grab strip, so it sits centred on a 1px line.
pub const HALF: f32 = 4.0;

/// The two 1px horizontal dividers inside the left panel.
const COLUMN_LINES: f32 = 2.0;

/// How wide and tall the panels of the window are, as somebody dragged them.
/// `None` means the usual size, or fitting what is inside.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Panels {
    /// How wide the panel on the left is.
    pub left: Option<f32>,
    /// How wide the panel on the right is.
    pub right: Option<f32>,
    /// How tall the list of pages is.
    pub pages: Option<f32>,
    /// How tall the list of agents is.
    pub agents: Option<f32>,
    /// How wide the list of changes in the history is.
    pub history: Option<f32>,
}

/// Which way a divider is dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Left and right, on a vertical line.
    Across,
    /// Up and down, on a horizontal line.
    Down,
}

fn clean(value: Option<f32>, fallback: f32) -> f32 {
    value.filter(|own| own.is_finite()).unwrap_or(fallback)
}

/// Scales two sizes down together so they fit in `room`, keeping their minimums
/// whenever there is room for those.
fn fit_pair(first: f32, second: f32, first_min: f32, second_min: f32, room: f32) -> (f32, f32) {
    let total = first + second;
    if total <= room {
        return (first, second);
    }
    let mins = first_min + second_min;
    if room <= mins {
        let share = room / mins;
        let first = (first_min * share).floor();
        let second = (room - first).max(0.0);
        return (first, second);
    }
    let share = (room - mins) / (total - mins);
    let first = (first_min + (first - first_min) * share).round();
    let second = (room - first).clamp(second_min, second);
    (first, second)
}

/// How wide the panels on the left and right are in a window `wide` points
/// across, always leaving room for the canvas between them.
#[must_use]
pub fn sides(left: Option<f32>, right: Option<f32>, wide: f32) -> (f32, f32) {
    let left = clean(left, LEFT).clamp(LEFT_MIN, LEFT_MAX);
    let right = clean(right, RIGHT).clamp(RIGHT_MIN, RIGHT_MAX);
    if !wide.is_finite() || wide <= 0.0 {
        return (left, right);
    }
    let room = (wide - CANVAS_MIN).max(0.0);
    fit_pair(left, right, LEFT_MIN, RIGHT_MIN, room)
}

/// How wide one side panel may be dragged while the other stays `other` wide.
#[must_use]
pub fn side_max(other: f32, wide: f32, min: f32, max: f32) -> f32 {
    if !wide.is_finite() || wide <= 0.0 {
        return max;
    }
    let other = if other.is_finite() {
        other.max(0.0)
    } else {
        0.0
    };
    (wide - other - CANVAS_MIN).clamp(min, max)
}

/// How tall the pages and agents sections are inside a left panel `tall`
/// points high, leaving room for the layers between them.
#[must_use]
pub fn column(
    pages: Option<f32>,
    agents: Option<f32>,
    pages_now: f32,
    agents_now: f32,
    tall: f32,
) -> (Option<f32>, Option<f32>) {
    let pages = pages.filter(|own| own.is_finite());
    let agents = agents.filter(|own| own.is_finite());
    if !tall.is_finite() || tall <= 0.0 {
        return (
            pages.map(|own| own.max(PAGES_MIN)),
            agents.map(|own| own.max(AGENTS_MIN)),
        );
    }
    let room = (tall - COLUMN_LINES - LAYERS_MIN).max(0.0);
    let non_negative = |own: f32| if own.is_finite() { own.max(0.0) } else { 0.0 };
    match (pages, agents) {
        (None, None) => (None, None),
        (Some(pages), None) => {
            let most = (room - non_negative(agents_now)).max(PAGES_MIN).min(room);
            let pages = pages.clamp(PAGES_MIN.min(most), most);
            (Some(pages), None)
        }
        (None, Some(agents)) => {
            let most = (room - non_negative(pages_now)).max(AGENTS_MIN).min(room);
            let agents = agents.clamp(AGENTS_MIN.min(most), most);
            (None, Some(agents))
        }
        (Some(pages), Some(agents)) => {
            let (pages, agents) = fit_pair(
                pages.max(PAGES_MIN),
                agents.max(AGENTS_MIN),
                PAGES_MIN,
                AGENTS_MIN,
                room,
            );
            (Some(pages), Some(agents))
        }
    }
}

/// How tall one section of the left panel may be dragged while the other takes
/// `other` points.
#[must_use]
pub fn section_max(other: f32, tall: f32, min: f32) -> f32 {
    if !tall.is_finite() || tall <= 0.0 {
        return min;
    }
    let room = (tall - COLUMN_LINES - LAYERS_MIN).max(0.0);
    let other = if other.is_finite() {
        other.max(0.0)
    } else {
        0.0
    };
    (room - other).max(min).min(room)
}

/// How wide the list of changes in the history may be dragged.
#[must_use]
pub fn history_max(wide: f32) -> f32 {
    if !wide.is_finite() || wide <= 0.0 {
        return HISTORY_MAX;
    }
    let lo = HISTORY_MIN.min(wide * 0.5);
    (wide - HISTORY_PREVIEW_MIN).clamp(lo, HISTORY_MAX)
}

/// How wide the list of changes in the history is.
#[must_use]
pub fn history_list(wanted: Option<f32>, default: f32, wide: f32) -> f32 {
    let hi = history_max(wide);
    let lo = HISTORY_MIN.min(hi);
    clean(wanted, default).clamp(lo, hi)
}

/// A size after dragging a divider from `start_pos` to `now_pos`. `sign` is
/// `1.0` when moving further right or down makes it larger, and `-1.0` when it
/// makes it smaller.
#[must_use]
pub fn moved(start_size: f32, start_pos: f32, now_pos: f32, sign: f32, min: f32, max: f32) -> f32 {
    let (lo, hi) = (min.min(max), min.max(max));
    let next = start_size + (now_pos - start_pos) * sign;
    if !next.is_finite() {
        return lo;
    }
    next.round().clamp(lo, hi)
}

/// An invisible grab strip centred on a divider line, lighting up when hovered
/// or dragged.
pub fn handle(
    id: &'static str,
    label: &'static str,
    way: Way,
    is_active: bool,
    look: &'static Look,
    on_press: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Known {
    let group = SharedString::from(id);
    let hover = look.pick.opacity(0.6);
    let bar = match way {
        Way::Across => div().w(px(2.0)).h_full(),
        Way::Down => div().h(px(2.0)).w_full(),
    }
    .when(is_active, |own| own.bg(look.pick))
    .when(!is_active, |own| {
        own.group_hover(group.clone(), move |own| own.bg(hover))
    });
    let own = known(id)
        .group(group)
        .role(Role::Splitter)
        .aria_label(label)
        .occlude()
        .flex()
        .child(bar)
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
            on_press(event, window, cx);
        });
    match way {
        Way::Across => own.justify_center().cursor_col_resize(),
        Way::Down => own.items_center().cursor_row_resize(),
    }
}

/// A 1px horizontal divider with a wider grab strip centred over it.
pub fn line(
    id: &'static str,
    label: &'static str,
    is_active: bool,
    look: &'static Look,
    on_press: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Div {
    div()
        .relative()
        .flex_none()
        .h(px(1.0))
        .w_full()
        .bg(look.line)
        .child(
            handle(id, label, Way::Down, is_active, look, on_press)
                .absolute()
                .top(px(-HALF))
                .bottom(px(-HALF))
                .left_0()
                .right_0(),
        )
}

/// Holds the resize pointer steady over the whole window while a divider is
/// dragged.
#[must_use]
pub fn veil(way: Way) -> Div {
    let own = div().absolute().inset_0().occlude();
    match way {
        Way::Across => own.cursor_col_resize(),
        Way::Down => own.cursor_row_resize(),
    }
}

#[cfg(test)]
#[path = "split_tests.rs"]
mod tests;
