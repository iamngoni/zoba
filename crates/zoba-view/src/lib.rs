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

mod affine;
mod arrange;
mod check;
mod hit;
mod laid;
mod shot;
mod space;
mod studio;
mod view;

pub use affine::Affine;
pub use arrange::{Axis, LineUp};
pub use check::{Edge, Finding, Line, Problem, Spot, Weight};
pub use laid::{Laid, Placed};
pub use shot::{Behind, NoPicture, Subject, Taken, Wish};
pub use space::{Room, Side};
pub use studio::Studio;
pub use view::{View, Views};

#[cfg(test)]
mod testing;
