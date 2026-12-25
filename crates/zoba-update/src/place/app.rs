//
//  Zoba
//  app.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Zoba.app, on a Mac.
//!
//! A Mac knows who signed an app, and only the same may change it. So before a
//! new one takes its place, macOS itself is asked whether both are from the
//! same hands.

use std::{
    env, fs,
    fs::File,
    io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use rustix::{
    fs::{CWD, RenameFlags, StatVfsMountFlags, renameat_with, statvfs},
    io::Errno,
};

use super::{New, Place, may_change, open, processor, run, starts};
use crate::{CantUpdate, Stuck};

/// What the app is called in its file.
const NAME: &str = "Zoba.app";

/// The `zoba` command in the app.
const COMMAND: &str = "Contents/Resources/bin/zoba";

/// The app that this program is part of.
#[derive(Debug)]
pub(crate) struct App {
    app: PathBuf,
    /// What is true of everything its makers signed, in the words of macOS.
    makers: String,
}

impl App {
    /// The app that a program is part of, unless it can't be changed.
    pub(crate) fn of(program: &Path) -> Result<Self, Stuck> {
        let app = app_of(program)?;
        let makers = makers(app).ok_or(Stuck::OwnBuild)?;
        Ok(Self {
            app: app.to_owned(),
            makers,
        })
    }

    /// Makes sure that an app is whole, and signed by those who signed this one.
    fn is_theirs(&self, app: &Path) -> Result<(), CantUpdate> {
        let done = run("/usr/bin/codesign", |codesign| {
            codesign
                .args(["--verify", "--deep", "--strict"])
                .arg(format!("-R={}", self.makers))
                .arg(app);
        });
        done.map(drop).map_err(CantUpdate::Unfit)
    }
}

impl Place for App {
    fn kind(&self) -> String {
        format!("macos-{}.tar.xz", chip())
    }

    fn unpack(&self, new: &New<'_>) -> Result<(), CantUpdate> {
        open("/usr/bin/tar".as_ref(), new)?;
        let app = new.room.join(NAME);
        self.is_theirs(&app)?;
        suits(&app)?;
        starts(&app.join(COMMAND), new.version)
    }

    fn put(&self, new: &New<'_>) -> Result<(), CantUpdate> {
        let app = new.room.join(NAME);
        self.is_theirs(&app)?;
        // The Dock and the Finder look at an app again when it is newer.
        File::open(&app)?.set_modified(SystemTime::now())?;
        match swap(&app, &self.app) {
            Err(Errno::XDEV) => self.put_from_afar(&app, new),
            done => done.map_err(in_the_way),
        }
    }

    fn app(&self) -> PathBuf {
        self.app.clone()
    }
}

impl App {
    /// The same from another disk, by way of a copy beside the old one.
    fn put_from_afar(&self, app: &Path, new: &New<'_>) -> Result<(), CantUpdate> {
        let beside = self
            .app
            .with_file_name(format!(".Zoba {}.app", new.version));
        let _ = fs::remove_dir_all(&beside);
        let copied = run("/usr/bin/ditto", |ditto| {
            ditto.arg(app).arg(&beside);
        });
        let done = copied
            .map_err(|why| CantUpdate::Broken(io::Error::other(why)))
            .and_then(|_| self.is_theirs(&beside))
            .and_then(|()| swap(&beside, &self.app).map_err(in_the_way));
        // It is the old one now, or what became of the copy.
        let _ = fs::remove_dir_all(&beside);
        done
    }
}

/// The app that a program is part of, when it is in a place that can be changed.
fn app_of(program: &Path) -> Result<&Path, Stuck> {
    let mut apps = program.ancestors();
    let app = apps.find(|path| path.extension().is_some_and(|own| own == "app"));
    let app = app.ok_or(Stuck::OwnBuild)?;
    // What was downloaded and never moved, macOS runs from a folder with this
    // name, where nothing can be changed.
    let is_moved = |path: &Path| path.iter().all(|part| part != "AppTranslocation");
    if !is_moved(app) {
        return Err(Stuck::NotMoved);
    }
    let disk = statvfs(app).map(|disk| disk.f_flag);
    if disk.is_ok_and(|flags| flags.contains(StatVfsMountFlags::RDONLY)) {
        return Err(Stuck::OnImage);
    }
    may_change(app.parent().unwrap_or(app))?;
    may_change(app)?;
    Ok(app)
}

/// What is true of everything that the makers of an app signed. Nothing, when
/// nobody put their name to it.
fn makers(app: &Path) -> Option<String> {
    let said = run("/usr/bin/codesign", |codesign| {
        codesign.args(["-d", "-r-"]).arg(app);
    });
    makers_in(&String::from_utf8_lossy(&said.ok()?.stdout))
}

fn makers_in(said: &str) -> Option<String> {
    let mut lines = said.lines();
    let own = lines.find_map(|line| Some(line.split_once("designated => ")?.1.trim()))?;
    // An app that is only known by what it adds up to is one of a kind.
    let is_named = own.contains("anchor") || own.contains("certificate");
    is_named.then(|| own.to_owned())
}

/// Makes sure that this macOS is new enough for an app.
fn suits(app: &Path) -> Result<(), CantUpdate> {
    let wanted = run("/usr/bin/plutil", |plutil| {
        plutil
            .args(["-extract", "LSMinimumSystemVersion", "raw", "-o", "-"])
            .arg(app.join("Contents/Info.plist"));
    });
    let own = run("/usr/bin/sw_vers", |sw_vers| {
        sw_vers.arg("-productVersion");
    });
    let [wanted, own] = [wanted, own].map(|said| said.map_err(CantUpdate::Unfit));
    let [wanted, own] = [wanted?, own?].map(|said| {
        let said = String::from_utf8_lossy(&said.stdout);
        said.trim().to_owned()
    });
    if numbers(&wanted) <= numbers(&own) {
        return Ok(());
    }
    Err(CantUpdate::Unfit(format!("it needs macOS {wanted}")))
}

/// The numbers of a version, without those at the end that say nothing.
fn numbers(version: &str) -> Vec<u32> {
    let mut numbers: Vec<_> = version
        .split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect();
    while numbers.last() == Some(&0) {
        numbers.pop();
    }
    numbers
}

/// The kind of processor this Mac has. An app for Intel also runs on the others,
/// but the one that is made for them is better there.
fn chip() -> &'static str {
    let is_apples = || {
        let said = run("/usr/sbin/sysctl", |sysctl| {
            sysctl.args(["-n", "hw.optional.arm64"]);
        });
        said.is_ok_and(|said| said.stdout.starts_with(b"1"))
    };
    if env::consts::ARCH == "x86_64" && is_apples() {
        return "arm64";
    }
    processor()
}

/// Has two folders change places.
fn swap(one: &Path, other: &Path) -> rustix::io::Result<()> {
    match renameat_with(CWD, one, CWD, other, RenameFlags::EXCHANGE) {
        Err(Errno::NOTSUP | Errno::INVAL | Errno::NOSYS) => swap_in_steps(one, other),
        done => done,
    }
}

/// The same on disks that can't do it at once.
fn swap_in_steps(one: &Path, other: &Path) -> rustix::io::Result<()> {
    let aside = one.with_added_extension("old");
    rustix::fs::rename(other, &aside)?;
    rustix::fs::rename(one, other).inspect_err(|_| {
        let _ = rustix::fs::rename(&aside, other);
    })?;
    rustix::fs::rename(&aside, one)
}

fn in_the_way(error: Errno) -> CantUpdate {
    match error {
        Errno::PERM => CantUpdate::Guarded,
        other => io::Error::from(other).into(),
    }
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
