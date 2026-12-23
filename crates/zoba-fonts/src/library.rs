//
//  Zoba
//  library.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Keeps the fonts that have been fetched, and fetches the others.

use std::{
    fs, io,
    path::{Path, PathBuf},
    process,
    sync::{Arc, PoisonError, RwLock, RwLockReadGuard},
    thread,
    time::{Duration, SystemTime},
};

use zoba_draw::{FontSource, Fonts, Supply, WeakFonts};

use crate::{
    list::{Family, List, from_google},
    queue::Queue,
    site::{CantFetch, Fetcher, File, Site, is_font},
};

/// How many families are fetched at once.
const HANDS: usize = 4;

/// How long the list of families is good for.
const LIST_AGE: Duration = Duration::from_hours(24 * 30);

/// How long to wait before trying again without a network. It doubles until it
/// is as long as `PATIENCE.1`.
const PATIENCE: (Duration, Duration) = (Duration::from_secs(10), Duration::from_mins(10));

/// The file the newest list of families is kept in.
const LIST: &str = "families.txt";

/// Something to do in the background.
#[derive(Clone, Debug)]
enum Job {
    /// Fetch a family. The first name is what the design calls it.
    Fetch(Arc<str>, Arc<str>),
    /// Nobody knows this one, but a newer list might.
    LookAgain(Arc<str>),
}

struct Shared {
    folder: PathBuf,
    list: RwLock<List>,
    fetcher: Fetcher,
    /// How long to wait before trying again.
    patience: (Duration, Duration),
}

/// All the fonts Zoba can use. Clones share them.
#[derive(Clone)]
pub struct Library {
    fonts: Fonts,
    shared: Arc<Shared>,
}

impl Library {
    /// The fonts kept in a folder, with Google's fetched into it when they are
    /// wanted.
    #[must_use]
    pub fn open(folder: impl Into<PathBuf>) -> Self {
        Self::with(folder.into(), Site::default(), PATIENCE)
    }

    /// The same from another site, for tests and mirrors.
    #[must_use]
    pub fn open_from(folder: impl Into<PathBuf>, site: Site) -> Self {
        Self::with(folder.into(), site, PATIENCE)
    }

    fn with(folder: PathBuf, site: Site, patience: (Duration, Duration)) -> Self {
        let newest = fs::read_to_string(folder.join(LIST)).map(|text| List::read(&text));
        let list = newest
            .ok()
            .filter(|list| list.families().len() > 1000)
            .unwrap_or_else(List::built_in);
        let shared = Arc::new(Shared {
            folder,
            list: RwLock::new(list),
            fetcher: Fetcher::new(site),
            patience,
        });
        let queue = Arc::new(Queue::default());
        let fonts = Fonts::new(Source {
            shared: shared.clone(),
            queue: queue.clone(),
        });
        for _ in 0..HANDS {
            let hand = Hand {
                shared: shared.clone(),
                fonts: fonts.downgrade(),
                queue: queue.clone(),
            };
            // Without a thread the fonts on this Mac still work.
            let _ = thread::Builder::new()
                .name("fonts".to_owned())
                .spawn(move || hand.work());
        }
        Self { fonts, shared }
    }

    /// The typefaces, for drawing.
    #[must_use]
    pub fn fonts(&self) -> &Fonts {
        &self.fonts
    }

    /// Families whose names or kind match some words, best first. Without
    /// words, the most used ones.
    #[must_use]
    pub fn search(&self, words: &str, most: usize) -> Vec<Family> {
        self.shared.list().search(words, most)
    }

    /// The exact name of one of Google's families, however it is written.
    #[must_use]
    pub fn name(&self, asked: &str) -> Option<Arc<str>> {
        self.shared.list().name(asked)
    }
}

impl Shared {
    fn list(&self) -> RwLockReadGuard<'_, List> {
        self.list.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// The font files of a family that was fetched before.
    fn kept(&self, name: &str) -> Vec<Arc<[u8]>> {
        let Ok(files) = fs::read_dir(self.folder.join(name)) else {
            return Vec::new();
        };
        let mut files: Vec<_> = files
            .filter_map(|file| Some(file.ok()?.path()))
            .filter(|path| is_font(&path.to_string_lossy()))
            .collect();
        files.sort();
        files
            .iter()
            .filter_map(|path| fs::read(path).ok())
            .map(Arc::from)
            .collect()
    }

    /// Keeps the files of a family. They appear all at once or not at all.
    fn keep(&self, name: &str, files: &[File]) -> io::Result<()> {
        let unfinished = self.folder.join(format!(".{name}.{}", process::id()));
        let write = || {
            fs::create_dir_all(&unfinished)?;
            for file in files {
                fs::write(unfinished.join(&file.name), &file.bytes)?;
            }
            fs::rename(&unfinished, self.folder.join(name))
        };
        let result = write();
        if result.is_err() {
            let _ = fs::remove_dir_all(&unfinished);
        }
        result
    }

    /// Whether the list of families was fetched lately.
    fn is_fresh(&self) -> bool {
        let written = fs::metadata(self.folder.join(LIST)).and_then(|file| file.modified());
        written.is_ok_and(|at| {
            SystemTime::now()
                .duration_since(at)
                .is_ok_and(|age| age < LIST_AGE)
        })
    }

    fn refresh(&self) -> Result<(), CantFetch> {
        let text = from_google(&self.fetcher.list()?).ok_or(CantFetch::Nothing)?;
        // Without a copy on the disk it is fetched again another day.
        let _ = fs::create_dir_all(&self.folder);
        let _ = write_whole(&self.folder.join(LIST), text.as_bytes());
        *self.list.write().unwrap_or_else(PoisonError::into_inner) = List::read(&text);
        Ok(())
    }
}

/// Writes a file that is never seen half finished.
fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let unfinished = path.with_extension(process::id().to_string());
    fs::write(&unfinished, bytes)?;
    fs::rename(&unfinished, path)
}

struct Source {
    shared: Arc<Shared>,
    queue: Arc<Queue<Job>>,
}

impl Drop for Source {
    /// Without fonts to add to, there is nothing left to fetch.
    fn drop(&mut self) {
        self.queue.close();
    }
}

impl FontSource for Source {
    fn family(&self, asked: &str) -> Supply {
        let Some(name) = self.shared.list().name(asked) else {
            self.queue.add(Job::LookAgain(asked.into()));
            return Supply::Unknown;
        };
        let files = self.shared.kept(&name);
        if !files.is_empty() {
            return Supply::Files(files);
        }
        self.queue.add(Job::Fetch(asked.into(), name));
        Supply::Coming
    }
}

/// A thread that fetches families, until nobody uses the fonts any more.
struct Hand {
    shared: Arc<Shared>,
    fonts: WeakFonts,
    queue: Arc<Queue<Job>>,
}

impl Hand {
    fn work(&self) {
        while let Some((job, times)) = self.queue.take() {
            let result = match &job {
                Job::Fetch(asked, name) => self.fetch(asked, name),
                Job::LookAgain(asked) => self.look_again(asked),
            };
            let Err(why) = result else { continue };
            if let (Job::Fetch(asked, _), Some(fonts)) = (&job, self.fonts.upgrade()) {
                fonts.give_up(asked);
            }
            if matches!(why, CantFetch::Unreachable(_)) {
                let (first, most) = self.shared.patience;
                let wait = first.saturating_mul(1 << times.min(16)).min(most);
                self.queue.put_off(job, times, wait);
            }
        }
    }

    fn fetch(&self, asked: &str, name: &str) -> Result<(), CantFetch> {
        let mut files = self.shared.kept(name);
        if files.is_empty() {
            let fetched = self.shared.fetcher.family(name)?;
            // When the disk is full they still work until Zoba quits.
            let _ = self.shared.keep(name, &fetched);
            let fetched = fetched.into_iter().filter(|file| is_font(&file.name));
            files = fetched.map(|file| file.bytes).collect();
        }
        match self.fonts.upgrade() {
            Some(fonts) if !fonts.add(asked, &files) => Err(CantFetch::Nothing),
            _ => Ok(()),
        }
    }

    fn look_again(&self, asked: &str) -> Result<(), CantFetch> {
        if self.shared.is_fresh() {
            return Ok(());
        }
        self.shared.refresh()?;
        let name = self.shared.list().name(asked);
        name.map_or(Ok(()), |name| self.fetch(asked, &name))
    }
}

#[cfg(test)]
#[path = "library_tests.rs"]
mod tests;
