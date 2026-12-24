//
//  Zoba
//  studio.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Everything designs are drawn with, and the threads that draw them.
//!
//! Skia's fonts and shaders belong to the thread that made them, so each
//! thread here has an artist of its own. They share the typefaces, the text
//! that has been set, and the pictures that have been read.

use std::{
    cell::RefCell,
    fmt,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use rayon::{
    ThreadPool, ThreadPoolBuildError, ThreadPoolBuilder,
    iter::{IntoParallelRefIterator, ParallelIterator},
};
use zoba_doc::Rect;
use zoba_draw::{Artist, Stock, learn_numbers};
use zoba_fonts::Library;
use zoba_layout::Measure as _;
use zoba_script::Scripts;

/// Layers can be nested deeply, and each level of them takes some.
const STACK: usize = 16 << 20;

thread_local! {
    static ARTIST: RefCell<Option<Artist>> = const { RefCell::new(None) };
}

/// Draws and measures designs, many at a time. Clones are the same one.
#[derive(Clone)]
pub struct Studio(Arc<Shared>);

struct Shared {
    stock: Stock,
    scripts: Scripts,
    library: Option<Library>,
    threads: ThreadPool,
    /// How many layers were laid out, which tests ask about.
    laid: AtomicUsize,
}

impl fmt::Debug for Studio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Studio").finish_non_exhaustive()
    }
}

impl Studio {
    /// A studio with Google's fonts, which are kept in a folder once they are
    /// wanted.
    ///
    /// # Errors
    ///
    /// When its threads can't be started.
    pub fn open(fonts: impl Into<PathBuf>) -> Result<Self, ThreadPoolBuildError> {
        let library = Library::open(fonts);
        let stock = Stock {
            fonts: library.fonts().clone(),
            ..Stock::default()
        };
        Self::start(stock, Some(library))
    }

    /// A studio with only these fonts and the Mac's.
    ///
    /// # Errors
    ///
    /// When its threads can't be started.
    pub fn with(stock: Stock) -> Result<Self, ThreadPoolBuildError> {
        Self::start(stock, None)
    }

    fn start(stock: Stock, library: Option<Library>) -> Result<Self, ThreadPoolBuildError> {
        learn_numbers();
        let threads = ThreadPoolBuilder::new()
            .thread_name(|number| format!("zoba-studio-{number}"))
            .stack_size(STACK)
            .build()?;
        Ok(Self(Arc::new(Shared {
            stock,
            scripts: Scripts::default(),
            library,
            threads,
            laid: AtomicUsize::new(0),
        })))
    }

    /// The fonts, text and pictures its artists share.
    #[must_use]
    pub fn stock(&self) -> &Stock {
        &self.0.stock
    }

    /// Runs the scripts of designs.
    #[must_use]
    pub fn scripts(&self) -> &Scripts {
        &self.0.scripts
    }

    /// Google's fonts, for looking through.
    #[must_use]
    pub fn library(&self) -> Option<&Library> {
        self.0.library.as_ref()
    }

    /// The box around the data of an SVG path. `None` when it draws nothing.
    #[must_use]
    pub fn outline(&self, data: &str) -> Option<Rect> {
        self.draw(|artist| artist.outline(data))
    }

    /// Does something with an artist, on one of the studio's threads.
    pub fn draw<T: Send>(&self, work: impl FnOnce(&mut Artist) -> T + Send) -> T {
        self.0.threads.install(|| self.with_artist(work))
    }

    /// Does something for each of many, side by side. The answers are in the
    /// same order.
    pub fn each<I: Sync, T: Send>(
        &self,
        items: &[I],
        work: impl Fn(&mut Artist, &I) -> T + Sync,
    ) -> Vec<T> {
        let one = |item| self.with_artist(|artist| work(artist, item));
        // One alone needs no sharing out.
        self.0.threads.install(|| match items {
            [item] => vec![one(item)],
            items => items.par_iter().map(one).collect(),
        })
    }

    fn with_artist<T>(&self, work: impl FnOnce(&mut Artist) -> T) -> T {
        ARTIST.with(|own| {
            if let Ok(mut own) = own.try_borrow_mut() {
                work(own.get_or_insert_with(|| Artist::new(&self.0.stock)))
            } else {
                // The one of this thread is in the middle of something.
                work(&mut Artist::new(&self.0.stock))
            }
        })
    }

    pub(crate) fn count(&self) {
        self.0.laid.fetch_add(1, Ordering::Relaxed);
    }

    /// How many layers on pages it has laid out so far.
    #[must_use]
    pub fn laid_out(&self) -> usize {
        self.0.laid.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
#[path = "studio_tests.rs"]
mod tests;
