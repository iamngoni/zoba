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
    sync::{Arc, Mutex, MutexGuard, PoisonError, Weak},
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

/// How long it waits for another page after the last one has gone.
const STAYS: Duration = Duration::from_secs(60);

/// How it runs: without a window, alone, and without calling home.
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
    "--disable-features=Translate,MediaRouter,OptimizationHints,AutofillServerCommunication",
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
        let running = Arc::new(Running::start(found, &profile)?);
        self.watch(&running);
        *own = Some(Arc::clone(&running));
        Ok(running)
    }

    /// Ends it when it has no pages. It starts again with the next one.
    pub fn rest(&self) {
        let mut own = lock(&self.0.running);
        let is_idle = own.as_ref().is_some_and(|own| Arc::strong_count(own) == 1);
        let last = own.take_if(|_| is_idle);
        drop(own);
        // This waits for it to end.
        drop(last);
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
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "it ends the browser when it goes")
    )]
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

    fn start(own: Found, profile: &Path) -> Result<Self, CantBrowse> {
        let Found {
            name,
            program,
            kept,
        } = own;
        let failed = |error: &dyn fmt::Display| CantBrowse::Start(name.into(), error.to_string());
        fs::create_dir_all(profile).map_err(|error| failed(&error))?;
        let (mut child, id, to, from) =
            system::spawn(&program, profile).map_err(|error| failed(&error))?;
        let wire = Wire::new(to, from).map_err(|error| failed(&error))?;
        // From here on it ends when this does, whatever goes wrong.
        let group = Group {
            wire: Arc::clone(&wire),
            id,
        };
        // Its pipe says so too, but not when another program that was started
        // at the same moment holds on to it.
        let own = Arc::clone(&wire);
        let waits = thread::Builder::new().name("browser's end".to_owned());
        let waits = waits.spawn(move || {
            drop(child.wait());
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
                CantBrowse::Gone => failed(&system::why_it_ended()),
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
            blind: kept.map(|own| own.why),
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
}

impl Group {
    /// Ends all of them at once, if they are still there.
    fn end(&self) {
        if !self.wire.is_over() {
            system::end(&self.id);
        }
    }

    /// Whether it has ended by itself before long.
    fn has_ended(&self) -> bool {
        let start = Instant::now();
        while !self.wire.is_over() && start.elapsed() < TO_END {
            thread::sleep(Duration::from_millis(5));
        }
        self.wire.is_over()
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        // This way it writes down what it wants to keep.
        self.wire.tell("", "Browser.close", json!({}));
        if !self.has_ended() {
            self.end();
            self.has_ended();
        }
    }
}

#[cfg(test)]
#[path = "browser_tests.rs"]
mod tests;
