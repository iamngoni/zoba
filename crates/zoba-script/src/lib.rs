//
//  Zoba
//  lib.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Runs the scripts that draw layers, and the ones agents edit with.
//!
//! [`Sandbox`] runs JavaScript that can't reach anything it isn't given.
//! [`Scripts`] uses it for script layers: [`Scripted`] is a ruler for layout
//! that draws them once their size is known.

mod engine;
mod error;
mod header;
mod sandbox;
mod scripts;

pub use error::{ScriptError, ScriptErrorKind};
pub use header::{Header, ScriptInput, ScriptInputKind};
pub use sandbox::{Host, Job, Limits, Ran, Sandbox};
pub use scripts::{ScriptNote, ScriptNoteKind, Scripted, Scripts};
