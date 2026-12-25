//
//  Zoba
//  export.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns what an agent asks for into an order for files.
//!
//! Making a file and writing it are two steps. A snippet makes its files
//! while it runs, but they are only written once its changes are in.

use std::path::{MAIN_SEPARATOR, PathBuf};

use serde_json::Value as Json;
use zoba_draw::Letters;
use zoba_export::{CantMake, Done, Kind, Made, Order, To, layers_of, weight};
use zoba_file::Path;

use crate::{
    args::{Answer, Args, short},
    camera::{Camera, TO_COME},
    easel::stand_ins,
};

/// Files an agent asked for.
#[derive(Debug)]
pub(crate) struct Asked {
    order: Order,
    theme: Option<Json>,
    /// Whether they go in the reply, because nobody said where to write them.
    pub is_shown: bool,
}

impl Asked {
    /// Reads what was asked for. `place` finds where a path leads.
    pub fn read(args: &mut Args, place: impl Fn(&str) -> PathBuf) -> Answer<Self> {
        let written = args.text(&["to", "path", "output", "outputPath", "folder"])?;
        let written = written.filter(|written| !written.trim().is_empty());
        let path = written.as_deref().map(place);
        let known = || Kind::ALL.map(Kind::name).join(", ");
        let kind = match args.text(&["format", "kind", "as", "type"])? {
            Some(name) => Kind::named(&name)
                .ok_or_else(|| format!("there is no format `{name}`. There are {}", known()))?,
            None => path
                .as_ref()
                .and_then(|path| Kind::named(&path.extension()?.to_string_lossy()))
                .ok_or_else(|| format!("`format` is missing. It is one of {}", known()))?,
        };
        let is_shown = path.is_none() && kind.is_text();
        let to = match (written, path) {
            (Some(written), Some(path)) => {
                To::read(kind, &written, path).map_err(|error| error.to_string())?
            }
            _ if is_shown => To::Folder(PathBuf::new()),
            _ => {
                return Err(format!(
                    "`to` is missing: where to write, a file such as \"shots/home.{}\", or a folder",
                    kind.ending()
                ));
            }
        };
        let order = Order {
            scales: scales(args)?,
            quality: args.count(&["quality"])?.map_or(90, |quality| {
                u8::try_from(quality.clamp(1, 100)).unwrap_or(100)
            }),
            background: args
                .text(&["background"])?
                .filter(|name| !matches!(name.trim(), "none" | "transparent"))
                .map(|name| {
                    let color = name.trim().parse();
                    color.map_err(|_| format!("`{name}` isn't a colour"))
                })
                .transpose()?,
            with_shadows: args.flag(&["shadows"])?.unwrap_or(false),
            letters: match args.flag(&["words"])? {
                Some(true) => Letters::Words,
                _ => Letters::Outlines,
            },
            ..Order::new(kind, to)
        };
        Ok(Self {
            order,
            theme: args.take_whole(&["theme"]),
            is_shown,
        })
    }

    /// Makes the files. Without layers, they are the design's variables.
    pub fn make(&self, camera: &Camera<'_>, targets: &[Path]) -> Answer<Done> {
        if targets.is_empty() && self.order.kind.is_for_variables() {
            let done = self.order.variables(camera.doc);
            return done.map_err(|error| said(&error));
        }
        let layers = layers_of(camera.doc, targets);
        if layers.is_empty() {
            return Err(said(&CantMake::Nothing));
        }
        let view = camera.settled(&layers, self.theme.as_ref())?;
        let mut missing = Vec::new();
        if self.order.kind.is_drawn() {
            missing = camera.around.ready(&view, &camera.tops(&layers), TO_COME);
        }
        let done = self.order.make(&view, &layers, &camera.around.look());
        let mut done = done.map_err(|error| said(&error))?;
        let missing = missing.into_iter();
        done.notes
            .extend(missing.map(|line| format!("A web page isn't there. {line}")));
        if self.is_shown && !done.extras.is_empty() {
            let words = "The pictures in assets/ are only written when `to` says where";
            done.notes.push(words.to_owned());
        }
        let laid = layers.iter().filter_map(|path| view.holder(path));
        let mut missing: Vec<_> = laid.flat_map(|top| stand_ins(&top.node)).collect();
        missing.dedup();
        done.notes.extend(missing.iter().map(|id| {
            format!("`{id}` is only a stand-in, whose picture isn't there. `check` says more")
        }));
        Ok(done)
    }
}

/// What is wrong, in the words of the tool.
fn said(error: &CantMake) -> String {
    match error {
        CantMake::Nothing => {
            "there is nothing to export. `layers` takes IDs, paths or names".to_owned()
        }
        CantMake::NotForLayers(kind) => format!(
            "{} is for a design's variables. Leave out `layers` to have them",
            kind.name()
        ),
        CantMake::NeedsFolder { count, folder } => format!(
            "`to` has to be a folder for {count} files, such as \"{}{MAIN_SEPARATOR}\"",
            folder.display()
        ),
        error => error.to_string(),
    }
}

/// How big to make pictures: one number, or several.
fn scales(args: &mut Args) -> Answer<Vec<f32>> {
    let one = |value: &Json| {
        #[expect(clippy::cast_possible_truncation, reason = "nobody needs more digits")]
        let scale = value.as_f64().map(|scale| scale as f32);
        scale
            .filter(|scale| *scale > 0.0 && *scale <= 16.0)
            .ok_or_else(|| format!("`scale` takes a number up to 16, not {}", short(value)))
    };
    match args.take_whole(&["scale", "scales"]) {
        None => Ok(vec![2.0]),
        Some(Json::Array(all)) if !all.is_empty() => all.iter().map(one).collect(),
        Some(value) => Ok(vec![one(&value)?]),
    }
}

/// Says what files have in them, for somebody who wants to read them.
pub(crate) fn show(done: &Done) -> String {
    let one = |file: &Made| String::from_utf8_lossy(&file.data).trim_end().to_owned();
    match &done.files[..] {
        [only] => one(only),
        files => {
            let titled =
                |file: &Made| format!("{} ({}):\n{}", file.path.display(), file.what, one(file));
            files.iter().map(titled).collect::<Vec<_>>().join("\n\n")
        }
    }
}

/// Writes files, and says what was written.
pub(crate) fn write(done: &Done) -> Answer<Vec<String>> {
    for files in [&done.files, &done.extras] {
        zoba_export::write(files).map_err(|error| error.to_string())?;
    }
    let line = |file: &Made| {
        let (path, size) = (file.path.display(), weight(file.data.len()));
        format!("{path} ({}, {size})", file.what)
    };
    let mut lines: Vec<String> = done.files.iter().map(line).collect();
    match &done.extras[..] {
        [] => {}
        [only] => lines.push(line(only)),
        // A page can have many, and all of them are named in it.
        [first, others @ ..] => {
            let folder = first.path.parent().unwrap_or(&first.path).display();
            let size = weight(done.extras.iter().map(|file| file.data.len()).sum());
            let count = others.len() + 1;
            lines.push(format!(
                "{folder}{MAIN_SEPARATOR} ({count} pictures, {size})"
            ));
        }
    }
    Ok(lines)
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
