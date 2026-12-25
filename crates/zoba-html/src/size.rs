//
//  Zoba
//  size.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Decides how layers get their sizes: from what is in them, from the room
//! there is, or from a number.
//!
//! This is only the first guess, and the one that is best to work with. What
//! doesn't come out as on the page is put right later.

use std::ops::RangeInclusive;

use zoba_doc::Rect;

use crate::{
    arrange::{self, Axis, Layer, Plan, Size, Way},
    piece::{Align, Justify, Side},
};

/// How far apart two sizes may be and still be meant to be the same.
const NEAR: f64 = 1.0;

/// What a layer stands in.
#[derive(Clone, Copy, Debug)]
struct Around<'a> {
    plan: &'a Plan,
    frame: Rect,
    /// Whether its width and its height are known without what is in it.
    is_given: (bool, bool),
}

impl Around<'_> {
    const fn is_given(&self, axis: Axis) -> bool {
        match axis {
            Axis::Across => self.is_given.0,
            Axis::Down => self.is_given.1,
        }
    }

    /// Whether something reaches from one side of the room to the other.
    fn spans(&self, own: &Rect, axis: Axis) -> bool {
        let (start, end) = axis.sides(self.plan.padding);
        let near = |a: f64, b: f64| (a - b).abs() <= NEAR;
        near(axis.start(own), axis.start(&self.frame) + start)
            && near(axis.end(own), axis.end(&self.frame) - end)
    }

    /// The way things follow each other in it.
    const fn line(&self) -> Option<Axis> {
        match self.plan.way {
            Way::Row => Some(Axis::Across),
            Way::Column => Some(Axis::Down),
            Way::Free | Way::Grid(_) => None,
        }
    }
}

/// Decides the sizes of everything in a layer that stands for itself.
pub(crate) fn size(top: &mut Layer) {
    top.w = Size::Is;
    // Some things in it only turn out to be as high as they are when the space
    // below them is theirs.
    for _ in 0..2 {
        let is_full = natural(top, Axis::Down) > top.rect.h - NEAR || top.hint.least.is_some();
        top.h = if top.hint.h == Side::Hug && is_full && top.plan.is_some() {
            Size::Hug
        } else {
            Size::Is
        };
        top.least = top.hint.least.filter(|_| top.h == Size::Hug);
        inside(top, (true, top.h == Size::Is));
        if top.h == Size::Hug {
            break;
        }
    }
}

/// Decides the sizes of what is in a layer, and in that.
pub(crate) fn inside(own: &mut Layer, is_given: (bool, bool)) {
    let Some(mut plan) = own.plan.take() else {
        return;
    };
    let frame = own.rect;
    let mut around = Around {
        plan: &plan,
        frame,
        is_given,
    };
    if stretches(&own.kids, &around) {
        plan.align = Align::Stretch;
        around = Around {
            plan: &plan,
            frame,
            is_given,
        };
    }
    for kid in &mut own.kids {
        for axis in [Axis::Across, Axis::Down] {
            let size = if kid.is_free || around.plan.way == Way::Free {
                free(kid, axis, &around)
            } else {
                flowing(kid, axis, &around)
            };
            axis.give(kid, size);
        }
        if around.plan.align != Align::Stretch || around.line() == Some(Axis::Down) {
            spaced(kid);
        }
        kid.most = kid.hint.most.filter(|_| kid.w == Size::Fill);
        kid.least = kid.hint.least.filter(|_| kid.h == Size::Hug);
        let given = |axis: Axis| match axis.given(kid) {
            Size::Is => true,
            Size::Fill => around.is_given(axis),
            Size::Hug => false,
        };
        let is_given = (given(Axis::Across), given(Axis::Down));
        inside(kid, is_given);
    }
    own.plan = Some(plan);
}

/// How much of what is left below something can be space that belongs to it.
/// Less than that is because of how letters stand in their lines, and more
/// because of what is around it.
const SPARE: RangeInclusive<f64> = 2.0..=64.0;

/// Something that is as high as what is in it has the space below that inside.
fn spaced(own: &mut Layer) {
    if own.h != Size::Hug || own.hint.least.is_some() {
        return;
    }
    let flow = own.kids.iter().filter(|kid| !kid.is_free);
    let end = flow.map(|kid| kid.rect.bottom()).reduce(f64::max);
    if let (Some(end), Some(plan)) = (end, &mut own.plan) {
        let is_at_top = match plan.way {
            Way::Column => plan.justify == Justify::Start,
            Way::Row => plan.align == Align::Start,
            Way::Grid(_) => true,
            Way::Free => false,
        };
        let space = own.rect.bottom() - end;
        let left = space - plan.padding[2];
        if is_at_top && !plan.wraps && SPARE.contains(&left) {
            plan.padding[2] = arrange::nice(space, 1, arrange::SLIGHT);
        }
    }
}

/// Whether things beside each other are made as high as the highest of them,
/// as cards in a row are.
fn stretches(kids: &[Layer], around: &Around<'_>) -> bool {
    let mut flow = kids.iter().filter(|kid| !kid.is_free);
    if matches!(around.plan.way, Way::Grid(_)) {
        return flow.any(|kid| kid.hint.h == Side::Fill && kid.plan.is_some());
    }
    let Some(line) = around.line().filter(|_| !around.plan.wraps) else {
        return false;
    };
    let across = line.other();
    if around.is_given(across) || flow.clone().count() < 2 {
        return false;
    }
    flow.clone().all(|kid| around.spans(&kid.rect, across))
        && flow.any(|kid| natural(kid, across) < across.size(&kid.rect) - NEAR)
}

/// The size of a layer in a row, a column or a grid.
fn flowing(kid: &Layer, axis: Axis, around: &Around<'_>) -> Size {
    let told = axis.side(&kid.hint);
    let is_given = around.is_given(axis);
    let can_hug = can_hug(kid, axis);
    let own = axis.size(&kid.rect);
    // Words with more room than they need have it because of something else.
    let is_roomy = kid.words.is_some() && natural(kid, axis) < own - NEAR;
    let hug = if can_hug && !is_roomy {
        Size::Hug
    } else {
        Size::Is
    };
    if matches!(around.plan.way, Way::Grid(_)) {
        return match (axis, told) {
            (Axis::Across, Side::Fill) => Size::Fill,
            (Axis::Down, Side::Fill) if kid.plan.is_none() && kid.words.is_none() => Size::Fill,
            (_, Side::Is) => Size::Is,
            _ => hug,
        };
    }
    if around.line() == Some(axis) {
        // Where the others leave no room, it has what was left. But nothing is
        // only as high as that when it says how high it is.
        let is_held = axis == Axis::Down && told == Side::Is;
        let is_squeezed = !can_hug && !is_held && kid.words.is_some() | kid.plan.is_some();
        let takes_rest = kid.hint.grows > 0.0 || told == Side::Fill || is_squeezed;
        let is_tight =
            !around.plan.wraps && matches!(around.plan.justify, Justify::Start | Justify::Between);
        return if is_given && takes_rest && is_tight {
            Size::Fill
        } else if told == Side::Is {
            Size::Is
        } else {
            hug
        };
    }
    if around.spans(&kid.rect, axis) {
        let is_short = natural(kid, axis) < own - NEAR;
        if is_given {
            let is_told = told == Side::Is && axis == Axis::Down;
            return match told {
                _ if is_told => Size::Is,
                Side::Hug if !is_short && can_hug => Size::Hug,
                _ => Size::Fill,
            };
        }
        // What it stands in is as large as the largest thing in it, and that
        // may be this one.
        return if told == Side::Is {
            Size::Is
        } else if around.plan.align == Align::Stretch && can_hug {
            Size::Hug
        } else if is_short || (around.plan.align == Align::Stretch && kid.plan.is_none()) {
            Size::Fill
        } else {
            hug
        };
    }
    if told == Side::Fill && kid.hint.most.is_some() && is_given && axis == Axis::Across {
        return Size::Fill;
    }
    if told == Side::Is || (told == Side::Fill && natural(kid, axis) < own - NEAR) {
        return Size::Is;
    }
    hug
}

/// The size of a layer that stands where it was put.
fn free(kid: &Layer, axis: Axis, around: &Around<'_>) -> Size {
    let told = axis.side(&kid.hint);
    let (start, end) = (
        axis.start(&kid.rect) - axis.start(&around.frame),
        axis.end(&around.frame) - axis.end(&kid.rect),
    );
    // Something that fills has the same margin on both sides.
    if told == Side::Fill && (start - end).abs() < 0.5 && around.is_given(axis) {
        return Size::Fill;
    }
    let is_full = natural(kid, axis) > axis.size(&kid.rect) - NEAR;
    if told != Side::Is && is_full && can_hug(kid, axis) {
        Size::Hug
    } else {
        Size::Is
    }
}

/// Whether something can be as large as what is in it.
fn can_hug(own: &Layer, axis: Axis) -> bool {
    if let Some(words) = &own.words {
        return axis == Axis::Down || (words.breaks.is_empty() && words.most.is_none());
    }
    let Some(plan) = &own.plan else {
        return false;
    };
    let mut flow = own.kids.iter().filter(|kid| !kid.is_free).peekable();
    if plan.way == Way::Free || flow.peek().is_none() {
        return false;
    }
    if axis == Axis::Down {
        return true;
    }
    // Text that broke would go on in one line, and make it far too wide.
    !plan.wraps && !flow.any(|kid| kid.hint.w != Side::Is && !can_hug(kid, axis) && is_soft(kid))
}

/// Whether something has text in it that broke for want of room.
fn is_soft(own: &Layer) -> bool {
    let has_broken = |own: &Layer| {
        let words = own.words.as_ref();
        words.is_some_and(|words| !words.breaks.is_empty() || words.most.is_some())
    };
    has_broken(own) || own.kids.iter().any(is_soft)
}

/// How large a layer is because of what is in it, as far as one can tell from
/// where that is.
pub(crate) fn natural(own: &Layer, axis: Axis) -> f64 {
    let size = axis.size(&own.rect);
    if let Some(words) = &own.words {
        let is_line = axis == Axis::Across && words.breaks.is_empty() && words.most.is_none();
        return if is_line { words.width.min(size) } else { size };
    }
    let Some(plan) = &own.plan else {
        return size;
    };
    if plan.wraps || matches!(plan.way, Way::Free | Way::Grid(_)) {
        // One that fills its room says nothing about how large that is, only
        // how much it needs.
        if axis.side(&own.hint) != Side::Fill || plan.way != Way::Free {
            return size;
        }
        let ends = own
            .kids
            .iter()
            .map(|kid| axis.end(&kid.rect) - axis.start(&own.rect));
        return ends.fold(0.0, f64::max).min(size);
    }
    let wanted = |kid: &Layer| match axis.side(&kid.hint) {
        Side::Is => axis.size(&kid.rect),
        // What fills says nothing about how large it wants to be, and with
        // nothing in it it doesn't care.
        Side::Fill if kid.plan.is_none() && kid.words.is_none() => 0.0,
        _ => natural(kid, axis),
    };
    let flow = own.kids.iter().filter(|kid| !kid.is_free);
    let is_along = (plan.way == Way::Row) == (axis == Axis::Across);
    let inner = if is_along {
        let (mut all, mut count) = (0.0, 0.0);
        for kid in flow {
            all += wanted(kid);
            count += 1.0;
        }
        all + plan.gap.0 * (count - 1.0_f64).max(0.0)
    } else {
        flow.map(wanted).fold(0.0, f64::max)
    };
    let (start, end) = axis.sides(plan.padding);
    start + inner + end
}

#[cfg(test)]
#[path = "size_tests.rs"]
mod tests;
