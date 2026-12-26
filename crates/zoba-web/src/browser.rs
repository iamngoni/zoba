//
//  Zoba
//  browser.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The hidden browser that shows pages.

#[cfg(target_os = "macos")]
mod mac;
#[cfg_attr(unix, path = "browser/unix.rs")]
#[cfg_attr(windows, path = "browser/windows.rs")]
mod system;

use std::{
    collections::HashMap,
    env, fmt, fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError, Weak,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value as Json, json};

use crate::{
    CantBrowse, Page, Screen,
    find::{self, Found, Kept},
    wire::{Command, Wire},
};

#[cfg(target_os = "macos")]
pub use mac::stand_in;

/// Browsers start hidden here without any help.
#[cfg(not(target_os = "macos"))]
pub fn stand_in() {}

/// How long it may take until it answers for the first time.
const TO_START: Duration = Duration::from_secs(30);

/// How long it may take to end by itself.
const TO_END: Duration = Duration::from_secs(2);

/// What there is to say about one that ends without saying why.
const ENDED: &str = "it ended at once";

/// How long it waits for another page after the last one has gone.
const STAYS: Duration = Duration::from_secs(60);

/// How it runs: without a window, alone, and without asking its maker for
/// anything.
const HOW: &[&str] = &[
    "--headless=new",
    "--remote-debugging-pipe",
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-background-networking",
    // Its pages lie behind each other, and all of them have to go on.
    "--disable-background-timer-throttling",
    "--disable-backgrounding-occluded-windows",
    "--disable-breakpad",
    "--disable-component-update",
    "--disable-default-apps",
    "--disable-domain-reliability",
    "--disable-extensions",
    // Each of these would ask Google something at every start: what its search
    // can do here, the time, a key for lists of dangerous sites, or nothing
    // yet. The last one wants to know who is signed in, unless it may see that
    // nobody is.
    "--disable-features=Translate,MediaRouter,OptimizationHints,AutofillServerCommunication,\
     AimEnabled,NetworkTimeServiceQuerying,SafeBrowsingHashPrefixRealTimeLookups,PreconnectToSearch",
    "--enable-features=SkipListAccountsWithoutGaiaCookies",
    "--disable-renderer-backgrounding",
    "--disable-sync",
    // It has no passwords to keep, and asking for the keychain would open a
    // window.
    "--use-mock-keychain",
    "--password-store=basic",
    "--hide-scrollbars",
    "--mute-audio",
    "--no-pings",
];

/// The most bytes it keeps of what it has seen.
const CACHE: u64 = 200 << 20;

/// The most letters in the name of a folder that is named after another.
const LONG: usize = 120;

/// A browser of the user's that runs hidden, with a profile of its own. It
/// starts with the first page, and ends a while after the last. Clones are the
/// same browser.
#[derive(Clone)]
pub struct Browser(Arc<Inner>);

struct Inner {
    folders: Vec<PathBuf>,
    profile: PathBuf,
    stays: Duration,
    running: Mutex<Option<Arc<Running>>>,
}

fn lock<T>(own: &Mutex<T>) -> MutexGuard<'_, T> {
    own.lock().unwrap_or_else(PoisonError::into_inner)
}

impl fmt::Debug for Browser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Browser")
            .field("profile", &self.0.profile)
            .finish_non_exhaustive()
    }
}

impl Browser {
    /// One that keeps what it needs in a folder that nobody else uses.
    #[must_use]
    pub fn new(profile: PathBuf) -> Self {
        Self::among(find::folders(), profile)
    }

    /// The same with programs in other folders.
    #[must_use]
    pub fn among(folders: Vec<PathBuf>, profile: PathBuf) -> Self {
        Self::staying(folders, profile, STAYS)
    }

    /// The same that ends sooner, or later.
    fn staying(folders: Vec<PathBuf>, profile: PathBuf, stays: Duration) -> Self {
        Self(Arc::new(Inner {
            folders,
            profile,
            stays,
            running: Mutex::default(),
        }))
    }

    /// What it is called, such as `Chrome`. `None` without one on this Mac.
    #[must_use]
    pub fn name(&self) -> Option<&'static str> {
        find::browser(&self.0.folders).map(|own| own.name)
    }

    /// A folder with files that it can open. Some browsers don't see most.
    #[must_use]
    pub fn folder(&self) -> PathBuf {
        let kept = find::browser(&self.0.folders).and_then(|own| own.kept);
        kept.map_or_else(env::temp_dir, |own| self.place(&own).join("Pages"))
    }

    /// Where one that is kept apart has what others have in their profile.
    /// Every profile has a place of its own there.
    fn place(&self, kept: &Kept) -> PathBuf {
        let name = self.0.profile.to_string_lossy().replace(['/', '\\'], "-");
        let cut = name.char_indices().nth_back(LONG - 1);
        let name = &name[cut.map_or(0, |(at, _)| at)..];
        kept.folder.join("zoba").join(name.trim_start_matches('-'))
    }

    /// Whether it runs just now.
    #[must_use]
    pub fn is_running(&self) -> bool {
        let running = lock(&self.0.running);
        running.as_ref().is_some_and(|own| !own.wire.is_over())
    }

    /// Opens an empty page.
    ///
    /// # Errors
    ///
    /// Says why there can't be one.
    pub fn open(&self, screen: Screen) -> Result<Page, CantBrowse> {
        let running = self.running()?;
        Page::open(&running, screen)
    }

    /// The browser, which is started when it doesn't run.
    fn running(&self) -> Result<Arc<Running>, CantBrowse> {
        let mut own = lock(&self.0.running);
        if let Some(running) = own.as_ref().filter(|own| !own.wire.is_over()) {
            return Ok(Arc::clone(running));
        }
        let found = find::browser(&self.0.folders).ok_or(CantBrowse::Nobody)?;
        let profile = match &found.kept {
            Some(kept) => self.place(kept),
            None => self.0.profile.clone(),
        };
        // One that says nothing any more may still be ending, and no two can
        // have the same profile.
        if let Some(last) = own.take() {
            last.group.finish();
        }
        let running = Arc::new(started(&found, &profile)?);
        self.watch(&running);
        *own = Some(Arc::clone(&running));
        Ok(running)
    }

    /// Ends it when it has no pages. It starts again with the next one, which
    /// waits until this is done.
    pub fn rest(&self) {
        let mut own = lock(&self.0.running);
        let is_idle = own.as_ref().is_some_and(|own| Arc::strong_count(own) == 1);
        drop(own.take_if(|_| is_idle));
    }

    /// Has it end by itself when nobody has wanted a page for a while.
    fn watch(&self, running: &Arc<Running>) {
        let stays = self.0.stays;
        let (own, running) = (Arc::downgrade(&self.0), Arc::downgrade(running));
        let watches = move || {
            loop {
                thread::sleep(stays / 4);
                let Some(idle) = running.upgrade().map(|own| own.idle()) else {
                    return;
                };
                let Some(own) = Weak::upgrade(&own).map(Self) else {
                    return;
                };
                if idle >= stays {
                    own.rest();
                }
            }
        };
        let thread = thread::Builder::new().name("browser's rest".to_owned());
        // Without this one it stays as long as Zoba does.
        drop(thread.spawn(watches));
    }
}

/// Starts a browser. On Windows one ends at once while another has its
/// profile, and that of a Zoba that was just killed does for a moment.
fn started(own: &Found, profile: &Path) -> Result<Running, CantBrowse> {
    let start = Instant::now();
    loop {
        let running = Running::start(own, profile);
        let is_silent =
            |error: &CantBrowse| matches!(error, CantBrowse::Start(_, why) if why == ENDED);
        let may_wait = cfg!(windows) && start.elapsed() < TO_END;
        if !(may_wait && running.as_ref().is_err_and(is_silent)) {
            return running;
        }
        thread::sleep(TO_END / 10);
    }
}

/// The pages of a browser that are open.
#[derive(Debug)]
struct Open {
    /// Their sessions, by their targets.
    sessions: HashMap<String, String>,
    /// When there was one the last time.
    last: Instant,
}

/// A browser while it runs. It ends with this.
pub(crate) struct Running {
    pub wire: Arc<Wire>,
    /// What it says it is to sites: the same as with a window.
    pub agent: String,
    /// Its version, such as `159`.
    pub version: String,
    /// Why it can't open some files that are there.
    pub blind: Option<String>,
    open: Arc<Mutex<Open>>,
    group: Group,
}

impl Running {
    /// Remembers which session a page has.
    pub fn put(&self, target: &str, session: &str) {
        let mut open = lock(&self.open);
        open.sessions.insert(target.to_owned(), session.to_owned());
    }

    pub fn take(&self, target: &str) {
        let mut open = lock(&self.open);
        open.sessions.remove(target);
        open.last = Instant::now();
    }

    /// How long nobody has had a page.
    fn idle(&self) -> Duration {
        let open = lock(&self.open);
        if open.sessions.is_empty() {
            open.last.elapsed()
        } else {
            Duration::ZERO
        }
    }

    fn start(own: &Found, profile: &Path) -> Result<Self, CantBrowse> {
        let Found {
            name,
            program,
            kept,
        } = own;
        let failed =
            |error: &dyn fmt::Display| CantBrowse::Start((*name).into(), error.to_string());
        fs::create_dir_all(profile).map_err(|error| failed(&error))?;
        let (mut child, id, to, from) =
            system::spawn(program, profile).map_err(|error| failed(&error))?;
        let wire = Wire::new(to, from).map_err(|error| failed(&error))?;
        // From here on it ends when this does, whatever goes wrong.
        let group = Group {
            wire: Arc::clone(&wire),
            id,
            is_gone: Arc::default(),
        };
        // Its pipe says so too, but not when another program that was started
        // at the same moment holds on to it, and a moment too soon.
        let (own, is_gone) = (Arc::clone(&wire), Arc::clone(&group.is_gone));
        let waits = thread::Builder::new().name("browser's end".to_owned());
        let waits = waits.spawn(move || {
            drop(child.wait());
            is_gone.store(true, Ordering::Release);
            own.end();
        });
        waits.map_err(|error| failed(&error))?;
        let call = |method: &str, params: Json| {
            let command = Command {
                session: "",
                method,
                params,
                most: TO_START,
            };
            wire.call(&command).map_err(|error| match error {
                CantBrowse::Gone => failed(&system::why_it_ended(&group.id)),
                CantBrowse::TooLong(most) => {
                    failed(&format!("it said nothing for {} seconds", most.as_secs()))
                }
                other => other,
            })
        };
        let about = call("Browser.getVersion", json!({}))?;
        // What pages want to put on this Mac stays with them.
        call("Browser.setDownloadBehavior", json!({"behavior": "deny"}))?;
        let open = Arc::new(Mutex::new(Open {
            sessions: HashMap::new(),
            last: Instant::now(),
        }));
        let (own, to) = (Arc::clone(&open), Arc::downgrade(&wire));
        let hears = move |method: &str, params: &Json| {
            if let Some(wire) = to.upgrade() {
                keep_in_place(&wire, &own, method, &params["targetInfo"]);
            }
        };
        wire.listen("", Arc::new(hears));
        call("Target.setDiscoverTargets", json!({"discover": true}))?;
        let agent = about["userAgent"].as_str().unwrap_or_default();
        let product = about["product"].as_str().unwrap_or_default();
        let version = product.split_once('/').map_or("", |(_, rest)| rest);
        let version = version.split('.').next().unwrap_or_default();
        Ok(Self {
            agent: agent.replace("HeadlessChrome", "Chrome"),
            version: version.to_owned(),
            blind: kept.as_ref().map(|own| own.why.clone()),
            open,
            group,
            wire,
        })
    }
}

/// Lets a page that would open in a new window take the place of the one that
/// opens it. Nobody would see the window.
fn keep_in_place(wire: &Wire, open: &Mutex<Open>, method: &str, target: &Json) {
    let is_news = method == "Target.targetCreated" || method == "Target.targetInfoChanged";
    let part = |name: &str| target[name].as_str().filter(|own| !own.is_empty());
    let (Some(new), Some(opener), Some(url)) = (part("targetId"), part("openerId"), part("url"))
    else {
        return;
    };
    if !is_news || url.starts_with("about:") {
        return;
    }
    let open = lock(open);
    let is_open = open.sessions.contains_key(new);
    if let Some(session) = open.sessions.get(opener).filter(|_| !is_open) {
        wire.tell("", "Target.closeTarget", json!({"targetId": new}));
        wire.tell(session, "Page.navigate", json!({"url": url}));
    }
}

/// The browser and its helpers, which end with this.
struct Group {
    wire: Arc<Wire>,
    id: system::Id,
    /// Whether the browser itself has ended.
    is_gone: Arc<AtomicBool>,
}

impl Group {
    /// Ends all of them at once, if they are still there.
    fn end(&self) {
        if !self.is_gone.load(Ordering::Acquire) {
            system::end(&self.id);
        }
    }

    /// Whether it ends by itself before long.
    fn ends(&self) -> bool {
        let start = Instant::now();
        while !self.is_gone.load(Ordering::Acquire) && start.elapsed() < TO_END {
            thread::sleep(Duration::from_millis(5));
        }
        self.is_gone.load(Ordering::Acquire)
    }

    /// Waits until it has ended, and sees to it when that takes too long.
    fn finish(&self) {
        if !self.ends() {
            self.end();
            self.ends();
        }
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        // This way it writes down what it wants to keep.
        self.wire.tell("", "Browser.close", json!({}));
        self.finish();
    }
}

#[cfg(test)]
#[path = "browser_tests.rs"]
mod tests;
