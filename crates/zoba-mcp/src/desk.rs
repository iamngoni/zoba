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
    time::Duration,
};

use zoba_draw::Look;
use zoba_engine::{Design, Engine, Event, Listening};
use zoba_file::{Id, Path};
use zoba_view::{Laid, LivePages, Studio, View, Views};
use zoba_web::Browser;

use crate::{
    Easel, Pages, Supplies,
    pages::{Want, Wanted},
};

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
    pages: Pages,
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

    /// The same, with something else to make pictures with.
    #[must_use]
    pub fn with(engine: Engine, studio: Studio, supplies: Supplies) -> Self {
        let browser = supplies.browser.clone();
        let browser = browser.unwrap_or_else(|| Browser::new(engine.places().web()));
        let shared = Arc::new(Shared {
            engine,
            studio,
            views: Mutex::default(),
            easel: Easel::new(supplies),
            pages: Pages::new(browser),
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
                    shared.pages.forget(design);
                }
                Event::Left(who) => shared.pages.leave(who),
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

    /// The web pages that are open.
    #[must_use]
    pub fn pages(&self) -> &Pages {
        &self.0.pages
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
        let folder = design.path().parent().map(PathBuf::from);
        let (pages, own, place) = (self.pages().clone(), design.clone(), folder.clone());
        let shown = move |node: &zoba_doc::Node| {
            let wanted = Wanted::of(node, place.as_deref())?;
            pages.shown(&own, &node.path, &wanted)
        };
        Surroundings {
            folder,
            web: Some(Web {
                pages: self.pages().clone(),
                design: design.clone(),
                views: self.views(design),
                shown: Arc::new(shown),
            }),
        }
    }
}

/// The things around a design that change how it looks.
#[derive(Clone, Debug, Default)]
pub struct Surroundings {
    /// Where pictures it links to are.
    folder: Option<PathBuf>,
    /// The web pages in it.
    web: Option<Web>,
}

/// The web pages in a design.
#[derive(Clone)]
struct Web {
    pages: Pages,
    design: Design,
    views: Arc<Views>,
    /// What each looks like, as far as anybody knows.
    shown: LivePages,
}

impl fmt::Debug for Web {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.pages.fmt(f)
    }
}

impl Surroundings {
    /// How to look at the design.
    #[must_use]
    pub fn look(&self) -> Look<'_> {
        let plain = Look {
            folder: self.folder.as_deref(),
            ..Look::default()
        };
        match &self.web {
            Some(web) => Look {
                live: &*web.shown,
                ..plain
            },
            None => plain,
        }
    }

    /// Has the web pages in some layers of a page there, with pictures of how
    /// they look now. This takes as long as the slowest of them, or `most`.
    /// Gives a line for each that can't be shown.
    pub(crate) fn ready(&self, view: &View, tops: &[Id], most: Duration) -> Vec<String> {
        let Some(web) = &self.web else {
            return Vec::new();
        };
        let wanted = self.wanted(&view.tops(tops));
        if wanted.is_empty() {
            return Vec::new();
        }
        // What somebody looks at may be a version that never was.
        let now = web.views.of(&web.design.now().doc);
        let is_now = |path: &Path, wanted: &Wanted| {
            let holder = now.holder(path);
            let own = holder.as_ref().and_then(|holder| holder.find(path));
            let own = own.and_then(|own| Wanted::of(own.node, self.folder.as_deref()));
            own.as_ref() == Some(wanted)
        };
        let wants = wanted.into_iter().map(|(path, wanted)| -> Want {
            let is_now = is_now(&path, &wanted);
            (path, wanted, is_now)
        });
        let missing = web.pages.ready(&web.design, wants.collect(), most);
        let line = |(path, why)| format!("{}: {why}", view.doc().called(&path));
        missing.into_iter().map(line).collect()
    }

    /// The web pages that some layers want.
    fn wanted(&self, tops: &[Arc<Laid>]) -> Vec<(Path, Wanted)> {
        let mut wanted = Vec::new();
        for top in tops {
            top.walk(&mut |own| {
                let page = Wanted::of(own.node, self.folder.as_deref());
                wanted.extend(page.map(|page| (own.node.path.clone(), page)));
                true
            });
        }
        wanted
    }
}

/// A lock that is still good after a thread that had it gave up.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
#[path = "desk_tests.rs"]
mod tests;
