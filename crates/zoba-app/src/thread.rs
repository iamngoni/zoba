//
//  Zoba
//  thread.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What somebody and their agents say to each other about one place of a
//! design: the comment, its answers, and a field for one more.

use std::sync::Arc;

use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Render, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, actions,
    component::{
        Sizable as _, Size,
        input::{InputEvent, Textarea, TextareaState},
        menu::PopupMenuItem,
    },
    div,
    prelude::FluentBuilder as _,
    px,
};
use jiff::{Timestamp, Unit, tz::TimeZone};
use zoba_file::{Color, Comment, Id, Reply};
use zoba_hand::{Busy, Remark};
use zoba_panel::when::day_and_time;

use crate::{
    board::Board,
    look::{Look, SIZE, SMALL, paint},
    ui::{
        Spot,
        floats::{Floating, Floats, Leave, Place, open_menu},
        icon, known, press,
        tip::tip,
    },
};

/// How wide it is.
const WIDE: f32 = 300.0;
/// How much of a long talk is seen at once.
const TALL: f32 = 340.0;

actions!(
    remark,
    [
        /// Leaves without what was typed.
        Drop,
    ]
);

/// Lets its keys work.
pub fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", Drop, Some("Remark > Input"))]);
}

/// A comment with its answers, or a new one.
pub struct Thread {
    board: Entity<Board>,
    floats: Entity<Floats>,
    what: Remark,
    field: Entity<TextareaState>,
    /// Whether what is typed is what the comment says from then on.
    is_changing: bool,
    _heard: Subscription,
}

impl EventEmitter<Leave> for Thread {}

impl Floating for Thread {
    /// What was typed counts, and before anything else happens to the design:
    /// a press on the canvas has begun something there by then.
    fn going(&mut self, cx: &mut Context<Self>) {
        self.finish(cx);
    }
}

impl std::fmt::Debug for Thread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Thread")
            .field("what", &self.what)
            .finish_non_exhaustive()
    }
}

impl Focusable for Thread {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

/// A time in milliseconds, the way comments write it.
fn written(at: i64) -> String {
    let at = Timestamp::from_millisecond(at).unwrap_or_default();
    at.round(Unit::Second).unwrap_or(at).to_string()
}

impl Thread {
    /// About a comment that is there, or one that somebody is about to write.
    pub fn new(
        board: &Entity<Board>,
        what: Remark,
        floats: &Entity<Floats>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (least, hint) = match what {
            Remark::New { .. } => (2, "What should change here?"),
            Remark::Old(_) => (1, "Answer"),
        };
        let field = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(least, 9)
                .submit_on_enter(true)
                .placeholder(hint)
        });
        let heard = cx.subscribe_in(&field, window, |thread, _, event, window, cx| match event {
            InputEvent::PressEnter { shift: false, .. } => thread.send(window, cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        });
        Self {
            board: board.clone(),
            floats: floats.clone(),
            what,
            field,
            is_changing: false,
            _heard: heard,
        }
    }

    /// The comment, unless it isn't there yet.
    const fn id(&self) -> Option<Id> {
        match self.what {
            Remark::Old(id) => Some(id),
            Remark::New { .. } => None,
        }
    }

    fn words(&self, cx: &App) -> String {
        self.field.read(cx).value().trim().to_owned()
    }

    /// Writes down what was typed, if anything was.
    fn finish(&mut self, cx: &mut Context<Self>) -> bool {
        let words = self.words(cx);
        if words.is_empty() {
            return false;
        }
        let (what, is_changing) = (self.what, self.is_changing);
        self.is_changing = false;
        self.board.update(cx, |board, cx| {
            let at = written(board.desk().engine().now());
            board.with(cx, |hand| match what {
                Remark::New { on, x, y } => hand.add_comment((on, x, y), &words, &at),
                Remark::Old(id) if is_changing => hand.reword_comment(id, &words),
                Remark::Old(id) => hand.answer_comment(id, &words, &at),
            })
        })
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.finish(cx) {
            return;
        }
        self.clear(window, cx);
        if self.id().is_none() {
            cx.emit(Leave);
        }
        cx.notify();
    }

    fn clear(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.field
            .update(cx, |field, cx| field.set_value("", window, cx));
    }

    /// Somebody thought better of it.
    fn drop_it(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear(window, cx);
        if self.is_changing {
            self.is_changing = false;
            cx.notify();
        } else {
            cx.emit(Leave);
        }
    }

    /// Lets somebody change what they wrote.
    fn change(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let doc = self.board.read(cx).doc().clone();
        let Some(comment) = self.id().and_then(|id| doc.comment(id)) else {
            return;
        };
        let words = SharedString::from(Arc::clone(&comment.first.text));
        self.is_changing = true;
        self.field.update(cx, |field, cx| {
            field.set_value(words, window, cx);
            field.select_all(window, cx);
            field.focus(window, cx);
        });
        cx.notify();
    }

    /// It is dealt with, or it isn't after all.
    fn resolve(&self, id: Id, is_done: bool, cx: &mut Context<Self>) {
        self.board.update(cx, |board, cx| {
            board.with(cx, |hand| hand.resolve_comment(id, is_done));
        });
        if is_done {
            cx.emit(Leave);
        }
    }

    fn remove(&self, id: Id, cx: &mut Context<Self>) {
        self.board.update(cx, |board, cx| {
            board.with(cx, |hand| hand.remove_comment(id));
        });
        cx.emit(Leave);
    }

    /// Everything that was said, the comment first.
    fn draw_talk(
        &self,
        comment: &Comment,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let now = self.board.read(cx).desk().engine().now() / 1000;
        let zone = TimeZone::system();
        let ends = Self::draw_ends(comment, look, cx);
        let first = draw_reply(0, &comment.first, now, &zone, Some(ends), look);
        let rest = comment.replies.iter().enumerate();
        let rest = rest.map(|(at, own)| draw_reply(at + 1, own, now, &zone, None, look));
        div()
            .id("talk")
            .flex()
            .flex_col()
            .gap(px(12.0))
            .max_h(px(TALL))
            .px(px(12.0))
            .pt(px(12.0))
            .overflow_y_scroll()
            .child(first)
            .children(rest)
            .into_any_element()
    }

    /// What can be done with the comment as a whole.
    fn draw_ends(comment: &Comment, look: &'static Look, cx: &mut Context<Self>) -> AnyElement {
        let (id, is_done) = (comment.id, comment.resolved);
        let is_own = !comment.first.agent;
        let spot = Spot::default();
        let mark = spot.mark();
        let title = if is_done {
            "Open it again"
        } else {
            "It is dealt with"
        };
        let done = press::small("remark/done", "check", title, cx)
            .when(is_done, |own| own.bg(look.over).text_color(look.text))
            .on_click(cx.listener(move |thread, _, _, cx| thread.resolve(id, !is_done, cx)));
        let more = press::small("remark/more", "ellipsis", "What else can be done", cx)
            .relative()
            .child(mark)
            .on_click(cx.listener(move |thread, _, window, cx| {
                let own = cx.entity();
                let place = Place::UnderRight(spot.bounds());
                open_menu(&thread.floats, "remark/menu", place, window, cx, {
                    move |menu, _, _| {
                        let (change, remove) = (own.clone(), own);
                        let change = PopupMenuItem::new("Change what it says").on_click(
                            move |_, window, cx| {
                                change.update(cx, |thread, cx| thread.change(window, cx));
                            },
                        );
                        let remove = PopupMenuItem::new("Remove").on_click(move |_, _, cx| {
                            remove.update(cx, |thread, cx| thread.remove(id, cx));
                        });
                        // Nobody changes what somebody else has said.
                        let menu = if is_own { menu.item(change) } else { menu };
                        menu.item(remove)
                    }
                });
            }));
        div()
            .flex()
            .flex_none()
            .gap(px(2.0))
            .child(done)
            .child(more)
            .into_any_element()
    }

    fn draw_field(&self, look: &'static Look, cx: &mut Context<Self>) -> AnyElement {
        let is_empty = self.words(cx).is_empty();
        let label = match self.what {
            _ if self.is_changing => "What it says",
            Remark::New { .. } => "A comment",
            Remark::Old(_) => "An answer",
        };
        let send = known("remark/send")
            .role(Role::Button)
            .aria_label("Send it")
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(20.0))
            .rounded_full()
            .map(|own| {
                if is_empty {
                    own.bg(look.over).text_color(look.faint)
                } else {
                    own.bg(look.pick).text_color(look.on_pick)
                }
            })
            .tooltip(tip("Send it", Some("⏎".to_owned())))
            .child(icon("arrow-up", 13.0))
            .on_click(cx.listener(|thread, _, window, cx| thread.send(window, cx)));
        div()
            .key_context("Remark")
            .m(px(12.0))
            .flex()
            .items_end()
            .gap(px(6.0))
            .p(px(5.0))
            .rounded(px(8.0))
            .bg(look.raise)
            .on_action(cx.listener(|thread, _: &Drop, window, cx| thread.drop_it(window, cx)))
            .child(
                div().flex_1().min_w_0().child(
                    Textarea::new(&self.field)
                        .appearance(false)
                        .bordered(false)
                        .aria_label(label)
                        .with_size(Size::XSmall)
                        .text_size(px(SIZE)),
                ),
            )
            .child(send)
            .into_any_element()
    }
}

impl Render for Thread {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let doc = self.board.read(cx).doc().clone();
        let comment = self.id().and_then(|id| doc.comment(id));
        let talk = comment.map(|own| self.draw_talk(own, look, cx));
        let is_new = self.id().is_none();
        div()
            .flex()
            .flex_col()
            .w(px(WIDE))
            .children(talk)
            .child(self.draw_field(look, cx))
            .when(is_new, |own| {
                own.child(
                    div()
                        .px(px(12.0))
                        .pb(px(12.0))
                        .mt(px(-4.0))
                        .text_size(px(SMALL))
                        .text_color(look.faint)
                        .child("Agents see this too, and can deal with it when you ask."),
                )
            })
    }
}

/// What somebody said, and when.
fn draw_reply(
    at: usize,
    reply: &Reply,
    now: i64,
    zone: &TimeZone,
    ends: Option<AnyElement>,
    look: &'static Look,
) -> AnyElement {
    let color = Busy::color_of(&reply.by);
    let letter = reply.by.chars().next().unwrap_or('?').to_uppercase();
    let then = reply.at.parse::<Timestamp>().ok();
    let then = then.map_or_default(|at| day_and_time(at.as_second(), now, zone));
    let words = SharedString::from(Arc::clone(&reply.text));
    let by = SharedString::from(Arc::clone(&reply.by));
    let face = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(18.0))
        .rounded_full()
        .bg(paint(color))
        .text_color(paint(Busy::ink_on(color, Color::WHITE)))
        .text_size(px(10.0))
        .font_weight(FontWeight::BOLD)
        .child(SharedString::from(letter.to_string()));
    known(("remark", at))
        .role(Role::ListItem)
        .aria_label(SharedString::from(format!("{by}: {words}")))
        .flex()
        .gap(px(8.0))
        .child(face)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .min_h(px(18.0))
                        .child(div().font_weight(FontWeight::MEDIUM).child(by))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(SMALL))
                                .text_color(look.faint)
                                .child(SharedString::from(then)),
                        )
                        .children(ends),
                )
                .child(div().whitespace_normal().child(words)),
        )
        .into_any_element()
}

#[cfg(test)]
#[path = "thread_tests.rs"]
mod tests;
