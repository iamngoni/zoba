//
//  Zoba
//  lib.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What the panels beside the canvas show, and what changing it does.
//!
//! Nothing here draws, so all of it can be tested without a window. The window
//! only knows a few kinds of rows and fields, and asks here what to put in
//! them and what somebody's answer means for the design.

pub mod export;
pub mod inspect;
pub mod number;
pub mod past;
pub mod rows;
pub mod search;
pub mod sight;
pub mod tint;
pub mod when;

#[cfg(test)]
mod testing;
