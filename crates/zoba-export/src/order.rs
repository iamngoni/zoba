//
//  Zoba
//  order.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What somebody wants, and the files that come of it.

use std::{
    borrow::Cow,
    collections::HashSet,
    path::{Path as FilePath, PathBuf},
};

use thiserror::Error;
use zoba_doc::Document;
use zoba_draw::{Format, Letters, Look, encode};
use zoba_file::{Color, Id, Key, Path};
use zoba_view::{Behind, NoPicture, Subject, View, Wish};

use crate::{
    Kind, Made,
    files::{file_name, page_name, side_by_side, title},
    names::Case,
    page, vars,
};

/// The most files one order makes.
pub(crate) const MOST: usize = 500;

/// Where files go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum To {
    /// Into this one file.
    File(PathBuf),
    /// Into this folder, each named after what is in it.
    Folder(PathBuf),
}

impl To {
    /// Reads where somebody wants a file of this kind. `written` is how they
    /// wrote it, and `path` is where that leads.
    ///
    /// # Errors
    ///
    /// When it is a file of another kind. A design should never be written
    /// over by a picture of it.
    pub fn read(kind: Kind, written: &str, path: PathBuf) -> Result<Self, CantMake> {
        let ending = path
            .extension()
            .map(|ending| ending.to_string_lossy().to_string());
        if path.is_dir() || written.ends_with(std::path::is_separator) {
            return Ok(Self::Folder(path));
        }
        match ending {
            None => Ok(Self::Folder(path)),
            Some(ending) if kind.takes_ending(&ending) => Ok(Self::File(path)),
            Some(_) => Err(CantMake::Ending { path, kind }),
        }
    }

    /// The folder the files end up in.
    #[must_use]
    pub fn folder(&self) -> &FilePath {
        match self {
            Self::File(path) => path.parent().unwrap_or(path),
            Self::Folder(path) => path,
        }
    }

    /// The path for something with this name, when it is the only one.
    fn only(&self, name: &str, ending: &str) -> PathBuf {
        match self {
            Self::File(path) => path.clone(),
            Self::Folder(folder) => {
                let name = file_name(name, &mut HashSet::new());
                folder.join(format!("{name}.{ending}"))
            }
        }
    }
}

/// Files somebody asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Order {
    /// What kind.
    pub kind: Kind,
    /// Where they go.
    pub to: To,
    /// How many pixels a unit takes. With more than one, each layer gets a
    /// file for every one of them.
    pub scales: Vec<f32>,
    /// How good a JPEG or WebP is, from 1 to 100.
    pub quality: u8,
    /// What is behind the layers. Without one, they are see-through where the
    /// file can be.
    pub background: Option<Color>,
    /// Whether to make room for shadows that fall outside the layers.
    pub with_shadows: bool,
    /// How an SVG has its text.
    pub letters: Letters,
}

impl Order {
    /// Files of a kind, with everything else as people mostly want it.
    #[must_use]
    pub fn new(kind: Kind, to: To) -> Self {
        Self {
            kind,
            to,
            scales: vec![2.0],
            quality: 90,
            background: None,
            with_shadows: false,
            letters: Letters::default(),
        }
    }
}

/// The files that came of an order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Done {
    /// The files, ready to be written.
    pub files: Vec<Made>,
    /// What those need beside them, such as the pictures on a page.
    pub extras: Vec<Made>,
    /// What isn't quite as it is in the design.
    pub notes: Vec<String>,
}

/// Why files couldn't be made.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CantMake {
    /// No layers were given, or pages with nothing on them.
    #[error("there is nothing to export")]
    Nothing,
    /// There is nothing to begin with.
    #[error("there is no screen to begin with. A screen is a frame that lies directly on a page")]
    NoScreens,
    /// A kind that only variables can be written as.
    #[error("{} is for a design's variables, not for layers", .0.name())]
    NotForLayers(Kind),
    /// A kind that only layers can be written as.
    #[error("{} is for layers, not for a design's variables", .0.name())]
    NotForVariables(Kind),
    /// The design has none.
    #[error("the design has no variables")]
    NoVariables,
    /// Nobody wants that many.
    #[error("that is {0} files, and {MOST} is the most at a time")]
    TooMany(usize),
    /// Several files don't fit in one.
    #[error("{count} files need a folder, such as \"{}/\"", folder.display())]
    NeedsFolder {
        /// How many there are.
        count: usize,
        /// The folder that was meant, probably.
        folder: PathBuf,
    },
    /// The file is of another kind.
    #[error("{} doesn't end the way a .{} file does", path.display(), kind.ending())]
    Ending {
        /// The file.
        path: PathBuf,
        /// The kind that was asked for.
        kind: Kind,
    },
    /// One of the layers.
    #[error("{called}: {why}")]
    Layer {
        /// Which.
        called: String,
        /// What is wrong with it.
        why: NoPicture,
    },
}

/// The layers that are meant by layers and pages. A page is every layer on it
/// that isn't hidden.
#[must_use]
pub fn layers_of(doc: &Document, targets: &[Path]) -> Vec<Path> {
    let mut layers: Vec<Path> = Vec::new();
    for target in targets {
        let Some(page) = doc.page(target.first()) else {
            layers.push(target.clone());
            continue;
        };
        let is_shown = |id: &&Id| {
            let layer = doc.layer(**id);
            layer.is_some_and(|layer| !layer.is_on(Key::Hidden))
        };
        let shown = doc.children(&page.id.into()).iter().filter(is_shown);
        layers.extend(shown.map(|id| Path::from(*id)));
    }
    layers
}

/// The layers that have to be laid out, with their fonts there, to write some
/// as a kind of file. Links lead from a prototype's screens to any other.
#[must_use]
pub fn needed(doc: &Document, kind: Kind, layers: &[Path]) -> Vec<Path> {
    if kind != Kind::Prototype {
        return layers.to_vec();
    }
    let pages: Vec<Path> = doc.pages().iter().map(|page| page.id.into()).collect();
    layers_of(doc, &pages)
}

/// What a file with several layers in it is called.
fn name_of_all(view: &View, layers: &[Path]) -> String {
    match layers {
        [only] => title(view, only),
        _ => view.doc().name().to_string(),
    }
}

/// A picture that has to be taken.
struct Job<'a> {
    layer: &'a Path,
    scale: f32,
    path: PathBuf,
}

impl Order {
    /// Where the files for these layers go, without making them.
    ///
    /// # Errors
    ///
    /// When there would be nothing in them, or too many of them.
    pub fn places(&self, view: &View, layers: &[Path]) -> Result<Vec<PathBuf>, CantMake> {
        if layers.is_empty() {
            return Err(CantMake::Nothing);
        }
        if !self.kind.is_for_layers() {
            return Err(CantMake::NotForLayers(self.kind));
        }
        if self.kind.is_for_all() {
            let name = name_of_all(view, layers);
            return Ok(vec![self.to.only(&name, self.kind.ending())]);
        }
        let jobs = self.jobs(view, layers)?;
        Ok(jobs.into_iter().map(|job| job.path).collect())
    }

    /// Where a design's variables go, and what they are called there.
    #[must_use]
    pub fn place_of_variables(&self, doc: &Document) -> (PathBuf, String) {
        let title = format!("{} tokens", doc.name());
        let folder = match &self.to {
            To::File(path) => {
                let name = path.file_stem().map(|name| name.to_string_lossy());
                return (path.clone(), name.map_or(title, Cow::into_owned));
            }
            To::Folder(folder) => folder,
        };
        let name = |case: Case, name: &str| {
            let name = case.of(name);
            if name.is_empty() {
                "tokens".to_owned()
            } else {
                name
            }
        };
        let file = match self.kind {
            Kind::Dart => format!("{}.dart", name(Case::Snake, &title)),
            Kind::Swift => format!("{}.swift", name(Case::Pascal, &title)),
            Kind::Rust => format!("{}.rs", name(Case::Snake, &title)),
            _ => format!("{}.css", name(Case::Kebab, doc.name())),
        };
        (folder.join(file), title)
    }

    /// Makes the files for these layers. The view has to be settled, and in
    /// the theme that is wanted.
    ///
    /// # Errors
    ///
    /// When there is nothing to make, or a layer can't be drawn.
    pub fn make(&self, view: &View, layers: &[Path], look: &Look<'_>) -> Result<Done, CantMake> {
        if layers.is_empty() {
            return Err(CantMake::Nothing);
        }
        let files = match self.kind {
            Kind::Pdf => vec![self.pdf(view, layers, look)?],
            Kind::Png | Kind::Jpeg | Kind::Webp | Kind::Svg => {
                let jobs = self.jobs(view, layers)?;
                side_by_side(&jobs, |job| match self.kind {
                    Kind::Svg => self.svg(view, job, look),
                    _ => self.picture(view, job, look),
                })?
            }
            Kind::Html | Kind::Tailwind | Kind::Css => return self.pages(view, layers, look),
            Kind::Prototype => return self.prototype(view, layers, look),
            kind => return Err(CantMake::NotForLayers(kind)),
        };
        Ok(Done {
            files,
            ..Done::default()
        })
    }

    /// Makes a page for each layer, and the pictures they need in a folder
    /// beside them.
    fn pages(&self, view: &View, layers: &[Path], look: &Look<'_>) -> Result<Done, CantMake> {
        let jobs = self.jobs(view, layers)?;
        let made = page::pages(view, layers, self.kind, look)?;
        let folder = self.to.folder().join(page::FOLDER);
        let pages = jobs.iter().zip(made.all).map(|(job, text)| Made {
            path: job.path.clone(),
            data: text.into_bytes(),
            what: view.doc().called(job.layer),
        });
        let pictures = made.pictures.into_iter().map(|picture| Made {
            path: folder.join(&picture.file),
            data: picture.data,
            what: "a picture".to_owned(),
        });
        Ok(Done {
            files: pages.collect(),
            extras: pictures.collect(),
            notes: made.notes,
        })
    }

    /// Makes one page with all screens in it, to click through.
    fn prototype(&self, view: &View, layers: &[Path], look: &Look<'_>) -> Result<Done, CantMake> {
        let name = name_of_all(view, layers);
        let made = page::flow(view, layers, &name, look)?;
        let screens = if made.count == 1 { "screen" } else { "screens" };
        Ok(Done {
            files: vec![Made {
                path: self.to.only(&name, self.kind.ending()),
                data: made.text.into_bytes(),
                what: format!("{} {screens} to click through", made.count),
            }],
            extras: Vec::new(),
            notes: made.notes,
        })
    }

    /// Writes the variables of a design as code.
    ///
    /// # Errors
    ///
    /// When it has none, or this isn't a kind of code.
    pub fn variables(&self, doc: &Document) -> Result<Done, CantMake> {
        if !self.kind.is_for_variables() {
            return Err(CantMake::NotForVariables(self.kind));
        }
        if doc.vars().is_empty() {
            return Err(CantMake::NoVariables);
        }
        let (path, title) = self.place_of_variables(doc);
        let written = vars::write(doc, self.kind, &title);
        let count = written.count;
        Ok(Done {
            files: vec![Made {
                path,
                data: written.text.into_bytes(),
                what: format!(
                    "{count} {}",
                    if count == 1 { "variable" } else { "variables" }
                ),
            }],
            extras: Vec::new(),
            notes: written.notes,
        })
    }

    /// What to draw for each file, and where it goes.
    fn jobs<'a>(&self, view: &View, layers: &'a [Path]) -> Result<Vec<Job<'a>>, CantMake> {
        // Only pixels need a size.
        let scales = if self.kind.has_pixels() {
            &self.scales[..]
        } else {
            &[1.0]
        };
        let count = layers.len() * scales.len();
        if count > MOST {
            return Err(CantMake::TooMany(count));
        }
        let folder = match &self.to {
            To::File(path) if count > 1 => {
                let folder = path.parent().unwrap_or(path).to_owned();
                return Err(CantMake::NeedsFolder { count, folder });
            }
            To::File(path) => {
                let first = layers.iter().zip(scales);
                let job = |(layer, scale): (&'a Path, &f32)| Job {
                    layer,
                    scale: *scale,
                    path: path.clone(),
                };
                return Ok(first.map(job).collect());
            }
            To::Folder(folder) => folder,
        };
        let mut taken = HashSet::new();
        let mut jobs = Vec::with_capacity(count);
        for layer in layers {
            let title = title(view, layer);
            let name = match self.kind {
                Kind::Html | Kind::Tailwind | Kind::Css => page_name(&title, &mut taken),
                _ => file_name(&title, &mut taken),
            };
            for scale in scales {
                let is_marked = scales.len() > 1 && (*scale - 1.0).abs() > 0.001;
                let size = if is_marked {
                    format!("@{scale}x")
                } else {
                    String::new()
                };
                jobs.push(Job {
                    layer,
                    scale: *scale,
                    path: folder.join(format!("{name}{size}.{}", self.kind.ending())),
                });
            }
        }
        Ok(jobs)
    }

    /// How a picture of a layer is taken for it.
    #[must_use]
    pub fn wish(&self, scale: f32) -> Wish {
        Wish {
            scale: Some(scale),
            most: 16_000,
            behind: match self.background {
                Some(color) => Behind::Color(color),
                None if self.kind == Kind::Jpeg => Behind::Color(Color::WHITE),
                None => Behind::Nothing,
            },
            margin: 0.0,
            with_shadows: self.with_shadows,
        }
    }

    fn picture(&self, view: &View, job: &Job<'_>, look: &Look<'_>) -> Result<Made, CantMake> {
        let called = view.doc().called(job.layer);
        let wrong = |why: NoPicture| CantMake::Layer {
            called: called.clone(),
            why,
        };
        let subject = Subject::Alone(vec![job.layer.clone()]);
        let taken = view.picture(&subject, &self.wish(job.scale), look);
        let taken = taken.map_err(wrong)?;
        let format = match self.kind {
            Kind::Jpeg => Format::Jpeg(self.quality),
            Kind::Webp => Format::Webp(self.quality),
            _ => Format::Png,
        };
        let data = encode(&taken.image, format).map_err(|why| wrong(why.into()))?;
        let (w, h) = (taken.image.width(), taken.image.height());
        Ok(Made {
            path: job.path.clone(),
            data,
            what: format!("{called}, {w}×{h} pixels"),
        })
    }

    fn svg(&self, view: &View, job: &Job<'_>, look: &Look<'_>) -> Result<Made, CantMake> {
        let called = view.doc().called(job.layer);
        let layer = std::slice::from_ref(job.layer);
        match view.svg(layer, &self.wish(1.0), self.letters, look) {
            Ok(svg) => Ok(Made {
                path: job.path.clone(),
                data: svg.into_bytes(),
                what: called,
            }),
            Err(why) => Err(CantMake::Layer { called, why }),
        }
    }

    fn pdf(&self, view: &View, layers: &[Path], look: &Look<'_>) -> Result<Made, CantMake> {
        let doc = view.doc();
        let title = name_of_all(view, layers);
        let what = match layers {
            [only] => doc.called(only),
            _ => format!("{} pages", layers.len()),
        };
        let behind = self.background.map_or(Behind::Nothing, Behind::Color);
        match view.pdf(&title, layers, behind, look) {
            Ok(data) => Ok(Made {
                path: self.to.only(&title, "pdf"),
                data,
                what,
            }),
            Err(why) => Err(CantMake::Layer {
                called: match &why {
                    NoPicture::NotThere(path) => doc.called(path),
                    _ => what,
                },
                why,
            }),
        }
    }
}

#[cfg(test)]
#[path = "order_tests.rs"]
mod tests;
