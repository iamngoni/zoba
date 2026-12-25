//
//  Zoba
//  tab.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! One page that is open, and who does something with it.

use std::{
    ops::Deref,
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use skia_safe::{Image, image::CachingHint};
use zoba_draw::opened;
use zoba_engine::{Author, Design};
use zoba_file::Path;
use zoba_web::{Page, Part};

use super::{Pages, Wanted};
use crate::{args::Answer, desk::lock};

/// When to try again to open a page that couldn't be.
const AGAIN: Duration = Duration::from_secs(5);

/// The least time a page gets to be there.
const LEAST: Duration = Duration::from_secs(1);

/// Whose page it is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Whose {
    /// A web layer's. Everybody who looks at the design shares it.
    Layer(Design, Path),
    /// Nobody's. It was opened to see what a layer would look like that isn't
    /// like that in the design.
    Glance(Wanted),
    /// An agent's own.
    Agent {
        /// The agent.
        by: Author,
        /// The folder it works in.
        folder: PathBuf,
        /// What it calls the page.
        name: String,
    },
}

/// What a page looked like.
pub(super) struct Shown {
    /// What it was told to be by then.
    pub wanted: Wanted,
    pub image: Image,
    /// The file that the picture is from.
    file: Vec<u8>,
}

impl Shown {
    fn new(wanted: Wanted, file: Vec<u8>) -> Option<Self> {
        // Whoever draws shouldn't have to wait for its pixels.
        let image = opened(&file)?.make_raster_image(None, CachingHint::Disallow)?;
        Some(Self {
            wanted,
            image,
            file,
        })
    }

    /// Lets go of its pixels. They are read again when somebody draws it.
    pub fn fold(&mut self) {
        if let Some(image) = opened(&self.file) {
            self.image = image;
        }
    }
}

/// A page as it is now.
pub(super) struct Now {
    pub whose: Whose,
    /// The page, while it is open.
    pub page: Option<Page>,
    /// What it was last told to be.
    pub wanted: Option<Wanted>,
    pub shown: Option<Shown>,
    /// Why it isn't that, and since when.
    trouble: Option<(String, Instant)>,
    /// When somebody last did something with it.
    pub used: Instant,
    /// Whether everything on it stands still.
    pub is_held: bool,
    /// Whether the agent whose page it is has left.
    pub is_left: bool,
}

/// A page that is open, or about to be.
pub(super) struct Tab {
    turn: Turn,
    now: Mutex<Now>,
}

impl Tab {
    pub fn new(whose: Whose) -> Self {
        Self {
            turn: Turn::default(),
            now: Mutex::new(Now {
                whose,
                page: None,
                wanted: None,
                shown: None,
                trouble: None,
                used: Instant::now(),
                is_held: false,
                is_left: false,
            }),
        }
    }

    /// As it is now. Nobody may wait for anything while they have this.
    pub fn now(&self) -> MutexGuard<'_, Now> {
        lock(&self.now)
    }
}

/// Who does something with a page: one after the other.
#[derive(Default)]
struct Turn {
    is_taken: Mutex<bool>,
    freed: Condvar,
}

/// The right to do something with a page, until this is dropped.
pub(super) struct Taken(Arc<Tab>);

impl Taken {
    /// Waits for it. `None` when it doesn't come in time.
    pub fn wait(tab: &Arc<Tab>, until: Instant) -> Option<Self> {
        let most = until.saturating_duration_since(Instant::now());
        let is_taken = lock(&tab.turn.is_taken);
        let waited = tab
            .turn
            .freed
            .wait_timeout_while(is_taken, most, |is_taken| *is_taken);
        let (mut is_taken, _) = waited.unwrap_or_else(PoisonError::into_inner);
        if *is_taken {
            return None;
        }
        *is_taken = true;
        drop(is_taken);
        Some(Self(Arc::clone(tab)))
    }

    /// Takes it when nobody has it.
    pub fn at_once(tab: &Arc<Tab>) -> Option<Self> {
        Self::wait(tab, Instant::now())
    }

    pub const fn tab(&self) -> &Arc<Tab> {
        &self.0
    }
}

impl Drop for Taken {
    fn drop(&mut self) {
        *lock(&self.0.turn.is_taken) = false;
        self.0.turn.freed.notify_one();
    }
}

/// A page that somebody does something with. Nobody else does until this is
/// dropped.
pub(crate) struct Visit {
    pub(super) pages: Pages,
    pub(super) turn: Taken,
    pub(super) page: Page,
}

impl Deref for Visit {
    type Target = Page;

    fn deref(&self) -> &Page {
        &self.page
    }
}

impl Drop for Visit {
    fn drop(&mut self) {
        self.turn.tab().now().used = Instant::now();
    }
}

impl Visit {
    /// Has the page be what its layer says. Where that is the same as before,
    /// the page stays the way somebody left it.
    pub(super) fn follow(&self, wanted: &Wanted, until: Instant) -> Answer<()> {
        let tab = self.turn.tab();
        let old = {
            let now = tab.now();
            if let Some((why, since)) = &now.trouble
                && now.wanted.as_ref() == Some(wanted)
                && since.elapsed() < AGAIN
            {
                return Err(why.clone());
            }
            let is_there = now.trouble.is_none();
            now.wanted.clone().filter(|_| is_there)
        };
        let said = |error: zoba_web::CantBrowse| error.to_string();
        if self.page.screen() != wanted.screen {
            self.page.show_on(wanted.screen).map_err(said)?;
        }
        let is_there = old.as_ref().map(|old| &old.address) == Some(&wanted.address);
        if !is_there {
            let left = until.saturating_duration_since(Instant::now());
            let went = self.page.go(&wanted.address, left.max(LEAST));
            let why = went.err().map(said);
            let mut now = tab.now();
            now.wanted = Some(wanted.clone());
            now.trouble = why.clone().map(|why| (why, Instant::now()));
            drop(now);
            why.map_or(Ok(()), Err)?;
        }
        let was = old
            .filter(|_| is_there)
            .map_or((0.0, 0.0), |old| old.scroll);
        if was != wanted.scroll {
            self.scroll_to(wanted.scroll)?;
        }
        tab.now().wanted = Some(wanted.clone());
        Ok(())
    }

    fn scroll_to(&self, (x, y): (f64, f64)) -> Answer<()> {
        let script = format!("scrollTo({{left: {x}, top: {y}, behavior: 'instant'}})");
        let gone = self.page.within(&script, LEAST * 5);
        gone.map(drop).map_err(|error| error.to_string())?;
        // What only comes when somebody gets there.
        self.page.settle(LEAST).map_err(|error| error.to_string())
    }

    /// Takes a picture of it as it is, for everybody who looks at its layer.
    pub fn look(&self) -> Answer<()> {
        let Some(wanted) = self.turn.tab().now().wanted.clone() else {
            return Ok(());
        };
        let picture = self.page.picture(Part::Seen);
        let picture = picture.map_err(|error| error.to_string())?;
        let shown = Shown::new(wanted, picture.file);
        let shown = shown.ok_or("the browser gave a picture that can't be read")?;
        self.turn.tab().now().shown = Some(shown);
        self.pages.tell();
        Ok(())
    }

    /// Makes it somebody else's, who wants it as it is.
    pub fn give(&self, whose: Whose, wanted: Wanted) {
        let mut now = self.turn.tab().now();
        now.whose = whose;
        now.wanted = Some(wanted);
        now.trouble = None;
    }
}
