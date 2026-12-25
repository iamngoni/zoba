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
    fmt, fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value as Json, json};

use crate::{
    CantBrowse, Page, Screen, find,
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

/// A browser of the user's that runs hidden, with a profile of its own. It
/// starts with the first page. Clones are the same browser.
#[derive(Clone)]
pub struct Browser(Arc<Inner>);

struct Inner {
    folders: Vec<PathBuf>,
    profile: PathBuf,
    running: Mutex<Option<Arc<Running>>>,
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
        Self(Arc::new(Inner {
            folders,
            profile,
            running: Mutex::default(),
        }))
    }

    /// What it is called, such as `Chrome`. `None` without one on this Mac.
    #[must_use]
    pub fn name(&self) -> Option<&'static str> {
        find::browser(&self.0.folders).map(|(name, _)| name)
    }

    /// Whether it runs just now.
    #[must_use]
    pub fn is_running(&self) -> bool {
        let running = self.0.running.lock();
        let running = running.unwrap_or_else(PoisonError::into_inner);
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
        let mut own = self
            .0
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(running) = own.as_ref().filter(|own| !own.wire.is_over()) {
            return Ok(Arc::clone(running));
        }
        let (name, program) = find::browser(&self.0.folders).ok_or(CantBrowse::Nobody)?;
        let running = Arc::new(Running::start(name, &program, &self.0.profile)?);
        *own = Some(Arc::clone(&running));
        Ok(running)
    }

    /// Ends it when it has no pages. It starts again with the next one.
    pub fn rest(&self) {
        let mut own = self
            .0
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let is_idle = own.as_ref().is_some_and(|own| Arc::strong_count(own) == 1);
        let last = own.take_if(|_| is_idle);
        drop(own);
        // This waits for it to end.
        drop(last);
    }
}

/// A browser while it runs. It ends with this.
pub(crate) struct Running {
    pub wire: Arc<Wire>,
    /// What it says it is to sites: the same as with a window.
    pub agent: String,
    /// Its version, such as `159`.
    pub version: String,
    /// The sessions of the pages that are open, by their targets.
    open: Arc<Mutex<HashMap<String, String>>>,
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "it ends the browser when it goes")
    )]
    group: Group,
}

impl Running {
    /// Remembers which session a page has.
    pub fn put(&self, target: &str, session: &str) {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        open.insert(target.to_owned(), session.to_owned());
    }

    pub fn take(&self, target: &str) {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        open.remove(target);
    }

    fn start(name: &str, program: &Path, profile: &Path) -> Result<Self, CantBrowse> {
        let failed = |error: &dyn fmt::Display| CantBrowse::Start(name.into(), error.to_string());
        fs::create_dir_all(profile).map_err(|error| failed(&error))?;
        let (mut child, id, to, from) =
            system::spawn(program, profile).map_err(|error| failed(&error))?;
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
                CantBrowse::Gone => failed(&"it ended at once"),
                CantBrowse::TooLong(most) => {
                    failed(&format!("it said nothing for {} seconds", most.as_secs()))
                }
                other => other,
            })
        };
        let about = call("Browser.getVersion", json!({}))?;
        // What pages want to put on this Mac stays with them.
        call("Browser.setDownloadBehavior", json!({"behavior": "deny"}))?;
        let open: Arc<Mutex<HashMap<String, String>>> = Arc::default();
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
            open,
            group,
            wire,
        })
    }
}

/// Lets a page that would open in a new window take the place of the one that
/// opens it. Nobody would see the window.
fn keep_in_place(wire: &Wire, open: &Mutex<HashMap<String, String>>, method: &str, target: &Json) {
    let is_news = method == "Target.targetCreated" || method == "Target.targetInfoChanged";
    let part = |name: &str| target[name].as_str().filter(|own| !own.is_empty());
    let (Some(new), Some(opener), Some(url)) = (part("targetId"), part("openerId"), part("url"))
    else {
        return;
    };
    if !is_news || url.starts_with("about:") {
        return;
    }
    let open = open.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(session) = open.get(opener).filter(|_| !open.contains_key(new)) {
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
