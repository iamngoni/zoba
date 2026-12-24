//
//  Zoba
//  lib.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Google's fonts, downloaded when a design asks for them.
//!
//! A [`Library`] knows the names of all of Google's families without asking
//! anybody. The first time a design uses one, its files are fetched in the
//! background and kept in a folder. From then on they are there at once, with
//! or without a network.

mod library;
mod list;
mod queue;
#[cfg(test)]
mod server;
mod site;

pub use library::Library;
pub use list::{Family, Kind, known};
pub use site::Site;
