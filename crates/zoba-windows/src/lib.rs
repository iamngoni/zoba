//
//  Zoba
//  lib.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What Zoba asks of Windows itself, made safe to use.
//!
//! Everything here says so in Windows' own way: pipes, jobs, known folders,
//! file identities. The crates above it only see plain Rust, and on other
//! systems this one is empty.

#![cfg(windows)]

mod alert;
mod apart;
mod files;
mod folders;
mod handle;
mod job;
mod picker;
pub mod pictures;
pub mod pipe;
mod programs;
mod recycle;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use alert::alert;
pub use apart::{apart, let_in_front, when_told_to_stop};
pub use files::{Identity, dress_as, is_binned, patiently, plain, rename_new, typed, whereabouts};
pub use folders::{Folder, folder};
pub use job::{Job, hand_on, quiet};
pub use picker::{Rgb, pick};
pub use programs::{find, path_of_user};
pub use recycle::{Binned, recycle};
