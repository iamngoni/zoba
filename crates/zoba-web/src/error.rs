//
//  Zoba
//  error.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What can go wrong with a page.

use std::time::Duration;

use thiserror::Error;

/// Why a page can't be shown, or something can't be done on it.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum CantBrowse {
    /// There is no browser that can.
    #[error(
        "Zoba reads web pages with Chrome or a relative of it, such as Edge or Brave, and there is \
         none on {here}",
        here = crate::HERE
    )]
    Nobody,
    /// It can't be started.
    #[error("{0} can't be started: {1}")]
    Start(String, String),
    /// It ended, or closed the page.
    #[error("the page has gone, because its browser ended or closed it")]
    Gone,
    /// It takes too long.
    #[error("the page took longer than {} seconds", .0.as_secs_f64())]
    TooLong(Duration),
    /// Nobody answers at an address.
    #[error("{address} can't be opened: {why}")]
    Unreachable {
        /// The address.
        address: String,
        /// Why not.
        why: String,
    },
    /// Nothing on the page is meant by some words.
    #[error("nothing on the page fits {0}")]
    Nothing(String),
    /// A script on the page failed.
    #[error("the script failed: {0}")]
    Script(String),
    /// The browser won't, for the reason it gives.
    #[error("the browser refused {method}: {why}")]
    Refused {
        /// The command.
        method: String,
        /// What it said.
        why: String,
    },
}
