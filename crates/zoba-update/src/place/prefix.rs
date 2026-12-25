//
//  Zoba
//  prefix.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Zoba in `~/.local`, or wherever else install.sh put it on Linux.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use super::{New, Place, may_change, open, processor, run, starts};
use crate::{CantUpdate, Stuck};

/// The folder that has Zoba's `bin` and `share`.
#[derive(Debug)]
pub(crate) struct Prefix(PathBuf);

impl Prefix {
    /// The one a program was installed in.
    pub(crate) fn of(program: &Path) -> Result<Self, Stuck> {
        let bin = program.parent().filter(|bin| bin.ends_with("bin"));
        let bin = bin.ok_or(Stuck::OwnBuild)?;
        let prefix = bin.parent().ok_or(Stuck::OwnBuild)?;
        // It is in the folder that was downloaded, and runs from there.
        if prefix.join("install.sh").is_file() {
            return Err(Stuck::NotInstalled(prefix.to_owned()));
        }
        if !prefix.join("share/applications/zoba.desktop").is_file() {
            return Err(Stuck::OwnBuild);
        }
        may_change(bin)?;
        Ok(Self(prefix.to_owned()))
    }

    /// The new version, as it is in its file.
    fn unpacked(new: &New<'_>) -> PathBuf {
        let name = format!("Zoba-{}-linux-{}", new.version, processor());
        new.room.join(name)
    }

    /// Each program, and where it is kept until the new one works.
    fn programs(&self) -> [(PathBuf, PathBuf); 2] {
        let bin = self.0.join("bin");
        ["zoba", "zoba-app"].map(|name| (bin.join(name), bin.join(format!(".{name}.old"))))
    }
}

impl Place for Prefix {
    fn kind(&self) -> String {
        format!("linux-{}.tar.gz", processor())
    }

    fn unpack(&self, new: &New<'_>) -> Result<(), CantUpdate> {
        open("tar".as_ref(), new)?;
        starts(&Self::unpacked(new).join("bin/zoba"), new.version)
    }

    fn put(&self, new: &New<'_>) -> Result<(), CantUpdate> {
        let programs = self.programs();
        for (own, kept) in &programs {
            keep(own, kept)?;
        }
        // It knows best what belongs where, and moves every file in one go.
        let done = run("/bin/sh", |sh| {
            let install = Self::unpacked(new).join("install.sh");
            sh.arg(install).env("ZOBA_PREFIX", &self.0);
        });
        let done = done.map_err(|why| CantUpdate::Broken(io::Error::other(why)));
        let done = done.and_then(|_| starts(&programs[0].0, new.version));
        for (own, kept) in &programs {
            // Where the old one never left, both names stay after this.
            if done.is_ok() || fs::rename(kept, own).is_ok() {
                let _ = fs::remove_file(kept);
            }
        }
        done
    }

    fn app(&self) -> PathBuf {
        self.0.join("bin/zoba-app")
    }

    fn tidy(&self) {
        for (_, kept) in self.programs() {
            let _ = fs::remove_file(kept);
        }
    }
}

/// Keeps a program under another name, too. Disks that know no links get a copy.
fn keep(own: &Path, kept: &Path) -> io::Result<()> {
    let _ = fs::remove_file(kept);
    fs::hard_link(own, kept).or_else(|_| fs::copy(own, kept).map(drop))
}

#[cfg(test)]
#[path = "prefix_tests.rs"]
mod tests;
