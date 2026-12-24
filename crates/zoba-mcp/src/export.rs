//
//  Zoba
//  export.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns layers into files, for agents.
//!
//! Making a file and writing it are two steps. A snippet makes its files
//! while it runs, but they are only written once its changes are in.

use std::{
    collections::HashSet,
    fs, io,
    path::{Path as FilePath, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

use serde_json::Value as Json;
use zoba_draw::{Format, encode};
use zoba_file::{Color, Id, Key, Path};
use zoba_view::{Behind, Subject, View, Wish};

use crate::{
    args::{Answer, Args, short},
    camera::Camera,
    desk::lock,
};

/// The most files one call makes.
const MOST: usize = 500;

/// How many files are made side by side.
const WORKERS: usize = 6;

/// What a layer can be turned into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Png,
    Jpeg,
    Webp,
    Pdf,
}

impl Kind {
    const ALL: [(&str, Self); 5] = [
        ("png", Self::Png),
        ("jpeg", Self::Jpeg),
        ("jpg", Self::Jpeg),
        ("webp", Self::Webp),
        ("pdf", Self::Pdf),
    ];

    fn named(name: &str) -> Option<Self> {
        let name = name.trim().trim_start_matches('.').to_lowercase();
        let found = Self::ALL.iter().find(|(known, _)| *known == name);
        found.map(|(_, kind)| *kind)
    }

    const fn ending(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
            Self::Pdf => "pdf",
        }
    }
}

/// Files somebody asked for.
#[derive(Debug)]
pub(crate) struct Order {
    kind: Kind,
    to: PathBuf,
    /// Whether `to` is a folder, whatever is there now.
    is_folder: bool,
    /// How many pixels a unit takes. With more than one, each layer gets a
    /// file for every one of them.
    scales: Vec<f32>,
    quality: u8,
    background: Option<Color>,
    with_shadows: bool,
    theme: Option<Json>,
}

/// A file that only has to be written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Made {
    pub path: PathBuf,
    pub data: Vec<u8>,
    /// What it shows.
    pub what: String,
}

impl Order {
    /// Reads what was asked for. `place` finds where a path leads.
    pub fn read(args: &mut Args, place: impl Fn(&str) -> PathBuf) -> Answer<Self> {
        let what = "where to write: a file such as \"shots/home.png\", or a folder";
        let written = args.need(&["to", "path", "output", "outputPath", "folder"], what)?;
        let to = place(&written);
        let ending = to
            .extension()
            .map(|kind| kind.to_string_lossy().to_string());
        let ending = ending.as_deref();
        let known = || Kind::ALL.map(|(name, _)| name).join(", ");
        let kind = match args.text(&["format", "as", "type"])? {
            Some(name) => Kind::named(&name)
                .ok_or_else(|| format!("there is no format `{name}`. There are {}", known()))?,
            None => ending
                .and_then(Kind::named)
                .ok_or_else(|| format!("`format` is missing. It is one of {}", known()))?,
        };
        let is_folder = to.is_dir() || written.ends_with('/') || ending.is_none();
        if !is_folder && ending.and_then(Kind::named) != Some(kind) {
            // A design should never be written over by a picture of it.
            return Err(format!(
                "{} doesn't end the way a .{} file does",
                to.display(),
                kind.ending()
            ));
        }
        Ok(Self {
            kind,
            to,
            is_folder,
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
            theme: args.take_whole(&["theme"]),
        })
    }

    /// Makes the files.
    pub fn make(&self, camera: &Camera<'_>, targets: &[Path]) -> Answer<Vec<Made>> {
        let doc = camera.doc;
        let mut layers: Vec<Path> = Vec::new();
        for target in targets {
            // A page is everything on it.
            match doc.page(target.first()) {
                Some(page) => {
                    let all = doc.children(&page.id.into()).iter();
                    let is_shown = |id: &&Id| {
                        doc.layer(**id)
                            .is_some_and(|layer| !layer.is_on(Key::Hidden))
                    };
                    let shown = all.filter(is_shown);
                    layers.extend(shown.map(|id| Path::from(*id)));
                }
                None => layers.push(target.clone()),
            }
        }
        if layers.is_empty() {
            return Err(
                "there is nothing to export. `layers` takes IDs, paths or names".to_owned(),
            );
        }
        let view = camera.settled(&layers, self.theme.as_ref())?;
        if self.kind == Kind::Pdf {
            return Ok(vec![self.pdf(camera, &view, &layers)?]);
        }
        let count = layers.len() * self.scales.len();
        if count > MOST {
            return Err(format!(
                "that is {count} files, and {MOST} is the most at a time"
            ));
        }
        if count > 1 && !self.is_folder {
            return Err(format!(
                "`to` has to be a folder for {count} files, such as \"{}/\"",
                self.to.parent().unwrap_or(&self.to).display()
            ));
        }
        let mut taken = HashSet::new();
        let mut jobs = Vec::with_capacity(count);
        for layer in &layers {
            let name = file_name(&title(&view, layer), &mut taken);
            for scale in &self.scales {
                let path = if self.is_folder {
                    let size = if self.scales.len() > 1 && (*scale - 1.0).abs() > 0.001 {
                        format!("@{scale}x")
                    } else {
                        String::new()
                    };
                    self.to.join(format!("{name}{size}.{}", self.kind.ending()))
                } else {
                    self.to.clone()
                };
                jobs.push((layer, *scale, path));
            }
        }
        side_by_side(&jobs, |(layer, scale, path)| {
            self.picture(camera, &view, layer, *scale, path)
        })
    }

    fn picture(
        &self,
        camera: &Camera<'_>,
        view: &View,
        layer: &Path,
        scale: f32,
        path: &FilePath,
    ) -> Answer<Made> {
        let wish = Wish {
            scale: Some(scale),
            most: 16_000,
            behind: match self.background {
                Some(color) => Behind::Color(color),
                None if self.kind == Kind::Jpeg => Behind::Color(Color::WHITE),
                None => Behind::Nothing,
            },
            margin: 0.0,
            with_shadows: self.with_shadows,
        };
        let subject = Subject::Alone(vec![layer.clone()]);
        let called = view.doc().called(layer);
        let wrong = |error: &dyn std::fmt::Display| format!("{called}: {error}");
        let taken = view
            .picture(&subject, &wish, &camera.around.look())
            .map_err(|error| wrong(&error))?;
        let format = match self.kind {
            Kind::Jpeg => Format::Jpeg(self.quality),
            Kind::Webp => Format::Webp(self.quality),
            Kind::Png | Kind::Pdf => Format::Png,
        };
        let data = encode(&taken.image, format).map_err(|error| wrong(&error))?;
        Ok(Made {
            path: path.to_owned(),
            data,
            what: format!(
                "{called}, {}×{} pixels",
                taken.image.width(),
                taken.image.height()
            ),
        })
    }

    fn pdf(&self, camera: &Camera<'_>, view: &View, layers: &[Path]) -> Answer<Made> {
        let title = match layers {
            [only] => title(view, only),
            _ => view.doc().name().to_string(),
        };
        let behind = self.background.map_or(Behind::Nothing, Behind::Color);
        let data = view
            .pdf(&title, layers, behind, &camera.around.look())
            .map_err(|error| error.to_string())?;
        let path = if self.is_folder {
            let name = file_name(&title, &mut HashSet::new());
            self.to.join(format!("{name}.pdf"))
        } else {
            self.to.clone()
        };
        let what = match layers.len() {
            1 => view.doc().called(&layers[0]),
            count => format!("{count} pages"),
        };
        Ok(Made { path, data, what })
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

fn title(view: &View, layer: &Path) -> String {
    let doc = view.doc();
    let own = layer.as_id().and_then(|id| doc.layer(id));
    let title = own.and_then(|own| doc.title(own));
    title.map_or_else(
        || {
            let laid = view.holder(layer);
            let placed = laid.as_ref().and_then(|laid| laid.find(layer));
            placed.map_or_else(
                || layer.last().to_string(),
                |placed| placed.node.name.to_string(),
            )
        },
        |title| title.to_string(),
    )
}

/// A name that every system takes, and that no other file here has.
fn file_name(title: &str, taken: &mut HashSet<String>) -> String {
    let clean: String = title
        .chars()
        .map(|letter| match letter {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            letter if letter.is_control() => ' ',
            letter => letter,
        })
        .take(80)
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean = clean.trim_matches(['.', ' ']);
    let clean = if clean.is_empty() { "Layer" } else { clean };
    let mut name = clean.to_owned();
    let mut number = 2;
    // Most disks take "Home" and "home" for the same file.
    while !taken.insert(name.to_lowercase()) {
        name = format!("{clean} {number}");
        number += 1;
    }
    name
}

/// Does jobs on several threads, and gives what came of them in order, or the
/// first thing that went wrong.
fn side_by_side<J: Sync, T: Send>(
    jobs: &[J],
    work: impl Fn(&J) -> Answer<T> + Sync,
) -> Answer<Vec<T>> {
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<(usize, Answer<T>)>> = Mutex::default();
    std::thread::scope(|scope| {
        for _ in 0..WORKERS.min(jobs.len()) {
            scope.spawn(|| {
                loop {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    let Some(job) = jobs.get(at) else { break };
                    let made = work(job);
                    if made.is_err() {
                        // There is no use in the rest.
                        next.store(jobs.len(), Ordering::Relaxed);
                    }
                    lock(&done).push((at, made));
                }
            });
        }
    });
    let mut done = std::mem::take(&mut *lock(&done));
    done.sort_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, made)| made).collect()
}

/// Writes files, and says what was written.
pub(crate) fn write(files: &[Made]) -> Answer<Vec<String>> {
    files
        .iter()
        .map(|file| {
            put(&file.path, &file.data)
                .map_err(|error| format!("{} can't be written: {error}", file.path.display()))?;
            Ok(format!(
                "{} ({}, {})",
                file.path.display(),
                file.what,
                weight(file.data.len())
            ))
        })
        .collect()
}

fn put(path: &FilePath, data: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, data)
}

/// How big a file is, for people.
pub(crate) fn weight(bytes: usize) -> String {
    #[expect(clippy::cast_precision_loss, reason = "it is rounded anyway")]
    let kilobytes = bytes as f64 / 1000.0;
    if kilobytes < 1.0 {
        format!("{bytes} bytes")
    } else if kilobytes < 1000.0 {
        format!("{kilobytes:.0} KB")
    } else {
        format!("{:.1} MB", kilobytes / 1000.0)
    }
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
