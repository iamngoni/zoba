//
//  Zoba
//  lib.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What Zoba asks of Linux itself, for the crates that have a window and those
//! that start one. On other systems it is empty.

#![cfg(target_os = "linux")]

mod image;
mod screen;

pub use image::own_image;
pub use screen::{Named, NoScreen, Screen};
