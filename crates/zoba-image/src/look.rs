//
//  Zoba
//  look.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What can be seen in a photo, and how beautiful that is. Each system has its
//! own way to know.

#[cfg_attr(target_os = "macos", path = "look/mac.rs")]
#[cfg_attr(target_os = "linux", path = "look/linux.rs")]
#[cfg_attr(windows, path = "look/windows.rs")]
mod system;

use std::collections::HashMap;

pub(crate) use self::system::{THINGS, look};

/// What the system says about a picture.
#[derive(Clone, Debug, Default)]
pub(crate) struct Look {
    /// How beautiful it is, from -1, which nobody wants to look at, to 1.
    /// There is none before macOS 15.
    pub(crate) score: Option<f32>,
    /// Whether it is only there to show or remember something, as pictures of
    /// receipts and of things for sale are.
    pub(crate) is_plain: bool,
    /// What is in it, as named in [`THINGS`], and how sure it is of that.
    pub(crate) things: HashMap<String, f32>,
}
