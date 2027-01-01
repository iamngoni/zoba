//
//  Zoba
//  lib.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Designs laid out, for the window and for agents alike.
//!
//! A [`Studio`] has the fonts, the pictures and the threads. [`Views`] follow
//! one design from version to version, and each [`View`] is one version of it.
//! From a view come pictures, where everything is, and what looks wrong.
#![cfg_attr(
    test,
    allow(
        clippy::needless_pass_by_value,
        reason = "tests write JSON where they use it"
    )
)]

mod affine;
mod arrange;
mod camera;
mod check;
mod flow;
mod ground;
mod hit;
mod laid;
mod links;
mod scale;
mod shot;
mod space;
mod stage;
mod steady;
mod studio;
mod view;

pub use affine::Affine;
pub use arrange::{Axis, LineUp, share, shifted};
pub use camera::Camera;
pub use check::{Edge, Finding, Line, Problem, Spot, Weight};
pub use flow::rows;
pub use laid::{Laid, Placed};
pub use links::{Link, turn};
pub use scale::stretch;
pub use shot::{Behind, NoPicture, Subject, Taken, Wish};
pub use space::{Room, Side};
pub use stage::{LivePages, Moment, Next, Scene, Stage, Work};
pub use studio::Studio;
pub use view::{View, Views};

#[cfg(test)]
mod testing;
