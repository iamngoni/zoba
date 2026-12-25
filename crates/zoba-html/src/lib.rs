//
//  Zoba
//  lib.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns web pages into layers.
//!
//! A browser has laid the page out. From where everything is, and from what
//! the styles say about why, come frames with layouts, texts in the fonts that
//! were really used, icons, shapes and pictures. Then Zoba lays them out
//! itself, and what doesn't come out as on the page is put right.

mod arrange;
mod error;
mod fonts;
mod make;
mod names;
mod order;
mod page;
mod piece;
mod read;
mod settle;
mod size;
mod style;
#[cfg(test)]
mod testing;
mod tree;
mod write;

pub use error::CantRead;
pub use page::{Layers, layers_in, layers_of};
