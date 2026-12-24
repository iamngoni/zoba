//
//  Zoba
//  lib.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What comes with Zoba to design with: guides for whoever designs, looks with
//! their colours and fonts, and ready-made shaders and scripts.
//!
//! All of it is text in the folders beside this one, so that it can be read
//! and changed without knowing Rust.

mod guides;
mod looks;
mod palette;
mod sheet;
mod shelf;
mod wear;

pub use guides::{Guide, Shelf as GuideShelf};
pub use looks::{Font, Look, Tone};
pub use shelf::{Given, Ready, Sort};
