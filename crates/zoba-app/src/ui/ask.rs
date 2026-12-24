//
//  Zoba
//  ask.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A small panel that asks for a few words, such as a name.

use std::rc::Rc;

use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window,
    component::input::{Input, InputEvent, InputState},
    div, px,
};

use super::{
    floats::{Floating, Floats, Leave, Place},
    press,
};
use crate::look::{FIELD, Look};

/// What to ask.
#[derive(Clone, Debug, Default)]
pub struct Question {
    /// What stands over the field.
    pub title: SharedString,
    /// What the field says at first.
    pub words: SharedString,
    /// What shows in it while it is empty.
    pub hint: SharedString,
    /// What the button says.
    pub yes: SharedString,
    /// Whether nothing is an answer as well.
    pub can_be_empty: bool,
}

/// Hears the answer.
type Hear = Rc<dyn Fn(String, &mut Window, &mut App)>;

struct Ask {
    question: Question,
    input: Entity<InputState>,
    hear: Hear,
    _watch: Subscription,
}

impl EventEmitter<Leave> for Ask {}

impl Floating for Ask {}

impl Focusable for Ask {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl Ask {
    fn answer(&self, window: &mut Window, cx: &mut Context<Self>) {
        let words = self.input.read(cx).value().trim().to_owned();
        if words.is_empty() && !self.question.can_be_empty {
            return;
        }
        cx.emit(Leave);
        let hear = Rc::clone(&self.hear);
        // Once this has gone, so that whoever hears it can open something else.
        window.defer(cx, move |window, cx| hear(words, window, cx));
    }
}

impl Render for Ask {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        div()
            .w(px(250.0))
            .p(px(12.0))
            .flex()
            .flex_col()
            .gap(px(9.0))
            .child(
                div()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(self.question.title.clone()),
            )
            .child(
                div()
                    .h(px(FIELD))
                    .px(px(9.0))
                    .flex()
                    .items_center()
                    .rounded(px(6.0))
                    .bg(look.raise)
                    .child(
                        Input::new(&self.input)
                            .appearance(false)
                            .bordered(false)
                            .focus_bordered(false)
                            .aria_label(self.question.title.clone())
                            .p_0(),
                    ),
            )
            .child(
                div().flex().justify_end().child(
                    press::main("answer", self.question.yes.clone(), cx)
                        .on_click(cx.listener(|ask, _, window, cx| ask.answer(window, cx))),
                ),
            )
    }
}

/// Asks for a few words, and calls `hear` with them unless they are none.
pub fn ask(
    floats: &Entity<Floats>,
    place: Place,
    question: Question,
    window: &mut Window,
    cx: &mut App,
    hear: impl Fn(String, &mut Window, &mut App) + 'static,
) {
    let view = cx.new(|cx| {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(question.hint.clone())
                .default_value(question.words.clone())
        });
        input.update(cx, |input, cx| input.select_all(window, cx));
        let watch = cx.subscribe_in(&input, window, |ask: &mut Ask, _, event, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                ask.answer(window, cx);
            }
        });
        Ask {
            question,
            input,
            hear: Rc::new(hear),
            _watch: watch,
        }
    });
    floats.update(cx, |floats, cx| {
        floats.show("ask", place, &view, window, cx);
    });
}
