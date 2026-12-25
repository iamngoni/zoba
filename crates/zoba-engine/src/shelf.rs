//
//  Zoba
//  shelf.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Whole versions of a design, kept small: packed, and with every picture
//! stored once however many versions show it.

use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use sha2::{Digest, Sha256};
use thiserror::Error;
use zoba_doc::Document;
use zoba_file::{Asset, AssetData, NotZob};

use crate::disk::patiently;

/// The most a version may unpack to, so a damaged file can't fill the memory.
const MOST: u64 = 2 << 30;

/// Why a version couldn't be read.
#[derive(Debug, Error)]
pub(crate) enum Unreadable {
    #[error(transparent)]
    Disk(#[from] io::Error),
    #[error(transparent)]
    NotZob(#[from] NotZob),
}

/// A folder that keeps pictures once, under a name made from their content.
#[derive(Clone, Debug)]
pub(crate) struct Shelf {
    pictures: PathBuf,
}

impl Shelf {
    /// The shelf in a design's folder.
    pub fn in_folder(folder: &Path) -> Self {
        Self {
            pictures: folder.join("Pictures"),
        }
    }

    /// Puts a picture on the shelf, and gives what to write down instead. If
    /// that fails, the picture is written down whole, so it is never lost.
    pub fn keep(&self, asset: &Asset) -> Asset {
        let mut asset = asset.clone();
        if let AssetData::Bytes(bytes) = &asset.data {
            let name = format!("{}.{}", digest(bytes), ending(&asset.mime));
            if self.put(&name, bytes).is_ok() {
                asset.data = AssetData::Stored(name.into());
            }
        }
        asset
    }

    fn put(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        let path = self.pictures.join(name);
        if fs::metadata(&path).is_ok_and(|there| there.len() == bytes.len() as u64) {
            return Ok(());
        }
        fs::create_dir_all(&self.pictures)?;
        write_whole(&path, bytes)
    }

    /// Takes a picture from the shelf again. One that isn't there stays a
    /// name, and is drawn as missing.
    pub fn restore(&self, mut asset: Asset) -> Asset {
        if let AssetData::Stored(name) = &asset.data
            && is_a_name(name)
            && let Ok(bytes) = fs::read(self.pictures.join(&**name))
        {
            asset.data = AssetData::Bytes(bytes.into());
        }
        asset
    }

    /// Writes a whole version to a file. Gives the names of its pictures.
    pub fn write_version(&self, path: &Path, doc: &Document) -> io::Result<Vec<String>> {
        let mut file = doc.to_file(|_| true);
        let mut pictures = Vec::new();
        for asset in &mut file.assets {
            *asset = self.keep(asset);
            if let AssetData::Stored(name) = &asset.data {
                pictures.push(name.to_string());
            }
        }
        write_whole(path, &pack(zoba_file::write(&file).as_bytes())?)?;
        Ok(pictures)
    }

    /// Reads a whole version again.
    pub fn read_version(&self, path: &Path) -> Result<Document, Unreadable> {
        let text = unpack(File::open(path)?)?;
        let mut file = zoba_file::read(&text)?.file;
        for asset in &mut file.assets {
            *asset = self.restore(asset.clone());
        }
        Ok(Document::from_file(file))
    }

    /// The pictures on the shelf, by name.
    pub fn names(&self) -> Vec<String> {
        let Ok(all) = fs::read_dir(&self.pictures) else {
            return Vec::new();
        };
        all.flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| is_a_name(name))
            .collect()
    }

    /// Throws a picture away.
    pub fn discard(&self, name: &str) -> io::Result<()> {
        fs::remove_file(self.pictures.join(name))
    }

    /// Removes the pictures that were being written when Zoba stopped.
    pub fn sweep(&self) -> io::Result<()> {
        if self.pictures.exists() {
            sweep(&self.pictures, "")?;
        }
        Ok(())
    }
}

/// The names of the pictures that some text refers to.
pub(crate) fn pictures_in(text: &str) -> impl Iterator<Item = &str> {
    text.split(r#""stored":""#)
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
}

/// A name made from what something holds.
pub(crate) fn digest(bytes: &[u8]) -> String {
    use std::fmt::Write as _;

    let mut name = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        // Writing to text can't fail.
        let _ = write!(name, "{byte:02x}");
    }
    name
}

/// What a kind of picture's file name ends in.
fn ending(mime: &str) -> &str {
    let kind = mime.rsplit('/').next().unwrap_or_default();
    match kind {
        "jpeg" => "jpg",
        "svg+xml" => "svg",
        kind if !kind.is_empty() && kind.bytes().all(|b| b.is_ascii_alphanumeric()) => kind,
        _ => "bin",
    }
}

/// Whether this could be a picture's name, rather than the way to some other
/// file.
fn is_a_name(name: &str) -> bool {
    name.split_once('.').is_some_and(|(digest, ending)| {
        digest.len() == 64
            && digest.bytes().all(|b| b.is_ascii_hexdigit())
            && !ending.is_empty()
            && ending.bytes().all(|b| b.is_ascii_alphanumeric())
    })
}

/// Packs some bytes. Fast, because it happens often.
pub(crate) fn pack(bytes: &[u8]) -> io::Result<Vec<u8>> {
    let mut packed = GzEncoder::new(Vec::new(), Compression::fast());
    packed.write_all(bytes)?;
    packed.finish()
}

/// Unpacks text. Damaged letters are kept as they can be.
pub(crate) fn unpack(packed: impl Read) -> io::Result<String> {
    let mut bytes = Vec::new();
    GzDecoder::new(packed).take(MOST).read_to_end(&mut bytes)?;
    Ok(text(bytes))
}

/// Bytes as text, without losing the rest over one damaged letter.
pub(crate) fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes)
        .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())
}

/// What a file is called while it is being written: as it will be, and then
/// this.
pub(crate) fn part_ending() -> String {
    format!("{:08x}.part", fastrand::u32(..))
}

/// Removes what was being written in a folder when Zoba stopped, for files
/// whose names start like this.
pub(crate) fn sweep(folder: &Path, start: &str) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name();
        let rest = name.to_str().and_then(|name| name.strip_prefix(start));
        let digits = rest
            .and_then(|rest| rest.strip_suffix(".part"))
            .and_then(|rest| rest.rsplit('.').next());
        if digits.is_some_and(|it| it.len() == 8 && it.bytes().all(|b| b.is_ascii_hexdigit())) {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

/// Writes a file in one go: either all of it is there, or none.
pub(crate) fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let beside = path.with_added_extension(part_ending());
    let written = fs::write(&beside, bytes).and_then(|()| patiently(|| fs::rename(&beside, path)));
    if written.is_err() {
        // What is left of it is of no use, and may be in the way of others.
        let _ = fs::remove_file(&beside);
    }
    written
}

#[cfg(test)]
#[path = "shelf_tests.rs"]
mod tests;
