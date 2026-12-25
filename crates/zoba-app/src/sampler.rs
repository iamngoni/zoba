//
//  Zoba
//  sampler.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Taking a colour from anywhere on the screen. Each system has its own way to
//! do that.

#[cfg_attr(target_os = "macos", path = "sampler/mac.rs")]
#[cfg_attr(target_os = "linux", path = "sampler/linux.rs")]
#[cfg_attr(windows, path = "sampler/windows.rs")]
mod system;

#[cfg(target_os = "linux")]
pub(crate) use self::system::ask;
pub(crate) use self::system::{is_there, sample};
