//
//  Zoba
//  lib.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The Zoba window: GPUI panels around a canvas that Skia draws.

pub mod app;
pub mod assets;
pub mod board;
pub mod canvas;
pub mod cells;
pub mod connect;
pub mod covers;
pub mod exporter;
pub mod history;
pub mod home;
pub mod importer;
pub mod inspector;
pub mod keys;
pub mod left;
pub mod look;
pub mod menus;
pub mod paintbox;
pub mod palette;
pub mod pick;
pub mod picture;
mod sampler;
pub mod settings;
#[cfg(test)]
mod shots;
#[cfg(test)]
mod testing;
pub mod thread;
pub mod ui;
pub mod updates;
pub mod variables;
pub mod window;
