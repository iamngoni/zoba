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

mod files;
mod folders;
mod handle;
mod job;
pub mod pictures;
pub mod pipe;
mod programs;

pub use files::{Identity, dress_as, is_binned, patiently, plain, whereabouts};
pub use folders::{Folder, folder};
pub use job::{Job, quiet};
pub use programs::{find, path_of_user};
