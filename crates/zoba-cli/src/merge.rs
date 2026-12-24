//
//  Zoba
//  merge.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Puts two versions of a design together, for git.

use std::{fs, path::Path, process::ExitCode};

use zoba_doc::{Delta, Document, Kept, Removing};

/// Adds what they changed to our version, and writes it there. Where both
/// changed the same thing, ours stays, and git is told that somebody has to
/// look at it.
pub(crate) fn merge(base: &Path, ours: &Path, theirs: &Path) -> Result<ExitCode, String> {
    let read = |path: &Path| {
        let text = fs::read_to_string(path).map_err(|error| error.to_string());
        let read = text.and_then(|text| {
            // A design that both have added has nothing it started from.
            if text.trim().is_empty() {
                return Ok(None);
            }
            let read = zoba_file::read(&text).map_err(|error| error.to_string())?;
            Ok(Some(Document::from_file(read.file)))
        });
        read.map_err(|error| format!("{}: {error}", path.display()))
    };
    let missing = |path: &Path| format!("{} is empty", path.display());
    let own = read(ours)?.ok_or_else(|| missing(ours))?;
    let other = read(theirs)?.ok_or_else(|| missing(theirs))?;
    let Some(start) = read(base)? else {
        return Err("both sides added this design, so one of them has to be chosen".to_owned());
    };
    let (doc, kept) = both(&start, &own, &other);
    let used = doc.references().assets;
    let text = zoba_file::write(&doc.to_file(|id| used.contains(id)));
    fs::write(ours, text).map_err(|error| error.to_string())?;
    if kept.is_empty() {
        return Ok(ExitCode::SUCCESS);
    }
    eprintln!("Both sides changed these. They are as they were on our side:");
    for one in kept {
        eprintln!("- {one}");
    }
    Ok(ExitCode::FAILURE)
}

/// Our version with their changes, and what stayed ours.
fn both(start: &Document, ours: &Document, theirs: &Document) -> (Document, Vec<Kept>) {
    let changes = Delta::between(start, theirs);
    let done = changes.apply(ours, Removing::IfUntouched);
    (done.doc, done.kept)
}

#[cfg(test)]
#[path = "merge_tests.rs"]
mod tests;
