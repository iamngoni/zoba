//
//  Zoba
//  lib.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What agents can do with designs.
//!
//! A [`Desk`] has the open designs and how they look. Every agent gets an
//! [`Agent`] of its own, and asks it to use a tool. The answer is a
//! [`Reply`]. Nothing here knows how the two talk to each other.

mod agent;
mod args;
mod bring;
mod camera;
mod desk;
mod export;
mod news;
mod reply;
mod say;
mod snippet;
#[cfg(test)]
mod testing;
mod tools;

pub use agent::Agent;
pub use bring::{Brought, CantBring};
pub use desk::{Desk, Surroundings};
pub use reply::{Part, Reply};
pub use tools::Tool;
