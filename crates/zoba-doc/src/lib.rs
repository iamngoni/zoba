//
//  Zoba
//  lib.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Designs in memory.
//!
//! A [`Document`] is a snapshot: copying one is instant, and a copy never
//! changes when the original does. Edits happen in a [`Draft`], which either
//! becomes the next snapshot or is thrown away, so nobody sees half an edit.

mod clash;
mod css;
mod delta;
mod document;
mod draft;
mod error;
mod expand;
mod find;
mod loose;
mod names;
mod node;
mod record;
mod resolve;
mod spec;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
mod vars;

/// What people call the computer that Zoba runs on.
pub const HERE: &str = if cfg!(target_os = "macos") {
    "this Mac"
} else {
    "this computer"
};

pub use clash::Wrote;
pub use css::{gradient_line, stretched_line};
pub use delta::{Applied, Change, Delta, Kept, Removing, Touched};
pub use document::{Broken, Component, Document, LibraryDocs, References, words_of};
pub use draft::{At, Draft, NewComment, Users};
pub use error::{EditError, Why};
pub use expand::{Part, UNSHARED, UseProblem, expand};
pub use find::{Query, Words as Wanted};
pub use names::did_you_mean;
pub use node::{
    Border, Column, Columns, FONT, FONT_SIZE, Fill, FillKind, Fx, GradientStop, Icon, Layout, Node,
    Rect, Scope, Shape, Sides, Sizing, TextRun, TextStyle, Words,
};
pub use resolve::{Resolver, Trouble, TroubleKind, Used};
pub use spec::Spec;
pub use vars::VarTable;
