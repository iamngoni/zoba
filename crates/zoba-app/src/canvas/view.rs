//
//  Zoba
//  view.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The canvas in the window. It shows one board at a time, and tells its hand
//! what the mouse and the keyboard do.

use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, KeyDownEvent, KeyUpEvent, Modifiers, ParentElement as _,
    Pixels, Point, Render, Styled as _, Subscription, Task, Window, div,
    prelude::FluentBuilder as _,
};
use serde_json::json;
use zoba_draw::Stock;
use zoba_file::{Color, JsonMap};
use zoba_hand::{Act, Button, Cursor, Hand, Keys, Press};

use crate::{
    board::{Board, Frame},
    canvas::{
        Easel, Sheet, press,
        surface::{Hidden, Viewport},
        write::typed,
    },
    look::{Look, Wearing, paint},
};

/// How long the caret can be seen, and then can't.
const BLINK: Duration = Duration::from_millis(530);

/// How soon a second digit has to follow for both to be one number.
const DIGITS: Duration = Duration::from_millis(700);

/// Something the canvas wants the window to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    /// Show what can be done with what is selected, at a point of the window.
    Menu(Point<Pixels>),
    /// Something was pressed, so whatever floats over the canvas can go.
    Pressed,
}

/// What the window itself shows of the canvas. When it is the same, only the
/// canvas has to be drawn again.
#[derive(Clone, Debug, Default, PartialEq)]
struct Worn {
    cursor: Cursor,
    hint: Option<&'static str>,
    ground: Option<Color>,
    is_typing: bool,
}

/// The canvas.
pub struct CanvasView {
    board: Option<Entity<Board>>,
    watch: Option<Subscription>,
    sheet: Sheet,
    easel: Easel,
    focus: FocusHandle,
    /// Where it is in the window.
    bounds: Bounds<Pixels>,
    scale: f32,
    /// Whether the space bar is held down.
    has_space: bool,
    worn: Worn,
    /// Which turn of the board is on the canvas.
    turn: u64,
    /// The digit that was typed last, and when.
    digit: Option<(u8, Instant)>,
    /// The system's own pointer, while it is hidden.
    hidden: Option<Hidden>,
    /// Whether the caret can be seen now, and what makes it blink.
    caret: (bool, Option<Task<()>>),
    /// Whether the window is the one that is used, so shaders move.
    is_active: bool,
    /// Takes the player's bar away. The bar is there for as long as this is.
    pub(super) bar: Option<Task<()>>,
    /// Draws the next moment of what moves by itself while a page is played.
    pub(super) moving: Option<Task<()>>,
}

impl EventEmitter<Wish> for CanvasView {}

impl std::fmt::Debug for CanvasView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CanvasView")
            .field("easel", &self.easel)
            .field("bounds", &self.bounds)
            .finish_non_exhaustive()
    }
}

impl Focusable for CanvasView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl CanvasView {
    /// A canvas that is drawn on the screen. Where there is none, it is a
    /// picture.
    pub fn new(stock: &Stock, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let sheet = Sheet::default();
        let easel = Easel::live(stock, sheet.clone(), window, cx)
            .unwrap_or_else(|_| Easel::still(stock, sheet.clone()));
        Self::on(easel, sheet, window, cx)
    }

    /// A canvas on this easel.
    pub fn on(easel: Easel, sheet: Sheet, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_window_activation(window, |view, window, cx| {
            view.is_active = window.is_window_active();
            view.refresh(cx);
        })
        .detach();
        cx.observe_global::<Wearing>(Self::refresh).detach();
        Self {
            board: None,
            watch: None,
            sheet,
            easel,
            focus: cx.focus_handle(),
            bounds: Bounds::default(),
            scale: window.scale_factor(),
            has_space: false,
            worn: Worn::default(),
            turn: 0,
            digit: None,
            hidden: None,
            caret: (true, None),
            is_active: window.is_window_active(),
            bar: None,
            moving: None,
        }
    }

    /// The board it shows.
    #[must_use]
    pub const fn board(&self) -> Option<&Entity<Board>> {
        self.board.as_ref()
    }

    /// Where it is in the window.
    #[must_use]
    pub const fn bounds(&self) -> Bounds<Pixels> {
        self.bounds
    }

    /// What the pointer looks like over it.
    pub(super) const fn cursor(&self) -> Cursor {
        self.worn.cursor
    }

    /// Shows another board, or none.
    pub fn show(&mut self, board: Option<Entity<Board>>, cx: &mut Context<Self>) {
        self.watch = board.as_ref().map(|board| {
            cx.observe(board, |view, board, cx| {
                if board.read(cx).turn() != view.turn {
                    view.refresh(cx);
                }
            })
        });
        self.board = board;
        self.sheet.lock().scene = None;
        self.fit(cx);
        self.refresh(cx);
        cx.notify();
    }

    /// Tells the hand how big the canvas is.
    fn fit(&mut self, cx: &mut Context<Self>) {
        let size = self.bounds.size;
        let size = (f64::from(size.width), f64::from(size.height));
        if let (Some(board), true) = (&self.board, size.0 > 0.0) {
            board.update(cx, |board, cx| board.resize(size, cx));
        }
    }

    /// The window says where the canvas is.
    pub(super) fn lie(
        &mut self,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let scale = window.scale_factor();
        if self.bounds == bounds && (self.scale - scale).abs() < f32::EPSILON {
            return;
        }
        self.bounds = bounds;
        self.scale = scale;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a canvas is a few thousand pixels wide, and never less than none"
        )]
        let pixels = |points: Pixels| (f32::from(points) * scale).round().max(0.0) as u32;
        self.easel.resize(Viewport {
            width: pixels(bounds.size.width),
            height: pixels(bounds.size.height),
            scale,
        });
        self.fit(cx);
        self.refresh(cx);
    }

    /// Puts what the board shows on the canvas.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let look = Look::of(cx);
        let mut shown = self.sheet.lock().clone();
        let mut worn = Worn::default();
        if let Some(board) = self.board.clone() {
            let frame = Frame {
                scale: f64::from(self.scale),
                caret: self.caret.0,
                plays: self.is_active,
            };
            board.update(cx, |board, _| {
                board.paint(&mut shown, look.inks(), look.canvas, frame);
                self.turn = board.turn();
                if let Some(play) = board.playing() {
                    if shown.pointer.is_some_and(|at| play.can_click(at)) {
                        worn.cursor = Cursor::Finger;
                    }
                    return;
                }
                let hand = board.hand();
                worn.cursor = hand.cursor();
                worn.hint = hint(hand);
                worn.is_typing = hand.is_typing();
            });
        } else {
            (shown.scene, shown.marks) = (None, None);
        }
        shown.turn = match worn.cursor {
            Cursor::Turn(degrees) => Some(degrees),
            _ => None,
        };
        let is_drawn =
            Hidden::WORKS && shown.turn.is_some() && matches!(self.easel, Easel::Live { .. });
        if is_drawn != self.hidden.is_some() {
            self.hidden = is_drawn.then(Hidden::hide);
        }
        worn.ground = shown.scene.as_ref().map(|own| own.ground);
        *self.sheet.lock() = shown;
        if worn.ground != self.worn.ground {
            self.easel
                .set_ground(worn.ground.unwrap_or(look.canvas), cx);
        }
        self.easel.redraw();
        self.blink(cx);
        self.move_on(cx);
        if worn != self.worn || matches!(self.easel, Easel::Still { .. }) {
            self.worn = worn;
            cx.notify();
        }
    }

    /// Does something with the hand. While a page is played, the hand rests.
    pub(super) fn work<R>(
        &mut self,
        cx: &mut Context<Self>,
        work: impl FnOnce(&mut Hand) -> R,
    ) -> Option<R> {
        let board = self.board.clone()?;
        let can_work = board.read(cx).is_ready() && board.read(cx).playing().is_none();
        let result = can_work.then(|| board.update(cx, |board, cx| board.with(cx, work)));
        self.refresh(cx);
        result
    }

    /// The caret can be seen right after something was typed, and blinks from
    /// then on.
    pub(super) fn stay_seen(&mut self) {
        self.caret = (true, None);
    }

    fn blink(&mut self, cx: &mut Context<Self>) {
        let hand = self.board.as_ref().map(|board| board.read(cx).hand());
        if !hand.is_some_and(Hand::is_typing) {
            self.caret = (true, None);
            return;
        }
        if self.caret.1.is_some() {
            return;
        }
        self.caret.1 = Some(cx.spawn(async move |view, cx| {
            cx.background_executor().timer(BLINK).await;
            let done = view.update(cx, |view, cx| {
                view.caret = (!view.caret.0, None);
                view.refresh(cx);
            });
            // The window may be gone by now.
            done.ok();
        }));
    }

    /// The keys that are held down.
    pub(super) fn keys(&self, modifiers: Modifiers) -> Keys {
        press::keys(modifiers, self.has_space)
    }

    /// A button of the mouse goes down.
    pub(super) fn press(
        &mut self,
        press: Press,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus.focus(window, cx);
        if self.is_playing(cx) {
            if press.button == Button::Left {
                self.play_on(cx, |play| {
                    play.click(press.at);
                });
            }
            return;
        }
        self.stay_seen();
        cx.emit(Wish::Pressed);
        self.sheet.lock().pointer = Some(press.at);
        self.work(cx, |hand| {
            hand.press(press);
        });
        if press.button == Button::Right {
            self.work(cx, |hand| hand.release(press.at, press.keys));
            cx.emit(Wish::Menu(at));
        }
    }

    /// The pointer moves, wherever in the window it is.
    pub(super) fn moved(
        &mut self,
        at: (f64, f64),
        keys: Keys,
        is_down: bool,
        is_over: bool,
        cx: &mut Context<Self>,
    ) {
        if self.is_playing(cx) {
            // It also hears of a pointer that rests, whenever it is drawn.
            if self.sheet.lock().pointer.replace(at) != Some(at) {
                self.show_bar(cx);
                // What is under it may be something to click.
                self.refresh(cx);
            }
            return;
        }
        let Some(board) = &self.board else { return };
        let hand = board.read(cx).hand();
        if hand.is_busy() && is_down {
            self.sheet.lock().pointer = Some(at);
            self.work(cx, |hand| hand.drag(at, keys));
        } else if hand.is_busy() {
            // The button came up where nobody heard it.
            self.work(cx, |hand| hand.release(at, keys));
        } else if is_over && !is_down {
            self.sheet.lock().pointer = Some(at);
            self.work(cx, |hand| hand.point(at, keys));
        } else if !is_over {
            self.left(cx);
        }
    }

    /// A button comes up.
    pub(super) fn release(&mut self, at: (f64, f64), keys: Keys, cx: &mut Context<Self>) {
        let is_busy = |board: &Entity<Board>| board.read(cx).hand().is_busy();
        if self.board.as_ref().is_some_and(is_busy) {
            self.work(cx, |hand| hand.release(at, keys));
        }
    }

    /// The pointer isn't over the canvas any more.
    pub(super) fn left(&mut self, cx: &mut Context<Self>) {
        let was = self.sheet.lock().pointer.take();
        let is_busy = |board: &Entity<Board>| board.read(cx).hand().is_busy();
        if was.is_some() && !self.board.as_ref().is_some_and(is_busy) {
            self.work(cx, Hand::leave);
        }
    }

    /// Goes closer or farther.
    pub(super) fn zoom(&mut self, by: f64, about: (f64, f64), cx: &mut Context<Self>) {
        self.work(cx, |hand| hand.zoom(by, about));
    }

    /// Moves the page.
    pub(super) fn scroll(&mut self, by: (f64, f64), cx: &mut Context<Self>) {
        self.play_on(cx, |play| play.scroll(by.1));
        self.work(cx, |hand| hand.scroll(by));
    }

    /// ⇧, ⌥, ⌘, ⌃ or the space bar went down or came up. What is dragged may
    /// go another way now.
    pub(super) fn keys_changed(&mut self, keys: Keys, cx: &mut Context<Self>) {
        let Some(at) = self.sheet.lock().pointer else {
            return;
        };
        self.work(cx, |hand| {
            if hand.is_busy() {
                hand.drag(at, keys);
            } else {
                hand.point(at, keys);
            }
        });
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.is_playing(cx) {
            // Its keys are shortcuts, and no other key does anything.
            return;
        }
        let Some(board) = &self.board else { return };
        let is_typing = board.read(cx).hand().is_typing();
        let key = &event.keystroke;
        if !is_typing && key.key == "space" {
            if !self.has_space {
                self.has_space = true;
                self.keys_changed(self.keys(key.modifiers), cx);
            }
            cx.stop_propagation();
        } else if is_typing && let Some(typed) = typed(key) {
            self.stay_seen();
            self.work(cx, |hand| typed.done_by(hand));
            cx.stop_propagation();
        } else if key.key == "escape" && !key.modifiers.modified() {
            self.work(cx, Hand::escape);
            cx.stop_propagation();
        } else if !is_typing && self.press_key(event, cx) {
            cx.stop_propagation();
        }
    }

    /// Keys that move or resize what is selected, or say how solid it is.
    fn press_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let Keys {
            shift,
            command,
            control,
            alt,
            ..
        } = self.keys(event.keystroke.modifiers);
        // Elsewhere ⌃ is what ⌘ is on a Mac.
        if (cfg!(target_os = "macos") && control) || alt {
            return false;
        }
        if !command
            && !shift
            && let Ok(digit) = event.keystroke.key.parse::<u8>()
            && digit < 10
        {
            return self.press_digit(digit, cx);
        }
        let far = if shift { 10.0 } else { 1.0 };
        let by = match event.keystroke.key.as_str() {
            "left" => (-far, 0.0),
            "right" => (far, 0.0),
            "up" => (0.0, -far),
            "down" => (0.0, far),
            _ => return false,
        };
        self.work(cx, |hand| {
            if command {
                hand.grow(by);
            } else {
                hand.nudge(by);
            }
        });
        true
    }

    /// Five is half, two digits in a row are that many hundredths, and nought
    /// is all of it.
    fn press_digit(&mut self, digit: u8, cx: &mut Context<Self>) -> bool {
        let Some(board) = &self.board else {
            return false;
        };
        if board.read(cx).hand().picked().is_empty() {
            return false;
        }
        let now = Instant::now();
        let first = self.digit.take().filter(|(_, at)| now - *at < DIGITS);
        let share = if let Some((first, _)) = first {
            first * 10 + digit
        } else {
            self.digit = Some((digit, now));
            if digit == 0 { 100 } else { digit * 10 }
        };
        let solid = json!(f64::from(share) / 100.0);
        self.work(cx, |hand| {
            let keys = JsonMap::from_iter([("opacity".to_owned(), solid)]);
            hand.set("the opacity", &keys);
        });
        true
    }

    fn key_up(&mut self, event: &KeyUpEvent, cx: &mut Context<Self>) {
        if event.keystroke.key == "space" && self.has_space {
            self.has_space = false;
            self.keys_changed(self.keys(event.keystroke.modifiers), cx);
        }
    }

    /// Whether letters are letters now, and not shortcuts.
    #[must_use]
    pub const fn is_typing(&self) -> bool {
        self.worn.is_typing
    }

    fn draw_hint(&self, cx: &App) -> Option<AnyElement> {
        let look = Look::of(cx);
        let words = self.worn.hint?;
        let hint = div()
            .absolute()
            .bottom_4()
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .px_3()
                    .py_1p5()
                    .rounded_lg()
                    .bg(look.panel)
                    .border_1()
                    .border_color(look.line)
                    .text_color(look.mute)
                    .child(words),
            );
        Some(hint.into_any_element())
    }

    /// Whether the canvas is under the window, so nothing may be painted where
    /// it is.
    #[must_use]
    pub fn is_under(&self, cx: &App) -> bool {
        self.easel.is_under(cx)
    }

    /// Does one of the things in the menus.
    pub fn act(&mut self, act: Act, cx: &mut Context<Self>) {
        self.stay_seen();
        self.work(cx, |hand| hand.act(act));
    }
}

impl Render for CanvasView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let context = if self.is_typing() {
            "Canvas Typing"
        } else {
            "Canvas"
        };
        div()
            .id("canvas")
            .key_context(context)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
            .on_key_up(cx.listener(|view, event, _, cx| view.key_up(event, cx)))
            .relative()
            .size_full()
            .overflow_hidden()
            .when(!self.is_under(cx), |own| {
                own.bg(paint(self.worn.ground.unwrap_or(look.canvas)))
            })
            .children(self.easel.element())
            .child(press::pane(cx.entity()))
            .child(super::write::ear(cx.entity()))
            .children(self.draw_hint(cx))
            .children(self.draw_bar(window, cx))
    }
}

/// A few words about how to get back to whole layers.
fn hint(hand: &Hand) -> Option<&'static str> {
    if hand.is_in_points() {
        Some("Changing points. ⏎ or Esc when you are done")
    } else if hand.coat().is_some() {
        Some("Changing paint. Esc when you are done")
    } else {
        None
    }
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
