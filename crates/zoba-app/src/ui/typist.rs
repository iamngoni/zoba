//
//  Zoba
//  typist.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Typing in the fields of a panel. A panel can have dozens of them, but only
//! one is typed in at a time, so there is one editor that goes from field to
//! field. All others are plain words.

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, InteractiveElement as _,
    IntoElement as _, KeyBinding, MouseButton, ParentElement as _, Pixels, Point, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, UniformListScrollHandle, Window,
    actions, anchored,
    component::{
        Sizable as _, Size,
        input::{Input, InputEvent, InputState, Textarea, TextareaState},
    },
    deferred, div, point,
    prelude::FluentBuilder as _,
    px, uniform_list,
};
use zoba_panel::inspect::Offer;

use super::{Spot, known, swatch::swatch};
use crate::look::{FIELD, Look, SIZE, SMALL};

/// How many offers are seen at once.
const SEEN: usize = 9;
/// How tall each of them is.
const TALL: f32 = 26.0;

actions!(
    field,
    [
        /// Goes to the next field.
        Next,
        /// Goes to the field before.
        Before,
        /// One step more, or the offer above.
        Up,
        /// One step less, or the offer below.
        Down,
        /// Ten steps more.
        FarUp,
        /// Ten steps less.
        FarDown,
        /// Takes what is typed, or the offer.
        Take,
        /// Leaves it as it was.
        Leave,
    ]
);

/// Lets the keys work that mean something of their own in a field.
pub fn init(cx: &mut App) {
    const LINE: Option<&str> = Some("Field > Input");
    const LINES: Option<&str> = Some("Lines > Input");
    const TAKE: &str = if cfg!(target_os = "macos") {
        "cmd-enter"
    } else {
        "ctrl-enter"
    };
    cx.bind_keys([
        KeyBinding::new("tab", Next, LINE),
        KeyBinding::new("shift-tab", Before, LINE),
        KeyBinding::new("up", Up, LINE),
        KeyBinding::new("down", Down, LINE),
        KeyBinding::new("shift-up", FarUp, LINE),
        KeyBinding::new("shift-down", FarDown, LINE),
        KeyBinding::new("enter", Take, LINE),
        KeyBinding::new("escape", Leave, LINE),
        KeyBinding::new("tab", Next, LINES),
        KeyBinding::new("shift-tab", Before, LINES),
        KeyBinding::new(TAKE, Take, LINES),
        KeyBinding::new("escape", Leave, LINES),
    ]);
}

/// Gives what fits the words somebody has typed so far.
pub type Offers = Rc<dyn Fn(&str) -> Vec<Offer>>;

/// A field that somebody wants to type in.
#[derive(Clone, Default)]
pub struct Start {
    /// Which one it is.
    pub id: SharedString,
    /// What is in it.
    pub words: SharedString,
    /// What shows while it is empty.
    pub hint: SharedString,
    /// Whether it has several lines.
    pub is_long: bool,
    /// How much a step of an arrow key is, when it is a number.
    pub step: Option<f64>,
    /// What there is to choose from.
    pub offers: Option<Offers>,
    /// Whether all of that shows at once.
    pub is_listed: bool,
}

impl std::fmt::Debug for Start {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Start")
            .field("id", &self.id)
            .field("words", &self.words)
            .finish_non_exhaustive()
    }
}

/// What came of typing.
#[derive(Clone, Debug, PartialEq)]
pub enum Typed {
    /// Something else is in a field now.
    Done {
        /// Which one it is.
        id: SharedString,
        /// What is in it.
        words: SharedString,
    },
    /// So much more than it was.
    Step {
        /// Which one it is.
        id: SharedString,
        /// How much more.
        by: f64,
    },
    /// On to another field.
    Next {
        /// Which one it is.
        id: SharedString,
    },
    /// Nobody types any more, and the keyboard has to go somewhere.
    Over {
        /// Whether what was typed counts.
        is_taken: bool,
    },
}

struct Typing {
    start: Start,
    /// What fits what is typed.
    offers: Vec<Offer>,
    /// The one that is taken with ⏎.
    at: Option<usize>,
}

/// Types in the fields of a panel, one at a time.
pub struct Typist {
    line: Entity<InputState>,
    lines: Entity<TextareaState>,
    now: Option<Typing>,
    /// The fields there are, in the order of the tab key.
    order: Vec<SharedString>,
    scroll: UniformListScrollHandle,
    /// Where the offers are.
    list: Spot,
    _watches: [Subscription; 2],
}

impl EventEmitter<Typed> for Typist {}

impl std::fmt::Debug for Typist {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Typist")
            .field("in", &self.id())
            .finish_non_exhaustive()
    }
}

impl Typist {
    /// One that isn't typing yet.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let line = cx.new(|cx| InputState::new(window, cx));
        let lines = cx.new(|cx| TextareaState::new(window, cx).auto_grow(2, 12));
        let watches = [
            cx.subscribe_in(&line, window, |typist, _, event, window, cx| {
                typist.hear(event, false, window, cx);
            }),
            cx.subscribe_in(&lines, window, |typist, _, event, window, cx| {
                typist.hear(event, true, window, cx);
            }),
        ];
        Self {
            line,
            lines,
            now: None,
            order: Vec::new(),
            scroll: UniformListScrollHandle::new(),
            list: Spot::default(),
            _watches: watches,
        }
    }

    /// The field that is typed in.
    #[must_use]
    pub fn id(&self) -> Option<&SharedString> {
        self.now.as_ref().map(|now| &now.start.id)
    }

    /// Whether this field is typed in.
    #[must_use]
    pub fn is_in(&self, id: &str) -> bool {
        self.id().is_some_and(|own| own == id)
    }

    /// Says which fields there are, in the order of the tab key.
    pub fn set_order(&mut self, order: Vec<SharedString>) {
        self.order = order;
    }

    /// Starts to type in a field. What was typed in another is done.
    pub fn begin(&mut self, start: Start, window: &mut Window, cx: &mut Context<Self>) {
        self.finish(window, cx);
        self.put(&start, window, cx);
        let offers = match &start.offers {
            Some(own) if start.is_listed => own(""),
            _ => Vec::new(),
        };
        let at = offers.iter().position(|own| is_same(own, &start.words));
        if let Some(at) = at {
            self.show_offer(at);
        }
        self.now = Some(Typing { start, offers, at });
        cx.notify();
    }

    fn put(&self, start: &Start, window: &mut Window, cx: &mut Context<Self>) {
        let (words, hint) = (start.words.clone(), start.hint.clone());
        if start.is_long {
            self.lines.update(cx, |lines, cx| {
                lines.set_placeholder(hint, window, cx);
                lines.set_value(words, window, cx);
                lines.select_all(window, cx);
                lines.focus(window, cx);
            });
        } else {
            self.line.update(cx, |line, cx| {
                line.set_placeholder(hint, window, cx);
                line.set_value(words, window, cx);
                line.select_all(window, cx);
                line.focus(window, cx);
            });
        }
    }

    /// Puts something else in the field, as if nobody had typed.
    pub fn rewrite(&mut self, words: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut now) = self.now.take() else {
            return;
        };
        now.start.words = words;
        now.offers.clear();
        now.at = None;
        self.put(&now.start, window, cx);
        self.now = Some(now);
        cx.notify();
    }

    /// What is typed so far. Nothing when nobody types.
    #[must_use]
    pub fn typed(&self, cx: &App) -> SharedString {
        let is_long = self.now.as_ref().map(|now| now.start.is_long);
        is_long.map_or_default(|is_long| self.words(is_long, cx))
    }

    /// Stops, whatever was typed.
    pub fn drop_it(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.now = None;
        cx.notify();
    }

    fn words(&self, is_long: bool, cx: &App) -> SharedString {
        if is_long {
            self.lines.read(cx).value()
        } else {
            self.line.read(cx).value()
        }
    }

    fn hear(
        &mut self,
        event: &InputEvent,
        is_long: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_it = |now: &Typing| now.start.is_long == is_long;
        if !self.now.as_ref().is_some_and(is_it) {
            return;
        }
        match event {
            InputEvent::Change => self.look_for_offers(cx),
            InputEvent::Blur => self.finish(window, cx),
            InputEvent::PressEnter { .. } | InputEvent::Focus => {}
        }
    }

    /// Something was typed.
    fn look_for_offers(&mut self, cx: &mut Context<Self>) {
        let Some(is_long) = self.now.as_ref().map(|now| now.start.is_long) else {
            return;
        };
        let words = self.words(is_long, cx);
        let Some(now) = &mut self.now else { return };
        if words == now.start.words {
            return;
        }
        let Some(offers) = &now.start.offers else {
            // Others may want to know.
            cx.notify();
            return;
        };
        now.offers = offers(&words);
        let small = words.trim_start_matches('$').to_lowercase();
        let is_meant =
            |offer: &Offer| !words.is_empty() && offer.title.to_lowercase().starts_with(&small);
        now.at = now.offers.first().is_some_and(is_meant).then_some(0);
        self.show_offer(0);
        cx.notify();
    }

    fn show_offer(&self, at: usize) {
        self.scroll
            .scroll_to_item(at, gpui_kit::ScrollStrategy::Nearest);
    }

    /// Whoever typed is done. Says what is in the field now, if that is
    /// something else.
    pub fn finish(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Some((id, words)) = self.stop(cx) {
            cx.emit(Typed::Done { id, words });
        }
    }

    /// The same for who can't wait to hear it: gives the field and what is in
    /// it, if that is something else.
    #[must_use]
    pub fn stop(&mut self, cx: &mut Context<Self>) -> Option<(SharedString, SharedString)> {
        let now = self.now.take()?;
        let words = self.words(now.start.is_long, cx);
        cx.notify();
        (words != now.start.words).then_some((now.start.id, words))
    }

    /// Whether a place in the window is on what is offered.
    #[must_use]
    pub fn is_offered_at(&self, at: Point<Pixels>) -> bool {
        let has_offers = self.now.as_ref().is_some_and(|now| !now.offers.is_empty());
        has_offers && self.list.bounds().contains(&at)
    }

    fn take(&mut self, _: &Take, window: &mut Window, cx: &mut Context<Self>) {
        self.take_offer(window, cx);
        self.finish(window, cx);
        cx.emit(Typed::Over { is_taken: true });
    }

    /// What is chosen is what is typed.
    fn take_offer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(now) = self.now.take() else { return };
        let taken = now.at.and_then(|at| now.offers.get(at));
        match taken {
            Some(offer) if !is_same(offer, &now.start.words) => {
                let (id, words) = (now.start.id, offer.words.to_string().into());
                cx.emit(Typed::Done { id, words });
            }
            Some(_) => {}
            None => {
                self.now = Some(now);
                self.finish(window, cx);
            }
        }
        cx.notify();
    }

    fn leave(&mut self, _: &Leave, _: &mut Window, cx: &mut Context<Self>) {
        let has_offers = self.now.as_ref().is_some_and(|now| !now.offers.is_empty());
        if has_offers && let Some(now) = &mut self.now {
            // The first time, only what is offered goes.
            now.offers.clear();
            now.at = None;
        } else {
            self.now = None;
            cx.emit(Typed::Over { is_taken: false });
        }
        cx.notify();
    }

    fn go(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.id().cloned() else { return };
        self.take_offer(window, cx);
        let count = self.order.len();
        let Some(at) = self.order.iter().position(|own| *own == id) else {
            cx.emit(Typed::Over { is_taken: true });
            return;
        };
        let next = (at + count).saturating_add_signed(by) % count;
        let id = self.order[next].clone();
        cx.emit(Typed::Next { id });
    }

    fn step(&mut self, by: f64, window: &mut Window, cx: &mut Context<Self>) {
        let words = self.words(false, cx);
        let Some(now) = &mut self.now else { return };
        if !now.offers.is_empty() {
            let last = now.offers.len() - 1;
            let at = match now.at {
                None if by < 0.0 => 0,
                None => last,
                Some(at) if by < 0.0 => (at + 1).min(last),
                Some(at) => at.saturating_sub(1),
            };
            now.at = Some(at);
            self.show_offer(at);
            cx.notify();
            return;
        }
        if let Some(step) = now.start.step {
            // What was typed counts first.
            let id = now.start.id.clone();
            if words != now.start.words {
                now.start.words = words.clone();
                let id = id.clone();
                cx.emit(Typed::Done { id, words });
            }
            cx.emit(Typed::Step { id, by: by * step });
        } else if by < 0.0
            && let Some(offers) = &now.start.offers
        {
            now.offers = offers("");
            now.at = (!now.offers.is_empty()).then_some(0);
            cx.notify();
        }
        let _ = window;
    }

    /// The editor, while this field is typed in.
    pub fn editor(&self, id: &str, label: &SharedString, cx: &mut App) -> Option<AnyElement> {
        let now = self.now.as_ref().filter(|now| now.start.id == id)?;
        let look = Look::of(cx);
        let own = div()
            .flex_1()
            .min_w_0()
            .relative()
            .text_color(look.text)
            // A press in it is for the text, and not for what it is in.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        let own = if now.start.is_long {
            // It has a little space of its own at the sides.
            own.key_context("Lines").mx(px(-4.0)).child(
                Textarea::new(&self.lines)
                    .appearance(false)
                    .bordered(false)
                    .aria_label(label.clone())
                    .with_size(Size::XSmall)
                    .text_size(px(SIZE)),
            )
        } else {
            own.key_context("Field").child(
                Input::new(&self.line)
                    .appearance(false)
                    .bordered(false)
                    .focus_bordered(false)
                    .aria_label(label.clone())
                    .h(px(FIELD - 4.0))
                    .p_0()
                    // As large as the words it stands in for.
                    .text_size(px(SIZE)),
            )
        };
        Some(own.into_any_element())
    }

    /// What there is to choose from, under the field it is about.
    fn draw_offers(&self, typist: &Entity<Self>, cx: &mut App) -> Option<AnyElement> {
        let now = self.now.as_ref().filter(|now| !now.offers.is_empty())?;
        let look = Look::of(cx);
        let count = now.offers.len();
        let typist = typist.clone();
        #[expect(clippy::cast_precision_loss, reason = "there are a few of them")]
        let tall = count.min(SEEN) as f32 * TALL;
        let list = uniform_list("offers", count, move |range, window, cx| {
            let own = typist.clone();
            let (offers, at) = {
                let now = own.read(cx).now.as_ref();
                let offers = now.map_or_default(|now| {
                    let seen = now.offers.get(range.clone());
                    seen.unwrap_or_default().to_vec()
                });
                (offers, now.and_then(|now| now.at))
            };
            let _ = window;
            range
                .zip(offers)
                .map(|(ix, offer)| draw_offer(ix, &offer, at == Some(ix), &own, cx))
                .collect::<Vec<_>>()
        })
        .track_scroll(&self.scroll)
        .h(px(tall));
        let floating = div()
            .occlude()
            .min_w(px(220.0))
            .p(px(4.0))
            .rounded(px(8.0))
            .bg(look.panel)
            .border_1()
            .border_color(look.line)
            .shadow_lg()
            .child(self.list.mark())
            .child(list);
        Some(
            deferred(
                anchored()
                    .offset(point(px(0.0), px(4.0)))
                    .snap_to_window_with_margin(px(8.0))
                    .child(floating),
            )
            .with_priority(100)
            .into_any_element(),
        )
    }
}

/// Whether an offer is what a field has in it already.
fn is_same(offer: &Offer, words: &str) -> bool {
    offer.words.eq_ignore_ascii_case(words)
}

/// What goes under a field: what there is to choose from while it is typed in.
pub fn offers(typist: &Entity<Typist>, id: &str, cx: &mut App) -> Option<AnyElement> {
    if !typist.read(cx).is_in(id) {
        return None;
    }
    let own = typist.clone();
    // It is lent out for as long as it draws.
    typist.update(cx, |typist, cx| typist.draw_offers(&own, cx))
}

/// The editor for a field, with its keys, while it is typed in.
pub fn editor(
    typist: &Entity<Typist>,
    id: &str,
    label: &SharedString,
    cx: &mut App,
) -> Option<AnyElement> {
    let inner = typist.update(cx, |typist, cx| typist.editor(id, label, cx))?;
    let on = |typist: &Entity<Typist>| typist.clone();
    let (next, before, up, down) = (on(typist), on(typist), on(typist), on(typist));
    let (far_up, far_down, take, leave) = (on(typist), on(typist), on(typist), on(typist));
    let own = div()
        .flex()
        .flex_1()
        .min_w_0()
        .on_action(move |_: &Next, window, cx| {
            next.update(cx, |own, cx| own.go(1, window, cx));
        })
        .on_action(move |_: &Before, window, cx| {
            before.update(cx, |own, cx| own.go(-1, window, cx));
        })
        .on_action(move |_: &Up, window, cx| {
            up.update(cx, |own, cx| own.step(1.0, window, cx));
        })
        .on_action(move |_: &Down, window, cx| {
            down.update(cx, |own, cx| own.step(-1.0, window, cx));
        })
        .on_action(move |_: &FarUp, window, cx| {
            far_up.update(cx, |own, cx| own.step(10.0, window, cx));
        })
        .on_action(move |_: &FarDown, window, cx| {
            far_down.update(cx, |own, cx| own.step(-10.0, window, cx));
        })
        .on_action(move |action: &Take, window, cx| {
            take.update(cx, |own, cx| own.take(action, window, cx));
        })
        .on_action(move |action: &Leave, window, cx| {
            leave.update(cx, |own, cx| own.leave(action, window, cx));
        })
        .child(inner);
    Some(own.into_any_element())
}

fn draw_offer(
    ix: usize,
    offer: &Offer,
    is_at: bool,
    typist: &Entity<Typist>,
    cx: &mut App,
) -> AnyElement {
    let look = Look::of(cx);
    let title: SharedString = offer.title.to_string().into();
    let note: SharedString = offer.note.to_string().into();
    let own = typist.clone();
    let square = offer.swatch.as_ref().map(|own| swatch(&own.0, 14.0, cx));
    known(("offer", ix))
        .role(gpui_kit::Role::ListBoxOption)
        .aria_label(title.clone())
        .aria_selected(is_at)
        .flex()
        .items_center()
        .gap(px(8.0))
        .h(px(TALL))
        .px(px(8.0))
        .rounded(px(5.0))
        .whitespace_nowrap()
        .when(is_at, |own| own.bg(look.row))
        .when(!is_at, |own| own.hover(move |own| own.bg(look.raise)))
        .children(square)
        .child(div().flex_1().min_w_0().truncate().child(title))
        .child(
            div()
                .flex_none()
                .text_size(px(SMALL))
                .text_color(look.faint)
                .child(note),
        )
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            // The field keeps the keyboard until this is taken.
            window.prevent_default();
            cx.stop_propagation();
            own.update(cx, |typist, cx| {
                if let Some(now) = &mut typist.now {
                    now.at = Some(ix);
                }
                typist.take(&Take, window, cx);
            });
        })
        .into_any_element()
}

#[cfg(test)]
#[path = "typist_tests.rs"]
mod tests;
