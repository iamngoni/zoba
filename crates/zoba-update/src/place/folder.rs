//
//  Zoba
//  folder.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Zoba out of the zip for Windows, in a folder that somebody chose.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

use super::{New, Place, aside::Aside, may_change, open, processor, starts};
use crate::{CantUpdate, Stuck, room};

/// What the folder is called in the zip.
const NAME: &str = "Zoba";

/// The folder with the programs, whatever it is called.
#[derive(Debug)]
pub(crate) struct Folder(PathBuf);

impl Folder {
    /// The one a program is in, when it looks like what is in the zip.
    pub(crate) fn of(program: &Path) -> Result<Self, Stuck> {
        let folder = program.parent().ok_or(Stuck::OwnBuild)?;
        let has = |name: &str| folder.join(name).is_file();
        if !["zoba.exe", "zoba-app.exe", "LICENSE"].into_iter().all(has) {
            return Err(Stuck::OwnBuild);
        }
        may_change(folder)?;
        Ok(Self(folder.to_owned()))
    }

    /// Moves every file of the new version here. What has its name goes aside.
    fn fill(&self, from: &Path, aside: &mut Aside, came: &mut Vec<PathBuf>) -> io::Result<()> {
        for way in room::files(from)? {
            let own = self.0.join(&way);
            if own.exists() {
                aside.put(&own)?;
            } else {
                fs::create_dir_all(own.parent().unwrap_or(&self.0))?;
                came.push(own.clone());
            }
            let new = from.join(way);
            // Another disk only takes copies.
            fs::rename(&new, &own).or_else(|_| fs::copy(&new, &own).map(drop))?;
        }
        Ok(())
    }
}

impl Place for Folder {
    fn kind(&self) -> String {
        format!("windows-{}.zip", processor())
    }

    fn unpack(&self, new: &New<'_>) -> Result<(), CantUpdate> {
        open(&tar(), new)?;
        starts(&new.room.join(NAME).join("zoba.exe"), new.version)
    }

    fn put(&self, new: &New<'_>) -> Result<(), CantUpdate> {
        let (mut aside, mut came) = (Aside::default(), Vec::new());
        let done = self
            .fill(&new.room.join(NAME), &mut aside, &mut came)
            .map_err(CantUpdate::from)
            .and_then(|()| starts(&self.0.join("zoba.exe"), new.version));
        if done.is_err() {
            for own in came {
                let _ = fs::remove_file(own);
            }
            aside.back();
        }
        Aside::tidy(&self.0);
        done
    }

    fn app(&self) -> PathBuf {
        self.0.join("zoba-app.exe")
    }

    fn tidy(&self) {
        Aside::tidy(&self.0);
    }
}

/// Windows has a `tar` that opens zips, and so does a Mac. Others that are named
/// the same may come first on the path, and don't.
fn tar() -> PathBuf {
    let system = env::var_os("SystemRoot").map(PathBuf::from);
    let own = system.map(|system| system.join("System32").join("tar.exe"));
    own.unwrap_or_else(|| "tar".into())
}

#[cfg(test)]
#[path = "folder_tests.rs"]
mod tests;
