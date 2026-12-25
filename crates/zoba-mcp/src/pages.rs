//
//  Zoba
//  pages.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The web pages that are open, for the window and for agents.
//!
//! A web layer has one page, which everybody who looks at the design shares.
//! It follows its layer: when that says another address, the page goes there.
//! But browsing on it changes nothing about the design. Agents also have pages
//! of their own, which stay open from one call to the next.

mod tab;
mod wanted;

use std::{
    fmt,
    path::PathBuf,
    sync::{
        Arc, Mutex, MutexGuard, Weak,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use skia_safe::Image;
use zoba_engine::{Author, Design};
use zoba_file::Path;
use zoba_web::{Browser, Page, Screen};

use self::tab::{Tab, Taken};
pub(crate) use self::{
    tab::{Visit, Whose},
    wanted::{Wanted, screen, shown_at},
};
use crate::{args::Answer, desk::lock};

/// The most pages of layers that are open at once, unless more are used at the
/// same time. What others looked like stays.
const LIVE: usize = 12;

/// How many are opened at once.
const AT_ONCE: usize = 6;

/// How long a page stays open that nobody uses.
const KEPT: Duration = Duration::from_secs(600);

/// The same for one that was only opened for a look.
const GLANCED: Duration = Duration::from_secs(60);

/// After how long everything on a page stands still that nobody uses.
const TO_REST: Duration = Duration::from_secs(20);

/// How often to look for pages that nobody uses.
const TO_LOOK: Duration = Duration::from_secs(10);

/// How long to wait for somebody who is doing something with a page, when only
/// a picture of it is wanted.
const TO_WAIT: Duration = Duration::from_secs(3);

/// A page that a layer wants: whose it is, and what it should be.
pub(crate) type Want = (Path, Wanted, IsNow);

/// Whether a layer in the design is really like that now.
pub(crate) type IsNow = bool;

/// The web pages that are open. Clones are the same pages.
#[derive(Clone)]
pub struct Pages(Arc<Inner>);

struct Inner {
    browser: Browser,
    /// The most pages of layers that are open at once.
    live: usize,
    open: Mutex<Open>,
    /// How many pictures there have been.
    count: AtomicU64,
}

#[derive(Default)]
struct Open {
    tabs: Vec<Arc<Tab>>,
    /// Whether somebody looks for pages that nobody uses.
    is_kept: bool,
}

impl fmt::Debug for Pages {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.open().tabs.len();
        f.debug_tuple("Pages").field(&count).finish()
    }
}

impl Pages {
    pub(crate) fn new(browser: Browser) -> Self {
        Self::with_room(browser, LIVE)
    }

    fn with_room(browser: Browser, live: usize) -> Self {
        Self(Arc::new(Inner {
            browser,
            live,
            open: Mutex::default(),
            count: AtomicU64::new(0),
        }))
    }

    fn open(&self) -> MutexGuard<'_, Open> {
        lock(&self.0.open)
    }

    /// A number that goes up with every new picture of a page.
    #[must_use]
    pub fn count(&self) -> u64 {
        self.0.count.load(Ordering::Relaxed)
    }

    /// Says that there is a new picture.
    fn tell(&self) {
        self.0.count.fetch_add(1, Ordering::Relaxed);
    }

    /// An empty page for one thing, which closes after it.
    pub(crate) fn lend(&self, screen: Screen) -> Answer<Page> {
        let page = self.0.browser.open(screen);
        page.map_err(|error| error.to_string())
    }

    /// Somebody's page, to do something with it. It is opened when it isn't
    /// yet, and is what is `wanted` of it.
    pub(crate) fn visit(
        &self,
        whose: &Whose,
        wanted: Option<&Wanted>,
        until: Instant,
    ) -> Answer<Visit> {
        self.visit_in_turn(whose, wanted, (until, until))
    }

    /// The same for somebody who doesn't want to wait that long until others
    /// are done with it.
    fn visit_in_turn(
        &self,
        whose: &Whose,
        wanted: Option<&Wanted>,
        (turn, until): (Instant, Instant),
    ) -> Answer<Visit> {
        let turn = loop {
            let tab = self.tab(whose, wanted);
            let turn = Taken::wait(&tab, turn).ok_or(
                "somebody else is doing something on that page just now. Try again in a moment",
            )?;
            // It may have been closed because nobody used it for long.
            if self.open().tabs.iter().any(|own| Arc::ptr_eq(own, &tab)) {
                break turn;
            }
        };
        let known = {
            let mut now = turn.tab().now();
            now.used = Instant::now();
            let page = now.page.clone().filter(|page| !page.is_gone());
            if let Some(page) = &page
                && std::mem::take(&mut now.is_held)
            {
                page.hold(false);
            }
            page
        };
        let page = if let Some(page) = known {
            page
        } else {
            if !matches!(whose, Whose::Agent { .. }) {
                self.make_room();
            }
            let screen = wanted.map_or_else(Screen::default, |wanted| wanted.screen);
            let page = self.lend(screen)?;
            let mut now = turn.tab().now();
            now.page = Some(page.clone());
            // It is nowhere yet.
            now.wanted = None;
            page
        };
        let visit = Visit {
            pages: self.clone(),
            turn,
            page,
        };
        if let Some(wanted) = wanted {
            visit.follow(wanted, until)?;
        }
        Ok(visit)
    }

    /// Where somebody's page is, or will be.
    fn tab(&self, whose: &Whose, wanted: Option<&Wanted>) -> Arc<Tab> {
        let mut open = self.open();
        if let Some(own) = open.tabs.iter().find(|own| own.now().whose == *whose) {
            return Arc::clone(own);
        }
        // Somebody may have looked at just that a moment ago, or have left it
        // behind.
        let is_free = |now: &tab::Now| match (whose, &now.whose) {
            (Whose::Layer(..), Whose::Glance(own)) => Some(own) == wanted && now.page.is_some(),
            (
                Whose::Agent { by, folder, name },
                Whose::Agent {
                    by: old,
                    folder: there,
                    name: called,
                },
            ) => now.is_left && name_of(old) == name_of(by) && folder == there && name == called,
            _ => false,
        };
        if let Some(own) = open.tabs.iter().find(|own| is_free(&own.now())) {
            let mut now = own.now();
            now.whose = whose.clone();
            now.is_left = false;
            return Arc::clone(own);
        }
        let tab = Arc::new(Tab::new(whose.clone()));
        open.tabs.push(Arc::clone(&tab));
        if !std::mem::replace(&mut open.is_kept, true) {
            let own = Arc::downgrade(&self.0);
            let thread = thread::Builder::new().name("web pages".to_owned());
            open.is_kept = thread.spawn(move || keep(&own)).is_ok();
        }
        tab
    }

    /// Closes the pages of layers that were used the longest ago, when there
    /// are as many as there may be.
    fn make_room(&self) {
        let mut closed = Vec::new();
        let open = self.open();
        let is_live = |tab: &&Arc<Tab>| {
            let now = tab.now();
            now.page.is_some() && !matches!(now.whose, Whose::Agent { .. })
        };
        let mut live: Vec<&Arc<Tab>> = open.tabs.iter().filter(is_live).collect();
        live.sort_by_key(|tab| tab.now().used);
        let mut more = (live.len() + 1).saturating_sub(self.0.live);
        for tab in live {
            if more == 0 {
                break;
            }
            if let Some(turn) = Taken::at_once(tab) {
                closed.push(turn.tab().close());
                more -= 1;
            }
        }
        drop(open);
        // Only now, because it takes a moment.
        drop(closed);
    }

    /// Has the pages there that some layers want, with pictures of them as
    /// they are now. Gives those that can't be, each with why.
    pub(crate) fn ready(
        &self,
        design: &Design,
        wants: Vec<Want>,
        most: Duration,
    ) -> Vec<(Path, String)> {
        let until = Instant::now() + most;
        let count = wants.len().min(AT_ONCE);
        let (left, missing) = (Mutex::new(wants.into_iter()), Mutex::new(Vec::new()));
        thread::scope(|scope| {
            for _ in 0..count {
                scope.spawn(|| {
                    loop {
                        let next = lock(&left).next();
                        let Some((path, wanted, is_now)) = next else {
                            return;
                        };
                        let whose = if is_now {
                            Whose::Layer(design.clone(), path.clone())
                        } else {
                            Whose::Glance(wanted.clone())
                        };
                        if let Err(why) = self.look_at(&whose, &wanted, until)
                            && self.shown(design, &path, &wanted).is_none()
                        {
                            lock(&missing).push((path, why));
                        }
                    }
                });
            }
        });
        let missing = missing.into_inner();
        missing.unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn look_at(&self, whose: &Whose, wanted: &Wanted, until: Instant) -> Answer<()> {
        // Without a picture so far, it is worth waiting for.
        let turn = if let Whose::Layer(design, path) = whose
            && self.shown(design, path, wanted).is_some()
        {
            until.min(Instant::now() + TO_WAIT)
        } else {
            until
        };
        let visit = self.visit_in_turn(whose, Some(wanted), (turn, until))?;
        visit.look()
    }

    /// What the page of a layer looks like, as far as anybody knows.
    pub(crate) fn shown(&self, design: &Design, path: &Path, wanted: &Wanted) -> Option<Image> {
        // How well a picture fits, and the picture.
        let mut best: Option<(u8, Image)> = None;
        for tab in &self.open().tabs {
            let now = tab.now();
            let Some(shown) = &now.shown else { continue };
            let is_own = match &now.whose {
                Whose::Layer(own, at) => own == design && at == path,
                Whose::Glance(_) => false,
                Whose::Agent { .. } => continue,
            };
            let is_same = shown.wanted == *wanted;
            // Until there is another picture, one of another size will do.
            let is_like = shown.wanted.address == wanted.address
                && shown.wanted.screen.is_dark == wanted.screen.is_dark;
            let fits = match (is_own, is_same) {
                (true, true) => 3,
                (false, true) => 2,
                (true, false) if is_like => 1,
                _ => continue,
            };
            if best.as_ref().is_none_or(|(own, _)| *own < fits) {
                best = Some((fits, shown.image.clone()));
            }
        }
        best.map(|(_, image)| image)
    }

    /// Closes the pages of a design that nobody has open any more.
    pub(crate) fn forget(&self, design: &Design) {
        let is_its = |tab: &Arc<Tab>| {
            let now = tab.now();
            matches!(&now.whose, Whose::Layer(own, _) if own == design)
        };
        let gone: Vec<_> = self.open().tabs.extract_if(.., |tab| is_its(tab)).collect();
        drop(gone);
    }

    /// Hears that an agent has left. Its pages wait a while for it to come
    /// back.
    pub(crate) fn leave(&self, who: &Author) {
        for tab in &self.open().tabs {
            let mut now = tab.now();
            let is_its = matches!(&now.whose, Whose::Agent { by, .. } if by == who);
            now.is_left |= is_its;
        }
    }

    /// Closes what nobody has used for long, as seen from a moment. Says
    /// whether anything is left.
    fn tidy(&self, at: Instant) -> bool {
        // The layers that aren't in their design any more. Whoever has a
        // design may be waiting for the pages, so this comes first.
        let layers: Vec<_> = {
            let open = self.open();
            let whose = open.tabs.iter().map(|tab| tab.now().whose.clone());
            whose.collect()
        };
        let is_gone = |whose: &Whose| match whose {
            Whose::Layer(design, path) => design.now().doc.layer(path.first()).is_none(),
            _ => false,
        };
        let gone: Vec<Whose> = layers.into_iter().filter(is_gone).collect();
        let mut closed = Vec::new();
        let mut open = self.open();
        open.tabs.retain(|tab| {
            // Somebody does something with it.
            let Some(turn) = Taken::at_once(tab) else {
                return true;
            };
            let mut now = tab.now();
            let idle = at.saturating_duration_since(now.used);
            if idle >= TO_REST
                && let Some(page) = now.page.clone()
            {
                // Again and again, because the browser may set it going.
                now.is_held = true;
                page.hold(true);
            }
            let (most, is_wanted) = match &now.whose {
                own @ Whose::Layer(..) => (KEPT, !gone.contains(own)),
                Whose::Glance(_) => (GLANCED, idle < KEPT),
                Whose::Agent { .. } => (KEPT, false),
            };
            if idle < most {
                return true;
            }
            drop(now);
            closed.push(turn.tab().close());
            is_wanted && tab.now().shown.is_some()
        });
        let is_any = !open.tabs.is_empty();
        let is_live = open.tabs.iter().any(|tab| tab.now().page.is_some());
        open.is_kept &= is_any;
        drop(open);
        drop(closed);
        if !is_live {
            self.0.browser.rest();
        }
        is_any
    }
}

/// What an agent is called.
fn name_of(who: &Author) -> Option<&str> {
    match who {
        Author::Agent { name, .. } => Some(name),
        _ => None,
    }
}

impl Tab {
    /// Gives up its page, which closes. What it looked like stays.
    fn close(&self) -> Option<Page> {
        let mut now = self.now();
        if let Some(shown) = &mut now.shown {
            shown.fold();
        }
        now.is_held = false;
        now.wanted = None;
        now.page.take()
    }
}

/// Looks for pages that nobody uses, for as long as there are any.
fn keep(pages: &Weak<Inner>) {
    loop {
        thread::sleep(TO_LOOK);
        let Some(own) = pages.upgrade() else { return };
        if !Pages(own).tidy(Instant::now()) {
            return;
        }
    }
}

#[cfg(test)]
#[path = "pages_tests.rs"]
mod tests;
