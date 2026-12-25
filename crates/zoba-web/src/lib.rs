//
//  Zoba
//  lib.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Live web pages, in the browser the user has.
//!
//! Zoba runs Chrome, or one of its relatives, hidden and with a profile of its
//! own, which has none of the user's sign-ins. It speaks to it through a pipe
//! that nobody else can reach, in the words of the `DevTools` protocol. Nothing
//! here knows of designs.
#![cfg_attr(
    test,
    allow(
        clippy::needless_pass_by_value,
        reason = "tests write JSON where they use it"
    )
)]

mod address;
mod browser;
mod error;
mod find;
mod keys;
mod page;
mod state;
#[cfg(any(test, feature = "testing"))]
mod testing;
mod wire;

/// What people call the computer that Zoba runs on.
const HERE: &str = if cfg!(target_os = "macos") {
    "this Mac"
} else {
    "this computer"
};

pub use address::{address_of, of_file};
pub use browser::Browser;
pub use error::CantBrowse;
pub use keys::{Combo, Held};
pub use page::{Area, Arrival, Button, Change, Found, Frame, Page, Part, Picture, Pointed, Screen};
#[cfg(any(test, feature = "testing"))]
pub use testing::{Lent, Site, browser};
