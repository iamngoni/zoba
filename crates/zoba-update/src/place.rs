//
//  Zoba
//  place.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The ways in which Zoba can be on a computer, and how each is updated.
//!
//! None of them leaves half of a new version behind. Either all of it takes the
//! place of the old one, or the old one stays.

#[cfg(target_os = "macos")]
mod app;
#[cfg(any(windows, test))]
mod aside;
#[cfg(any(windows, all(target_os = "macos", test)))]
mod folder;
#[cfg(any(target_os = "linux", all(unix, test)))]
mod image;
#[cfg(any(windows, all(unix, test)))]
mod installed;
#[cfg(any(target_os = "linux", all(unix, test)))]
mod prefix;

use std::{
    env, fmt,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::Arc,
};

use crate::{CantUpdate, Stuck, Version};

/// One way in which Zoba is on a computer.
pub(crate) trait Place: fmt::Debug + Send + Sync {
    /// Which file of a release goes here, such as `macos-arm64.tar.xz`.
    fn kind(&self) -> String;

    /// Takes the new version out of its file, into an empty folder, and makes
    /// sure that it works on this computer.
    ///
    /// # Errors
    ///
    /// Says why it doesn't.
    fn unpack(&self, new: &New<'_>) -> Result<(), CantUpdate>;

    /// Puts what was unpacked in the place of the old one.
    ///
    /// # Errors
    ///
    /// Says what was in the way. The old one is still there then.
    fn put(&self, new: &New<'_>) -> Result<(), CantUpdate>;

    /// What to start to have Zoba again.
    fn app(&self) -> PathBuf;

    /// Throws away what couldn't be thrown away while it was in use.
    fn tidy(&self) {}
}

/// A new version on its way in.
#[derive(Clone, Copy, Debug)]
pub(crate) struct New<'a> {
    pub(crate) version: Version,
    /// The file as it was published.
    pub(crate) file: &'a Path,
    /// The folder where it is unpacked.
    pub(crate) room: &'a Path,
}

/// The place this program is in.
///
/// # Errors
///
/// Says why it can't be updated there.
pub(crate) fn here() -> Result<Arc<dyn Place>, Stuck> {
    let program = env::current_exe().and_then(|own| own.canonicalize());
    let program = program.map_err(|_| Stuck::OwnBuild)?;
    #[cfg(target_os = "macos")]
    return Ok(Arc::new(app::App::of(&program)?));
    #[cfg(target_os = "linux")]
    return match zoba_linux::own_image() {
        Some(image) => Ok(Arc::new(image::Image::of(&image)?)),
        None => Ok(Arc::new(prefix::Prefix::of(&program)?)),
    };
    #[cfg(windows)]
    return if installed::Installed::is(&program) {
        Ok(Arc::new(installed::Installed::of(&program)?))
    } else {
        Ok(Arc::new(folder::Folder::of(&program)?))
    };
}

/// The kind of processor, as the names of files say it.
fn processor() -> &'static str {
    match env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        other => other,
    }
}

/// Runs a program to its end, without a window.
///
/// # Errors
///
/// Says what it said when it failed.
fn run(program: impl AsRef<Path>, how: impl FnOnce(&mut Command)) -> Result<Output, String> {
    let program = program.as_ref();
    let mut command = Command::new(program);
    command.stdin(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(
        &mut command,
        // CREATE_NO_WINDOW
        0x0800_0000,
    );
    how(&mut command);
    let name = program.file_name().unwrap_or_default().display();
    let done = command
        .output()
        .map_err(|error| format!("{name} can't be started: {error}"))?;
    if done.status.success() {
        return Ok(done);
    }
    let said = [&done.stderr, &done.stdout].map(|said| String::from_utf8_lossy(said));
    let said = said
        .iter()
        .map(|said| said.trim())
        .find(|said| !said.is_empty());
    Err(match said {
        Some(said) => format!("{name} says: {said}"),
        None => format!("{name} went wrong: {}", done.status),
    })
}

/// Makes sure that a new `zoba` command starts here, and that it is the version
/// it came as.
fn starts(command: &Path, version: Version) -> Result<(), CantUpdate> {
    let said = run(command, |command| {
        command.arg("--version");
    });
    let said = said.map_err(CantUpdate::Unfit)?;
    let said = String::from_utf8_lossy(&said.stdout).trim().to_owned();
    if said == format!("zoba {version}") {
        return Ok(());
    }
    Err(CantUpdate::Unfit(format!("it says that it is \"{said}\"")))
}

/// Opens a packed file into a folder, with the `tar` every system has.
fn open(tar: &Path, new: &New<'_>) -> Result<(), CantUpdate> {
    let done = run(tar, |tar| {
        tar.arg("-xf").arg(new.file).arg("-C").arg(new.room);
    });
    done.map(drop)
        .map_err(|why| CantUpdate::Broken(std::io::Error::other(why)))
}

/// Whether this user may change what is in a folder.
#[cfg(unix)]
fn may_change(folder: &Path) -> Result<(), Stuck> {
    use rustix::fs::{Access, access};
    access(folder, Access::WRITE_OK | Access::EXEC_OK)
        .map_err(|_| Stuck::NotAllowed(folder.to_owned()))
}

/// Whether this user may change what is in a folder. Only trying tells on
/// Windows.
#[cfg(windows)]
fn may_change(folder: &Path) -> Result<(), Stuck> {
    let probe = folder.join("zoba-may-write.tmp");
    std::fs::write(&probe, "")
        .and_then(|()| std::fs::remove_file(&probe))
        .map_err(|_| Stuck::NotAllowed(folder.to_owned()))
}

#[cfg(test)]
#[path = "place_tests.rs"]
mod tests;
