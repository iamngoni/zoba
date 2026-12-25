//
//  Zoba
//  installed.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Zoba as its installer put it on Windows.
//!
//! The new installer does the work, because it also knows about the Start menu,
//! the kinds of files and how to take Zoba off again. It can't write over
//! programs that run, and people's agents may be running some all day. So those
//! go on under another name, and it finds copies that nobody uses.

use std::{
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
};

use super::{New, Place, aside::Aside, may_change, processor, run, starts};
use crate::{CantUpdate, Stuck};

/// What the installer leaves for taking Zoba off again.
const UNINSTALLER: &str = "unins000.exe";

/// How to have it do its work without a word, and without closing anything.
const QUIETLY: [&str; 4] = [
    "/VERYSILENT",
    "/SUPPRESSMSGBOXES",
    "/NORESTART",
    "/NOCLOSEAPPLICATIONS",
];

/// The folder with the programs.
#[derive(Debug)]
pub(crate) struct Installed(PathBuf);

impl Installed {
    /// Whether an installer put a program where it is.
    pub(crate) fn is(program: &Path) -> bool {
        program.with_file_name(UNINSTALLER).is_file()
    }

    pub(crate) fn of(program: &Path) -> Result<Self, Stuck> {
        let folder = program.parent().ok_or(Stuck::OwnBuild)?;
        may_change(folder)?;
        Ok(Self(folder.to_owned()))
    }

    /// Puts copies of everything that runs, or can run, in its own place.
    fn free(&self, aside: &mut Aside) -> io::Result<()> {
        for entry in fs::read_dir(&self.0)? {
            let own = entry?.path();
            let ending = own.extension().and_then(OsStr::to_str);
            let is_code = ending.is_some_and(|own| matches!(own, "exe" | "dll"));
            let name = own.file_name().and_then(OsStr::to_str);
            if is_code && name.is_some_and(|name| !name.starts_with("unins")) {
                let there = aside.put(&own)?;
                fs::copy(there, &own)?;
            }
        }
        Ok(())
    }
}

impl Place for Installed {
    fn kind(&self) -> String {
        format!("windows-{}-setup.exe", processor())
    }

    /// What is in an installer only comes out where it belongs.
    fn unpack(&self, _: &New<'_>) -> Result<(), CantUpdate> {
        Ok(())
    }

    fn put(&self, new: &New<'_>) -> Result<(), CantUpdate> {
        let mut aside = Aside::default();
        let install = || {
            let mut log = std::ffi::OsString::from("/LOG=");
            log.push(new.room.join("setup.log"));
            let done = run(new.file, |setup| {
                setup.args(QUIETLY).arg(log);
            });
            done.map_err(|why| CantUpdate::Broken(io::Error::other(why)))
        };
        let done = self
            .free(&mut aside)
            .map_err(CantUpdate::from)
            .and_then(|()| install())
            .and_then(|_| starts(&self.0.join("zoba.exe"), new.version));
        if done.is_err() {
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

#[cfg(test)]
#[path = "installed_tests.rs"]
mod tests;
