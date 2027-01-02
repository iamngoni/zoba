//
//  Zoba
//  lib.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Drawing and changing designs by hand.
//!
//! A [`Hand`] is told what the mouse and the keyboard do on the canvas. It
//! knows the tools, what is selected and what is being dragged, shows a
//! change while it is being made, and hands over the finished edit. It also
//! says what to draw over the design: outlines, handles and guides.
//!
//! It knows nothing of windows, so all of it can be tested without one.
#![cfg_attr(
    test,
    allow(
        clippy::needless_pass_by_value,
        clippy::cast_possible_truncation,
        clippy::float_cmp,
        reason = "tests write JSON where they use it, and numbers they know"
    )
)]

mod acts;
mod arrows;
mod coat;
mod comments;
mod crowd;
mod cursor;
mod drag;
mod easel;
mod event;
mod frame;
mod guiding;
mod hand;
mod landing;
mod names;
mod pick;
mod play;
mod points;
mod rich;
mod screens;
mod show;
mod snap;
mod spacing;
mod tool;
mod typing;

pub use acts::{Act, Copied, Menu, Spot};
pub use coat::{Coat, color_along, mixed, stops_mut, with_stop};
pub use comments::{Remark, YOU};
pub use crowd::Busy;
pub use cursor::Cursor;
pub use event::{Button, Keys, Press};
pub use frame::{Frame, Grip, Hold};
pub use hand::{Deed, Hand, Made};
pub use names::name_of;
pub use play::{Cast, Clicked, GROUND, Place, Play};
pub use screens::{Screen, with_screens};
pub use show::{Extras, Inks, Showing};
pub use tool::{Ready, Shape, Tool};
pub use typing::{Step, Writing};

#[cfg(test)]
mod testing;
