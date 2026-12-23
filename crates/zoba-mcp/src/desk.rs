//
//  Zoba
//  desk.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What everybody works at: the open designs, and what they look like.

use std::{
    fmt,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError, Weak},
};

use zoba_draw::Look;
use zoba_engine::{Design, Engine, Event, Listening};
use zoba_view::{Studio, Views};

/// The open designs with how they look, for the window and for agents.
/// Clones are the same desk.
#[derive(Clone)]
pub struct Desk(Arc<Shared>);

struct Shared {
    engine: Engine,
    studio: Studio,
    /// What each open design looks like, once somebody has looked.
    views: Mutex<Vec<(Design, Arc<Views>)>>,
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
        let shared = Arc::new(Shared {
            engine,
            studio,
            views: Mutex::default(),
            listening: Mutex::default(),
        });
        let weak: Weak<Shared> = Arc::downgrade(&shared);
        let listening = shared.engine.listen(move |event| {
            if let (Event::Closed(design), Some(shared)) = (event, weak.upgrade()) {
                lock(&shared.views).retain(|(own, _)| own != design);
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
