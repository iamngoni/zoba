//
//  Zoba
//  assets.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Brings in the pictures, scripts and shaders a design names, so the new
//! file holds everything it needs.

use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
};

use zoba_file::{Asset, AssetId};

use crate::report::Report;

/// Gets files that a design names.
pub trait Fetch {
    /// The bytes of a file. `from` is a path beside the design, or an address
    /// on the web.
    ///
    /// # Errors
    ///
    /// Says why it can't be had.
    fn fetch(&self, from: &str) -> Result<Vec<u8>, String>;
}

/// Files in the folder a design is in. Nothing comes from the web.
#[derive(Clone, Debug)]
pub struct Beside(pub PathBuf);

impl Fetch for Beside {
    fn fetch(&self, from: &str) -> Result<Vec<u8>, String> {
        if from.contains("://") {
            return Err("it is on the web".to_owned());
        }
        let path = percent_decoded(from);
        fs::read(self.0.join(path)).map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => "it isn't there".to_owned(),
            _ => error.to_string(),
        })
    }
}

/// `%20` and the like, as they are in addresses.
fn percent_decoded(path: &str) -> String {
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.as_bytes();
    while let [first, more @ ..] = rest {
        let code = (*first == b'%')
            .then(|| more.first_chunk::<2>())
            .flatten()
            .and_then(|code| std::str::from_utf8(code).ok())
            .and_then(|code| u8::from_str_radix(code, 16).ok());
        if let Some(code) = code {
            bytes.push(code);
            rest = &more[2..];
        } else {
            bytes.push(*first);
            rest = more;
        }
    }
    String::from_utf8(bytes).unwrap_or_else(|_| path.to_owned())
}

/// What a file is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Use {
    Picture,
    Script,
    Shader,
}

/// Everything brought in so far.
pub(crate) struct Assets<'a> {
    fetch: &'a dyn Fetch,
    known: HashMap<(String, Use), Option<AssetId>>,
    all: Vec<Asset>,
}

impl<'a> Assets<'a> {
    pub fn new(fetch: &'a dyn Fetch) -> Self {
        Self {
            fetch,
            known: HashMap::new(),
            all: Vec::new(),
        }
    }

    pub fn into_all(self) -> Vec<Asset> {
        self.all
    }

    /// The ID a file has once it is brought in, or one that nothing has when
    /// it can't be: then the design shows that something is missing.
    pub fn bring(&mut self, from: &str, purpose: Use, report: &mut Report) -> AssetId {
        let key = (from.to_owned(), purpose);
        if let Some(known) = self.known.get(&key) {
            return known.clone().unwrap_or_else(|| missing(from));
        }
        let asset = self
            .fetch
            .fetch(from)
            .and_then(|bytes| asset(from, purpose, bytes));
        let id = match asset {
            Ok(asset) => {
                let known = |id: &AssetId| self.all.iter().find(|own| own.id == *id);
                let asset = asset.among(known);
                let id = asset.id.clone();
                if known(&id).is_none() {
                    self.all.push(asset);
                }
                Some(id)
            }
            Err(why) => {
                report.missing(from, &why);
                None
            }
        };
        self.known.insert(key, id.clone());
        id.unwrap_or_else(|| missing(from))
    }
}

fn missing(from: &str) -> AssetId {
    AssetId::for_content(file_name(from), from.as_bytes())
}

fn file_name(from: &str) -> &str {
    let path = from.split(['?', '#']).next().unwrap_or(from);
    path.rsplit('/').next().unwrap_or(path)
}

fn asset(from: &str, purpose: Use, bytes: Vec<u8>) -> Result<Asset, String> {
    let name = file_name(from);
    let text = |bytes: Vec<u8>| String::from_utf8(bytes).map_err(|_| "it isn't text".to_owned());
    match purpose {
        Use::Script => Ok(Asset::text(name, "text/javascript", &text(bytes)?)),
        Use::Shader => Ok(Asset::text(name, "x-shader/x-fragment", &text(bytes)?)),
        Use::Picture => picture(name, bytes),
    }
}

fn picture(name: &str, bytes: Vec<u8>) -> Result<Asset, String> {
    let is_svg = Path::new(name)
        .extension()
        .is_some_and(|ending| ending.eq_ignore_ascii_case("svg"));
    let start = String::from_utf8_lossy(&bytes[..bytes.len().min(1000)]).into_owned();
    if is_svg || start.contains("<svg") {
        let text = String::from_utf8(bytes).map_err(|_| "it isn't text".to_owned())?;
        return Ok(Asset::text(name, "image/svg+xml", &text));
    }
    let kind = imagesize::image_type(&bytes).map_err(|_| "it isn't a picture".to_owned())?;
    let mime = match kind {
        imagesize::ImageType::Png => "image/png",
        imagesize::ImageType::Jpeg => "image/jpeg",
        imagesize::ImageType::Webp => "image/webp",
        imagesize::ImageType::Gif => "image/gif",
        imagesize::ImageType::Bmp => "image/bmp",
        imagesize::ImageType::Ico => "image/x-icon",
        imagesize::ImageType::Tiff => "image/tiff",
        _ => return Err("it is a kind of picture Zoba can't read".to_owned()),
    };
    let size = imagesize::blob_size(&bytes).map_err(|error| error.to_string())?;
    let side = |side: usize| u32::try_from(side).map_err(|_| "it is far too large".to_owned());
    let bytes: Arc<[u8]> = bytes.into();
    Ok(Asset::picture(
        name,
        mime,
        (side(size.width)?, side(size.height)?),
        bytes,
    ))
}

#[cfg(test)]
#[path = "assets_tests.rs"]
mod tests;
