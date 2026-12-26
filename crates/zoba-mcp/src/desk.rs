//
//  Zoba
//  desk.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What everybody works at: the open designs, what they look like, and the
//! pictures that are made for them.

use std::{
    fmt,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError, Weak},
};

use zoba_draw::Look;
use zoba_engine::{Design, Engine, Event, Listening};
use zoba_view::{Studio, Views};
use zoba_web::Browser;

use crate::{Easel, Supplies};

/// The open designs with how they look, for the window and for agents.
/// Clones are the same desk.
#[derive(Clone)]
pub struct Desk(Arc<Shared>);

struct Shared {
    engine: Engine,
    studio: Studio,
    /// What each open design looks like, once somebody has looked.
    views: Mutex<Vec<(Design, Arc<Views>)>>,
    easel: Easel,
    /// What reads web pages. It only runs while somebody wants one.
    browser: Browser,
    listening: Mutex<Option<Listening>>,
}

impl fmt::Debug for Desk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Desk").finish_non_exhaustive()
    }
}

impl Desk {
    /// A desk for the designs an engine looks after.
    #[must_use]
    pub fn new(engine: Engine, studio: Studio) -> Self {
        Self::with(engine, studio, Supplies::default())
    }

    /// The same, with something else to make pictures and read pages with.
    #[must_use]
    pub fn with(engine: Engine, studio: Studio, mut supplies: Supplies) -> Self {
        let browser = supplies.browser.take();
        let browser = browser.unwrap_or_else(|| Browser::new(engine.places().web()));
        let shared = Arc::new(Shared {
            engine,
            studio,
            views: Mutex::default(),
            easel: Easel::new(supplies),
            browser,
            listening: Mutex::default(),
        });
        let weak: Weak<Shared> = Arc::downgrade(&shared);
        let listening = shared.engine.listen(move |event| {
            let Some(shared) = weak.upgrade() else {
                return;
            };
            match event {
                Event::Closed(design) => {
                    lock(&shared.views).retain(|(own, _)| own != design);
                }
                Event::Changed { design, .. } => {
                    shared.easel.look_again(&Self(Arc::clone(&shared)), design);
                }
                _ => {}
            }
        });
        *lock(&shared.listening) = Some(listening);
        Self(shared)
    }

    /// Who looks after the designs.
    #[must_use]
    pub fn engine(&self) -> &Engine {
        &self.0.engine
    }

    /// What they are drawn with.
    #[must_use]
    pub fn studio(&self) -> &Studio {
        &self.0.studio
    }

    /// Where pictures are made.
    #[must_use]
    pub fn easel(&self) -> &Easel {
        &self.0.easel
    }

    /// What reads web pages. Nobody ever sees it.
    #[must_use]
    pub fn browser(&self) -> &Browser {
        &self.0.browser
    }

    /// What an open design looks like, from version to version.
    #[must_use]
    pub fn views(&self, design: &Design) -> Arc<Views> {
        let mut views = lock(&self.0.views);
        if let Some((_, own)) = views.iter().find(|(own, _)| own == design) {
            return Arc::clone(own);
        }
        let own = Arc::new(Views::new(&self.0.studio));
        views.push((design.clone(), Arc::clone(&own)));
        own
    }

    /// The things around a design that change how it looks.
    #[must_use]
    pub fn surroundings(&self, design: &Design) -> Surroundings {
        let path = design.path();
        Surroundings {
            folder: path.parent().map(PathBuf::from),
        }
    }
}

/// The things around a design that change how it looks.
#[derive(Clone, Debug, Default)]
pub struct Surroundings {
    /// Where pictures it links to are.
    folder: Option<PathBuf>,
}

impl Surroundings {
    /// How to look at the design.
    #[must_use]
    pub fn look(&self) -> Look<'_> {
        Look {
            folder: self.folder.as_deref(),
            ..Look::default()
        }
    }
}

/// A lock that is still good after a thread that had it gave up.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
#[path = "desk_tests.rs"]
mod tests;
