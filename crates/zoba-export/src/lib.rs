//
//  Zoba
//  lib.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns designs into files for everything else: pictures, web pages, and
//! code that knows the design's variables.
//!
//! An [`Order`] says what somebody wants. Making the files and writing them
//! are two steps, so nothing is written when something can't be made.

mod files;
mod fonts;
mod kind;
mod names;
mod order;
mod page;
#[cfg(test)]
mod testing;
mod vars;

pub use files::{Made, NotWritten, weight, write};
pub use kind::Kind;
pub use order::{CantMake, Done, Order, To, layers_of, needed};
pub use page::styles;
