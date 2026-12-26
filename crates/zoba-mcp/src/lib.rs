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
//! [`Reply`].
//!
//! The desk is in Zoba. Agents are programs of their own, such as Claude
//! Code, and each starts `zoba mcp`, which speaks MCP with it. That is
//! [`serve_agent`]. When a tool is used, its [`Relay`] goes to Zoba and comes
//! in through the [`Door`].

mod agent;
mod args;
mod bring;
mod camera;
pub mod connect;
mod desk;
mod door;
mod drawing;
mod easel;
mod export;
mod html;
mod news;
mod relay;
mod reply;
mod say;
mod server;
mod sheet;
mod snippet;
mod socket;
#[cfg(test)]
mod testing;
mod tools;
mod wire;

pub use agent::Agent;
pub use bring::{Brought, CantBring};
pub use desk::{Desk, Surroundings};
pub use door::{Asked, Door};
pub use easel::{Easel, Kind, Order, Source, Supplies, Tint, Wish, credit};
pub use html::{CantTurn, WebPage, name_of};
pub use relay::{Relay, Unheard, project};
pub use reply::{Part, Reply};
pub use server::serve_agent;
pub use tools::{Tool, on_the_web};
pub use wire::{Answer, Said};
