//
//  Zoba
//  lib.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The Zoba window: GPUI panels around a canvas that Skia draws.

pub mod assets;
pub mod board;
pub mod canvas;
pub mod cells;
pub mod inspector;
pub mod keys;
pub mod left;
pub mod look;
pub mod menus;
pub mod picture;
#[cfg(test)]
mod shots;
#[cfg(test)]
mod testing;
pub mod ui;
pub mod window;
