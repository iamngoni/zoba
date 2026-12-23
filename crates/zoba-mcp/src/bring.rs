//
//  Zoba
//  bring.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Brings in designs that were made with Pen.

use std::{
    fs, io,
    path::{Path as FilePath, PathBuf},
    time::Duration,
};

use thiserror::Error;
use zoba_doc::Document;
use zoba_engine::{Author, Design, EngineError};
use zoba_file::Id;
use zoba_pen::{Beside, CantImport, Import, Report};
use zoba_script::Scripted;
use zoba_view::Views;

use crate::Desk;

/// How long to wait for the fonts of a design. A big one can ask for many.
const PATIENCE: Duration = Duration::from_secs(40);

/// A design that was brought in.
#[derive(Debug)]
pub struct Brought {
    /// The design, which is open now.
    pub design: Design,
    /// The libraries that came with it.
    pub libraries: Vec<PathBuf>,
    /// Libraries that weren't written, because there is a file already.
    pub kept: Vec<PathBuf>,
    /// What came out different.
    pub report: Report,
}

/// Why a design can't be brought in.
#[derive(Debug, Error)]
pub enum CantBring {
    /// Its file can't be read.
    #[error("{0} can't be read: {1}")]
    Unreadable(PathBuf, io::Error),
    /// It isn't one of Pen's.
    #[error("{0}: {1}")]
    NotPen(PathBuf, CantImport),
    /// The new file can't be made.
    #[error(transparent)]
    Engine(#[from] EngineError),
}

fn tops(doc: &Document) -> Vec<Id> {
    let pages = doc.pages().iter();
    let tops = pages.flat_map(|page| doc.children(&page.id.into()));
    tops.copied().collect()
}

impl Desk {
    /// Makes a design of Zoba's own from one of Pen's, and opens it. The
    /// original stays as it is. Without `to`, the new file goes next to it.
    ///
    /// # Errors
    ///
    /// Says why it can't be read, or why the new file can't be made.
    pub fn bring_in(
        &self,
        from: &FilePath,
        to: Option<&FilePath>,
        by: &Author,
    ) -> Result<Brought, CantBring> {
        let unreadable = |error| CantBring::Unreadable(from.to_owned(), error);
        let bytes = fs::read(from).map_err(unreadable)?;
        let to = to.map_or_else(|| from.with_extension("zob"), FilePath::to_owned);
        let name = from.file_stem().unwrap_or_default().to_string_lossy();
        let folder = Beside(from.parent().unwrap_or(FilePath::new(".")).to_owned());
        let read = || -> Result<Import, CantBring> {
            let studio = self.studio();
            let made = studio.draw(|artist| {
                let mut ruler = Scripted::new(artist, studio.scripts());
                zoba_pen::import(&name, &bytes, &folder, &mut ruler)
            });
            made.map_err(|error| CantBring::NotPen(from.to_owned(), error))
        };
        let fonts = &self.studio().stock().fonts;
        let before = fonts.version();
        let mut made = read()?;
        // Where some layers go depends on how wide their words are, and only
        // laying the design out asks for its fonts.
        let doc = Document::from_file(made.file.clone());
        drop(Views::new(self.studio()).settled(&doc, &tops(&doc), PATIENCE));
        if fonts.version() != before {
            made = read()?;
        }
        let beside = to.parent().unwrap_or(FilePath::new("."));
        let (mut libraries, mut kept) = (Vec::new(), Vec::new());
        for (path, file) in made.libraries {
            let path = beside.join(path);
            let doc = Document::from_file(file);
            match self.engine().add(&path, &doc, by) {
                Ok(design) => {
                    libraries.push(design.path());
                    // It is wanted as a library, not to work on.
                    self.engine().abandon(&design, by);
                }
                Err(EngineError::Taken(path)) => kept.push(path),
                Err(error) => return Err(error.into()),
            }
        }
        let doc = Document::from_file(made.file);
        Ok(Brought {
            design: self.engine().add(&to, &doc, by)?,
            libraries,
            kept,
            report: made.report,
        })
    }
}

#[cfg(test)]
#[path = "bring_tests.rs"]
mod tests;
