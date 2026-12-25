//
//  Zoba
//  press.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What the mouse does on the canvas.

use gpui_kit::{
    App, Bounds, CursorStyle, DispatchPhase, Entity, Hitbox, HitboxBehavior, IntoElement,
    Modifiers, ModifiersChangedEvent, MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent,
    MouseUpEvent, PinchEvent, Pixels, Point, ScrollEvent, Styled as _, Window, canvas, px,
};
use zoba_hand::{Button, Cursor, Keys, Press};

use crate::canvas::CanvasView;

/// How far a line of a mouse wheel goes, in points.
const LINE: f32 = 20.0;
/// How much closer a point of scrolling with ⌘ goes.
const CLOSER: f64 = 0.0055;

/// The keys that change what others do.
pub(super) fn keys(modifiers: Modifiers, has_space: bool) -> Keys {
    Keys {
        shift: modifiers.shift,
        alt: modifiers.alt,
        command: modifiers.platform || cfg!(not(target_os = "macos")) && modifiers.control,
        control: modifiers.control,
        space: has_space,
    }
}

/// What the Mac's pointer looks like for one of the hand's. It has none for
/// turning, so that one is drawn on the canvas and this one hidden.
pub(super) fn style(cursor: Cursor) -> CursorStyle {
    match cursor {
        Cursor::Arrow | Cursor::Turn(_) => CursorStyle::Arrow,
        Cursor::Open => CursorStyle::OpenHand,
        Cursor::Closed => CursorStyle::ClosedHand,
        Cursor::Finger => CursorStyle::PointingHand,
        Cursor::Cross => CursorStyle::Crosshair,
        Cursor::Words => CursorStyle::IBeam,
        Cursor::Copy => CursorStyle::DragCopy,
        Cursor::Size(angle) => match angle.rem_euclid(180.0) {
            angle if !(22.5..157.5).contains(&angle) => CursorStyle::ResizeLeftRight,
            angle if angle < 67.5 => CursorStyle::ResizeUpLeftDownRight,
            angle if angle < 112.5 => CursorStyle::ResizeUpDown,
            _ => CursorStyle::ResizeUpRightDownLeft,
        },
    }
}

/// Where a point of the window is on the canvas.
fn on_canvas(at: Point<Pixels>, bounds: Bounds<Pixels>) -> (f64, f64) {
    let at = at - bounds.origin;
    (f64::from(at.x), f64::from(at.y))
}

/// A pane over the canvas that hears what the mouse does there.
pub(super) fn pane(view: Entity<CanvasView>) -> impl IntoElement {
    let own = view.clone();
    canvas(
        move |bounds, window, cx| {
            own.update(cx, |own, cx| own.lie(bounds, window, cx));
            window.insert_hitbox(bounds, HitboxBehavior::BlockMouse)
        },
        move |bounds, hitbox, window, cx| hear(&view, bounds, &hitbox, window, cx),
    )
    .absolute()
    .inset_0()
    .size_full()
}

/// Listens to the mouse for as long as this frame is shown.
fn hear(
    view: &Entity<CanvasView>,
    bounds: Bounds<Pixels>,
    hitbox: &Hitbox,
    window: &mut Window,
    cx: &mut App,
) {
    window.set_cursor_style(style(view.read(cx).cursor()), hitbox);
    let (own, over) = (view.clone(), hitbox.clone());
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble || !over.is_hovered(window) {
            return;
        }
        let button = match event.button {
            MouseButton::Left => Button::Left,
            MouseButton::Right => Button::Right,
            MouseButton::Middle => Button::Middle,
            MouseButton::Navigate(_) => return,
        };
        // What is dragged goes on beyond the canvas.
        window.capture_pointer(over.id);
        own.update(cx, |own, cx| {
            let press = Press {
                at: on_canvas(event.position, bounds),
                button,
                clicks: event.click_count,
                keys: own.keys(event.modifiers),
            };
            own.press(press, event.position, window, cx);
        });
        cx.stop_propagation();
    });
    let (own, over) = (view.clone(), hitbox.clone());
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble {
            return;
        }
        let at = on_canvas(event.position, bounds);
        let is_over = over.is_hovered(window);
        own.update(cx, |own, cx| {
            let keys = own.keys(event.modifiers);
            own.moved(at, keys, event.pressed_button.is_some(), is_over, cx);
        });
    });
    let own = view.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if phase == DispatchPhase::Bubble {
            let at = on_canvas(event.position, bounds);
            own.update(cx, |own, cx| {
                let keys = own.keys(event.modifiers);
                own.release(at, keys, cx);
            });
        }
    });
    let own = view.clone();
    window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
        if phase == DispatchPhase::Bubble {
            own.update(cx, CanvasView::left);
        }
    });
    let (own, over) = (view.clone(), hitbox.clone());
    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble || !over.should_handle_scroll(window) {
            return;
        }
        let by = event.delta.pixel_delta(px(LINE));
        let by = (f64::from(by.x), f64::from(by.y));
        let at = on_canvas(event.position, bounds);
        own.update(cx, |own, cx| {
            if event.modifiers.platform || event.modifiers.control {
                own.zoom((by.1 * CLOSER).exp(), at, cx);
            } else {
                own.scroll((-by.0, -by.1), cx);
            }
        });
        cx.stop_propagation();
    });
    let (own, over) = (view.clone(), hitbox.clone());
    window.on_mouse_event(move |event: &PinchEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble && over.is_hovered(window) {
            let at = on_canvas(event.position, bounds);
            let by = 1.0 + f64::from(event.delta);
            own.update(cx, |own, cx| own.zoom(by, at, cx));
            cx.stop_propagation();
        }
    });
    let own = view.clone();
    window.on_modifiers_changed(move |event: &ModifiersChangedEvent, _, cx| {
        own.update(cx, |own, cx| {
            let keys = own.keys(event.modifiers);
            own.keys_changed(keys, cx);
        });
    });
}

#[cfg(test)]
#[path = "press_tests.rs"]
mod tests;
