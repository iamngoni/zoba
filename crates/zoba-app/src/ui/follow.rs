//
//  Zoba
//  follow.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Following the pointer while a button is held, wherever it goes.

use gpui_kit::{
    Context, DispatchPhase, Entity, IntoElement, Modifiers, MouseButton, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, Styled as _, Window, canvas, px,
};

/// What the pointer does while something is dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dragged {
    /// It is here now.
    To(Point<Pixels>, Modifiers),
    /// It let go.
    Done,
}

/// Tells a view where the pointer goes for as long as this is in the window.
/// Put it there when a button goes down, and leave it out once it is done.
pub fn follow<V: 'static>(
    view: &Entity<V>,
    hear: impl Fn(&mut V, Dragged, &mut Window, &mut Context<V>) + 'static,
) -> impl IntoElement {
    let view = view.downgrade();
    let paint = move |_, (), window: &mut Window, _: &mut gpui_kit::App| {
        let hear = std::rc::Rc::new(hear);
        let (own, tell) = (view.clone(), std::rc::Rc::clone(&hear));
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture {
                return;
            }
            let what = if event.pressed_button == Some(MouseButton::Left) {
                Dragged::To(event.position, event.modifiers)
            } else {
                // The button came up where nobody heard it.
                Dragged::Done
            };
            own.update(cx, |view, cx| tell(view, what, window, cx)).ok();
            cx.stop_propagation();
        });
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                view.update(cx, |view, cx| hear(view, Dragged::Done, window, cx))
                    .ok();
                cx.stop_propagation();
            }
        });
    };
    canvas(|_, _, _| (), paint).absolute().size(px(0.0))
}
