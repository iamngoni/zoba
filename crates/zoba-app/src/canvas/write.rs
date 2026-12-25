//
//  Zoba
//  write.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Typing on the canvas: what keys do in a text, and how the system's
//! input methods put letters in it.

use std::ops::Range;

use gpui_kit::{
    Bounds, ClipboardItem, Context, ElementInputHandler, Entity, EntityInputHandler,
    Focusable as _, IntoElement, Keystroke, Pixels, Point, Styled as _, UTF16Selection, Window,
    canvas, point, px, size,
};
use zoba_hand::{Hand, Step};

use crate::canvas::CanvasView;

/// What a key does to a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Typed {
    /// The caret goes somewhere, and may take what is selected along.
    Step(Step, bool),
    /// Takes away everything up to there.
    RubOut(Step),
    /// Starts a new line.
    Break,
}

impl Typed {
    pub fn done_by(self, hand: &mut Hand) {
        match self {
            Self::Step(step, selects) => hand.step(step, selects),
            Self::RubOut(step) => hand.rub_out(step),
            Self::Break => hand.write("\n"),
        }
    }
}

/// What a key does in a text, unless it is a letter or a shortcut.
#[cfg(target_os = "macos")]
pub(super) fn typed(key: &Keystroke) -> Option<Typed> {
    let keys = key.modifiers;
    let name = key.key.as_str();
    if keys.control {
        // What the Mac's own fields do as well.
        return Some(match name {
            "a" => Typed::Step(Step::LineStart, keys.shift),
            "e" => Typed::Step(Step::LineEnd, keys.shift),
            "k" => Typed::RubOut(Step::LineEnd),
            "h" => Typed::RubOut(Step::Left),
            "d" => Typed::RubOut(Step::Right),
            _ => return None,
        });
    }
    let step = match (name, keys.platform, keys.alt) {
        ("left" | "backspace", true, _) | ("home", ..) => Step::LineStart,
        ("left" | "backspace", _, true) => Step::WordLeft,
        ("left" | "backspace", ..) => Step::Left,
        ("right" | "delete", true, _) | ("end", ..) => Step::LineEnd,
        ("right" | "delete", _, true) => Step::WordRight,
        ("right" | "delete", ..) => Step::Right,
        ("up", true, _) => Step::Start,
        ("up", ..) => Step::Up,
        ("down", true, _) => Step::End,
        ("down", ..) => Step::Down,
        ("enter", false, _) => return Some(Typed::Break),
        _ => return None,
    };
    if matches!(name, "backspace" | "delete") {
        Some(Typed::RubOut(step))
    } else {
        Some(Typed::Step(step, keys.shift))
    }
}

/// What a key does in a text, unless it is a letter or a shortcut.
#[cfg(not(target_os = "macos"))]
pub(super) fn typed(key: &Keystroke) -> Option<Typed> {
    let keys = key.modifiers;
    if keys.platform || keys.alt {
        return None;
    }
    let step = match (key.key.as_str(), keys.control) {
        ("home", true) => Step::Start,
        ("end", true) => Step::End,
        ("home", false) => Step::LineStart,
        ("end", false) => Step::LineEnd,
        ("left" | "backspace", true) => Step::WordLeft,
        ("left" | "backspace", false) => Step::Left,
        ("right" | "delete", true) => Step::WordRight,
        ("right" | "delete", false) => Step::Right,
        ("up", _) => Step::Up,
        ("down", _) => Step::Down,
        ("enter", false) => return Some(Typed::Break),
        _ => return None,
    };
    if matches!(key.key.as_str(), "backspace" | "delete") {
        Some(Typed::RubOut(step))
    } else {
        Some(Typed::Step(step, keys.shift))
    }
}

/// Lets the system type on the canvas while somebody writes in a text.
pub(super) fn ear(view: Entity<CanvasView>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, cx| {
            if view.read(cx).is_typing() {
                let focus = view.focus_handle(cx);
                window.handle_input(&focus, ElementInputHandler::new(bounds, view), cx);
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

impl EntityInputHandler for CanvasView {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        let writing = self.work(cx, Hand::writing)??;
        let own = writing.in_bytes(&range);
        let found = writing.in_utf16(&own);
        if found != range {
            *adjusted = Some(found);
        }
        writing.text.get(own).map(str::to_owned)
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let writing = self.work(cx, Hand::writing)??;
        Some(UTF16Selection {
            range: writing.in_utf16(&writing.picked),
            reversed: writing.is_back,
        })
    }

    fn marked_text_range(&self, _: &mut Window, cx: &mut Context<Self>) -> Option<Range<usize>> {
        let board = self.board()?.clone();
        let writing = board.update(cx, |board, cx| board.with(cx, Hand::writing))?;
        let marked = writing.marked.as_ref()?;
        Some(writing.in_utf16(marked))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.work(cx, Hand::composed);
    }

    fn paste(&mut self, item: ClipboardItem, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = item.text() {
            self.stay_seen();
            self.work(cx, |hand| hand.write(&text));
        }
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.stay_seen();
        self.work(cx, |hand| {
            hand.compose(range, text, None);
            hand.composed();
        });
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.stay_seen();
        self.work(cx, |hand| hand.compose(range, text, selected));
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let place = self.work(cx, |hand| hand.text_place(&range))??;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a canvas is a few thousand points wide"
        )]
        let [x, y, w, h] = [place.x, place.y, place.w, place.h].map(|side| px(side as f32));
        Some(Bounds::new(bounds.origin + point(x, y), size(w, h)))
    }

    fn character_index_for_point(
        &mut self,
        at: Point<Pixels>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        let at = at - self.bounds().origin;
        let at = (f64::from(at.x), f64::from(at.y));
        self.work(cx, |hand| hand.text_at(at))?
    }
}

#[cfg(test)]
#[path = "write_tests.rs"]
mod tests;
