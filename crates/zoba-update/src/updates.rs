//
//  Zoba
//  updates.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What there is to know about newer versions, and to do about them.
//!
//! Looking, fetching and putting in place each take a while, and wait for the
//! network or the disk. So none of this belongs on the thread that draws.

use std::{
    fs::{self, File, TryLockError},
    io,
    ops::ControlFlow,
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use crate::{
    CantUpdate, Stuck, Version,
    keys::Keys,
    list::{List, Sum},
    net::{Progress, Releases, Tell, sum_of},
    news::{self, News},
    place::{self, New, Place},
    room::whole,
};

/// Where releases are published. What tries all of this out before a release is
/// built with another place, and with a key of its own.
const PUBLISHED: &str = match option_env!("ZOBA_UPDATES_AT") {
    Some(own) => own,
    None => "https://github.com/iamngoni/zoba/releases",
};

/// The keys that sign releases.
const SIGNERS: &str = match option_env!("ZOBA_UPDATES_KEYS") {
    Some(own) => own,
    None => include_str!("../keys/releases.pem"),
};

/// Whether this is one that people download, and not one that somebody built
/// for themselves. Only those look for newer ones by themselves.
pub const IS_RELEASED: bool = option_env!("ZOBA_RELEASED").is_some();

/// The folder in Zoba's own where updates arrive.
const FOLDER: &str = "Updates";

/// The file of a release that says what is new in it, after the version.
const NEWS: &str = "news.json";

/// How long somebody may be busy there before it counts. A program that is just
/// being started holds on to everything Zoba has open, for an instant.
const MOMENT: Duration = Duration::from_millis(500);

/// Says that a version was tried and didn't work here, and why.
const REFUSED: &str = "refused";

/// A version that is newer than this one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Newer {
    version: Version,
    /// Its file for here, or why there is none that can take the place of this
    /// Zoba.
    file: Result<(String, Sum), Stuck>,
    news: Vec<News>,
}

impl Newer {
    /// Which one it is.
    #[must_use]
    pub const fn version(&self) -> Version {
        self.version
    }

    /// Why it can't take the place of this Zoba by itself, if so.
    #[must_use]
    pub fn stuck(&self) -> Option<&Stuck> {
        self.file.as_ref().err()
    }

    /// What is new in it and in those before it, the newest first. Nothing when
    /// that didn't arrive.
    #[must_use]
    pub fn news(&self) -> &[News] {
        &self.news
    }
}

/// Finds newer versions and gets them ready.
#[derive(Clone, Debug)]
pub struct Updates {
    own: Version,
    releases: Releases,
    signers: Keys,
    /// Where they arrive.
    folder: PathBuf,
    place: Result<Arc<dyn Place>, Stuck>,
}

impl Updates {
    /// For the Zoba that this program is, which keeps its things in this folder.
    #[must_use]
    pub fn here(data: &Path) -> Self {
        Self {
            own: Version::OWN,
            releases: Releases::new(PUBLISHED),
            signers: Keys::read(SIGNERS),
            folder: data.join(FOLDER),
            place: if IS_RELEASED {
                place::here()
            } else {
                Err(Stuck::OwnBuild)
            },
        }
    }

    /// For another Zoba, which tests look after.
    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn with(
        own: Version,
        releases: Releases,
        signers: Keys,
        data: &Path,
        place: Result<Arc<dyn Place>, Stuck>,
    ) -> Self {
        Self {
            own,
            releases,
            signers,
            folder: data.join(FOLDER),
            place,
        }
    }

    /// Whether somebody built this Zoba for themselves. Nobody but them knows
    /// what is different about it, so it only looks when it is asked to.
    #[must_use]
    pub const fn is_own_build(&self) -> bool {
        matches!(self.place, Err(Stuck::OwnBuild))
    }

    /// Throws away what is left of the last update. It couldn't go while the
    /// Zoba before this one was still running.
    pub fn tidy(&self) {
        // Somebody may be busy there.
        let Ok(_lock) = self.lock() else { return };
        if let Ok(place) = &self.place {
            place.tidy();
        }
        let _ = fs::remove_dir_all(self.room());
        for entry in fs::read_dir(&self.folder).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let version = name.to_str().and_then(version_in);
            if version.is_some_and(|version| version <= self.own) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    /// Whether something of a newer version is here already, so that it is
    /// worth looking again soon.
    #[must_use]
    pub fn has_begun(&self) -> bool {
        let all = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let mut names = all.map(|entry| entry.file_name());
        names.any(|name| {
            let version = name.to_str().and_then(version_in);
            version.is_some_and(|version| version > self.own)
        })
    }

    /// Asks which version is the newest. Nothing means that this one is.
    ///
    /// # Errors
    ///
    /// Says why nobody knows.
    pub fn look(&self) -> Result<Option<Newer>, CantUpdate> {
        let list = match self.newest() {
            // A release may have come out between the list and its signature.
            Err(CantUpdate::NotSigned) => self.newest()?,
            list => list?,
        };
        let version = list.version();
        self.forget_others(version);
        if version <= self.own {
            return Ok(None);
        }
        let file = self.place.clone().and_then(|place| {
            let file = list.file(&place.kind());
            file.ok_or(Stuck::NothingHere(version))
        });
        let news = self.news(&list);
        Ok(Some(Newer {
            version,
            file,
            news,
        }))
    }

    /// What a release says about itself. A newer version doesn't have to wait
    /// for that, so nothing is wrong when it can't be read.
    fn news(&self, list: &List) -> Vec<News> {
        let version = list.version();
        let own = list.file(NEWS);
        let own = own.and_then(|(name, sum)| self.releases.glance(version, (&name, sum)).ok());
        let news = own.map_or_default(|bytes| news::read(&bytes));
        // It isn't about this one otherwise.
        let is_it = news.first().is_some_and(|own| own.version == version);
        if is_it { news } else { Vec::new() }
    }

    /// The list of the newest release, when it is signed.
    fn newest(&self) -> Result<List, CantUpdate> {
        let (list, signature) = self.releases.newest()?;
        if !self.signers.signed(&list, &signature) {
            return Err(CantUpdate::NotSigned);
        }
        Ok(List::read(&String::from_utf8_lossy(&list))?)
    }

    /// Fetches a newer version, and gets it ready to take the place of this one.
    /// What arrived of it before isn't fetched again.
    ///
    /// # Errors
    ///
    /// Says what went wrong. When that is that it doesn't work on this computer,
    /// it is remembered.
    pub fn prepare(&self, newer: &Newer, tell: &mut Tell<'_>) -> Result<Ready, CantUpdate> {
        let place = Arc::clone(self.place.as_ref().map_err(Clone::clone)?);
        let (name, sum) = newer.file.as_ref().map_err(Clone::clone)?;
        let lock = self.lock()?;
        let file = self.folder.join(name);
        let version = newer.version;
        self.releases.file(version, (name, *sum), &file, tell)?;
        let ready = Ready {
            version,
            sum: *sum,
            whole: self.unpack(&*place, version, &file)?,
            file,
            room: self.room(),
            place,
            _lock: lock,
        };
        let _ = fs::remove_file(self.folder.join(REFUSED));
        Ok(ready)
    }

    /// Unpacks a version, and says what all of it adds up to.
    fn unpack(&self, place: &dyn Place, version: Version, file: &Path) -> Result<Sum, CantUpdate> {
        let room = self.room();
        match fs::remove_dir_all(&room) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
            _ => fs::create_dir_all(&room)?,
        }
        let new = New {
            version,
            file,
            room: &room,
        };
        place.unpack(&new).inspect_err(|error| {
            let _ = fs::remove_dir_all(&room);
            if let CantUpdate::Unfit(why) = error {
                let _ = fs::write(self.folder.join(REFUSED), format!("{version}\n{why}"));
                let _ = fs::remove_file(file);
            }
        })?;
        Ok(whole(&room)?)
    }

    /// Why a version isn't worth another try, when it was tried here and didn't
    /// work.
    #[must_use]
    pub fn refused(&self, newer: &Newer) -> Option<Stuck> {
        let text = fs::read_to_string(self.folder.join(REFUSED)).ok()?;
        let (version, why) = text.split_once('\n')?;
        let is_it = Version::read(version) == Some(newer.version);
        is_it.then(|| Stuck::Unfit(newer.version, why.to_owned()))
    }

    /// Throws away what arrived of versions that aren't the newest any more. One
    /// that was withdrawn is among them.
    fn forget_others(&self, newest: Version) {
        let Ok(_lock) = self.lock() else { return };
        for entry in fs::read_dir(&self.folder).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let version = name.to_str().and_then(version_in);
            if version.is_some_and(|version| version != newest) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    fn room(&self) -> PathBuf {
        self.folder.join("room")
    }

    /// Makes sure that only one Zoba is at it, for as long as this is held.
    fn lock(&self) -> Result<File, CantUpdate> {
        fs::create_dir_all(&self.folder)?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.folder.join("lock"))?;
        let since = Instant::now();
        loop {
            match lock.try_lock() {
                Ok(()) => return Ok(lock),
                Err(TryLockError::WouldBlock) if since.elapsed() < MOMENT => {
                    thread::sleep(MOMENT / 25);
                }
                Err(TryLockError::WouldBlock) => return Err(CantUpdate::Busy),
                Err(TryLockError::Error(error)) => return Err(error.into()),
            }
        }
    }
}

/// A version that waits to take the place of this one.
#[derive(Debug)]
pub struct Ready {
    version: Version,
    file: PathBuf,
    sum: Sum,
    room: PathBuf,
    /// What everything in the room added up to when it was unpacked.
    whole: Sum,
    place: Arc<dyn Place>,
    /// Nobody else may touch any of it.
    _lock: File,
}

impl Ready {
    /// Which one it is.
    #[must_use]
    pub const fn version(&self) -> Version {
        self.version
    }

    /// Puts it in the place of this Zoba, which goes on running until it ends.
    /// Says what to start after that.
    ///
    /// # Errors
    ///
    /// Says what was in the way. This Zoba is still there then.
    pub fn put(self) -> Result<PathBuf, CantUpdate> {
        // It may have waited for days.
        if sum_of(&self.file)? != self.sum || whole(&self.room)? != self.whole {
            return Err(CantUpdate::Damaged);
        }
        self.place.put(&New {
            version: self.version,
            file: &self.file,
            room: &self.room,
        })?;
        // Nobody needs it any more.
        let _ = fs::remove_file(&self.file);
        Ok(self.place.app())
    }
}

/// The version that a file here belongs to, whole or not.
fn version_in(name: &str) -> Option<Version> {
    let (version, _) = name.strip_prefix("Zoba-")?.split_once('-')?;
    Version::read(version)
}

/// For whoever doesn't want to hear how far it is.
pub fn quietly(_: Progress) -> ControlFlow<()> {
    ControlFlow::Continue(())
}

#[cfg(test)]
#[path = "updates_tests.rs"]
mod tests;
