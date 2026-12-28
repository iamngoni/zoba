//
//  Zoba
//  covers.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Small pictures of designs, so that one finds them again on the start
//! screen.

use std::{
    collections::HashMap,
    fs, io,
    path::{Path as FilePath, PathBuf},
    sync::Arc,
};

use gpui_kit::RenderImage;
use zoba_doc::Rect;
use zoba_draw::{Format, Look as Drawing, encode};
use zoba_engine::Places;
use zoba_file::Id;
use zoba_view::{Behind, Subject, View, Wish, rows};

use crate::picture;

/// How wide a cover is for its height, at least.
const SHAPE: f64 = 1.5;
/// How many pixels its longest side has.
const MOST: u32 = 720;

/// Where covers are kept.
#[must_use]
pub fn folder(places: &Places) -> PathBuf {
    places.data.join("Covers")
}

/// Where the cover of a design is.
fn place(folder: &FilePath, design: &FilePath) -> PathBuf {
    let id = Id::from_hash(&design.display().to_string());
    folder.join(format!("{id}.png"))
}

/// The part of a page that shows best what a design is: as much of its first
/// row as has about the shape of a cover.
fn area(view: &View, page: Id) -> Option<Rect> {
    let tops = view.page(page);
    let boxes: Vec<Rect> = tops.iter().map(|laid| laid.node.bounds()).collect();
    let rows = rows(&boxes);
    let mut row = rows.first()?.iter().map(|at| boxes[*at]);
    let mut area = row.next()?;
    for next in row {
        if area.w >= area.h * SHAPE {
            break;
        }
        area = area.union(&next);
    }
    Some(area)
}

/// Makes the cover of a design from one of its pages. An empty one has none.
///
/// # Errors
///
/// Says why it can't be written.
pub fn make(view: &View, page: Id, design: &FilePath, folder: &FilePath) -> io::Result<()> {
    let place = place(folder, design);
    let Some(area) = area(view, page) else {
        return match fs::remove_file(place) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    };
    let wish = Wish {
        scale: None,
        most: MOST,
        behind: Behind::Page,
        margin: area.w.max(area.h) * 0.04,
        with_shadows: false,
    };
    let look = Drawing {
        folder: design.parent(),
        ..Drawing::default()
    };
    let taken = view
        .picture(&Subject::Area(page, area), &wish, &look)
        .map_err(io::Error::other)?;
    let png = encode(&taken.image, Format::Png).map_err(io::Error::other)?;
    fs::create_dir_all(folder)?;
    // Whoever reads it meanwhile gets the old one or the new one.
    let new = place.with_extension("new");
    fs::write(&new, png)?;
    fs::rename(new, place)
}

/// Has the cover of a design go along when its file gets another name.
///
/// # Errors
///
/// Says why it can't, such as when there is none.
pub fn follow(folder: &FilePath, from: &FilePath, to: &FilePath) -> io::Result<()> {
    fs::rename(place(folder, from), place(folder, to))
}

/// Gives a copy of a design the cover of that one.
///
/// # Errors
///
/// Says why it can't, such as when there is none.
pub fn copy(folder: &FilePath, from: &FilePath, to: &FilePath) -> io::Result<()> {
    fs::copy(place(folder, from), place(folder, to)).map(drop)
}

/// The covers there are of some designs.
#[must_use]
pub fn read(folder: &FilePath, designs: &[PathBuf]) -> HashMap<PathBuf, Arc<RenderImage>> {
    let found = designs.iter().filter_map(|design| {
        let bytes = fs::read(place(folder, design)).ok()?;
        Some((design.clone(), picture::from_file(&bytes)?))
    });
    found.collect()
}

#[cfg(test)]
#[path = "covers_tests.rs"]
mod tests;
