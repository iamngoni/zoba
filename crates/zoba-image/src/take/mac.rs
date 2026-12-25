//
//  Zoba
//  mac.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Has the Mac's own `sips` write pictures again.

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use super::{CantTake, MOST};

/// What to do with a picture that can't be read.
pub(super) const INSTEAD: &str = "Save it as a PNG or a JPEG";

/// The Mac's own program for pictures.
pub(super) const SIPS: &str = "/usr/bin/sips";

/// Writes a picture again: as the kind with this ending, or else as a PNG, and
/// no larger than anybody will see.
pub(super) fn again(
    bytes: &[u8],
    ending: Option<&str>,
    is_large: bool,
) -> Result<Vec<u8>, CantTake> {
    let kept = tempfile::tempdir()?;
    let from = kept.path().join("in");
    fs::write(&from, bytes)?;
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
