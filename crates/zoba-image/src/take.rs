//
//  Zoba
//  take.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Takes in pictures of every kind the Mac can read.
//!
//! A design keeps its pictures in its file, so they are kept as they are
//! unless nothing here can draw them, or they are far larger than anybody
//! will see. The Mac's own `sips` does that work.

use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use imagesize::ImageType;
use thiserror::Error;

/// How many pixels the longest side can have. A window on a large screen has
/// about as many.
const MOST: usize = 4_096;

/// The Mac's own program for pictures.
const SIPS: &str = "/usr/bin/sips";

/// Why a picture can't be taken in.
#[derive(Debug, Error)]
pub enum CantTake {
    /// It is damaged, or something else.
    #[error("it isn't a picture Zoba can read")]
    Unknown,
    /// It is an SVG with a mistake in it.
    #[error("the SVG can't be read: {0}")]
    Svg(String),
    /// The work on it can't be done.
    #[error("it can't be worked on: {0}")]
    Disk(#[from] io::Error),
}

/// Gives a picture back as something a design can have: as it is when that is
/// possible, else as a PNG, and never larger than anybody will see.
///
/// # Errors
///
/// Says when it isn't a picture.
pub fn take_in(bytes: Vec<u8>) -> Result<Vec<u8>, CantTake> {
    let start = String::from_utf8_lossy(&bytes[..bytes.len().min(1_000)]);
    if start.contains("<svg") {
        return Ok(bytes);
    }
    let kind = imagesize::image_type(&bytes).ok();
    let ending = match kind {
        Some(ImageType::Png) => Some("png"),
        Some(ImageType::Jpeg) => Some("jpg"),
        Some(ImageType::Webp | ImageType::Gif | ImageType::Bmp | ImageType::Ico) => {
            // These are small, or can't be written again.
            return Ok(bytes);
        }
        _ => None,
    };
    let size = imagesize::blob_size(&bytes).ok();
    let is_large = size.is_none_or(|size| size.width.max(size.height) > MOST);
    if ending.is_some() && !is_large {
        return Ok(bytes);
    }
    let kept = tempfile::tempdir()?;
    let from = kept.path().join("in");
    fs::write(&from, &bytes)?;
    let to = kept.path().join(format!("out.{}", ending.unwrap_or("png")));
    work(&from, &to, ending.is_none(), is_large)
}

fn work(from: &Path, to: &PathBuf, is_other: bool, is_large: bool) -> Result<Vec<u8>, CantTake> {
    let mut sips = Command::new(SIPS);
    if is_other {
        sips.args(["-s", "format", "png"]);
    } else {
        sips.args(["-s", "formatOptions", "90"]);
    }
    if is_large && longest(from)? > MOST {
        sips.arg("-Z").arg(MOST.to_string());
    }
    let done = sips
        .arg(from)
        .arg("--out")
        .arg(to)
        .stdin(Stdio::null())
        .output()?;
    if !done.status.success() || !to.is_file() {
        return Err(CantTake::Unknown);
    }
    Ok(fs::read(to)?)
}

/// How long the longest side of a picture is, which `sips` knows of every
/// kind it can read.
fn longest(path: &Path) -> Result<usize, CantTake> {
    let done = Command::new(SIPS)
        .args(["-g", "pixelWidth", "-g", "pixelHeight"])
        .arg(path)
        .stdin(Stdio::null())
        .output()?;
    let said = String::from_utf8_lossy(&done.stdout);
    let sides = said
        .lines()
        .filter_map(|line| line.rsplit_once(": ")?.1.trim().parse::<usize>().ok());
    sides.max().ok_or(CantTake::Unknown)
}

#[cfg(test)]
#[path = "take_tests.rs"]
mod tests;
