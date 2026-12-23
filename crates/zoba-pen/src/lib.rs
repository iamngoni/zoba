//
//  Zoba
//  lib.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Brings designs in from Pen.
//!
//! A `.pen` file becomes a design of Zoba's own that looks the same, with the
//! pictures, scripts and shaders it names inside it. Components stay
//! components, variables stay variables, and whatever can't come across is in
//! the [`Report`].
//!
//! Pen measures some things in its own way: it turns layers about their
//! corner, counts angles the other way round, and lets a component's use
//! change a part by merging keys. [`import`] works each of these out, so the
//! rest of Zoba never has to know.

mod assets;
mod build;
mod convert;
mod ids;
mod paint;
mod read;
mod report;
mod script;
#[cfg(test)]
mod testing;
mod turned;
mod upgrade;
mod vars;
mod world;

use thiserror::Error;
use zoba_file::File;
use zoba_layout::Measure;

pub use assets::{Beside, Fetch};
pub use report::{About, Note, Report};
pub use script::{Drawn, drawn};

use crate::{build::Builder, read::Pen, world::World};

/// Why a file can't be brought in at all.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum CantImport {
    /// It isn't one of Pen's, or it is damaged.
    #[error("it isn't a design made with Pen")]
    NotPen,
}

/// What came of an import.
#[derive(Debug)]
pub struct Import {
    /// The design.
    pub file: File,
    /// The libraries it uses, by where each goes: a path from the design's
    /// own folder.
    pub libraries: Vec<(String, File)>,
    /// What came out different.
    pub report: Report,
}

/// Brings in a design called `name`.
///
/// `files` gets whatever the design names, and `measure` says how big text is,
/// which decides where layers go that are turned and sized by their words.
///
/// # Errors
///
/// Fails when `bytes` isn't a design made with Pen.
pub fn import(
    name: &str,
    bytes: &[u8],
    files: &dyn Fetch,
    measure: &mut dyn Measure,
) -> Result<Import, CantImport> {
    let mut report = Report::default();
    let world = World::open(Pen::read(bytes)?, files, &mut report);
    let mut made = build(name, &world, files, measure, &mut report).into_iter();
    let (_, file) = made.next().ok_or(CantImport::NotPen)?;
    Ok(Import {
        file,
        libraries: made.collect(),
        report,
    })
}

/// Every file of a world, with where it goes. The first is the design itself.
fn build(
    name: &str,
    world: &World,
    files: &dyn Fetch,
    measure: &mut dyn Measure,
    report: &mut Report,
) -> Vec<(String, File)> {
    let mut builder = Builder::new(world, files, report);
    let mut made = builder.files(name);
    let waiting = builder.into_waiting();
    turned::settle(&mut made, world, &waiting, measure);
    made
}

#[cfg(test)]
#[path = "import_tests.rs"]
mod tests;
