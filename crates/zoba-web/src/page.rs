//
//  Zoba
//  page.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A page that is open.

mod hand;
mod look;

use std::{
    fmt,
    sync::{Arc, Mutex, PoisonError, Weak},
    time::{Duration, Instant},
};

use serde_json::{Value as Json, json};

pub use hand::{Button, Found, Pointed};
pub use look::{Area, Part, Picture};

use crate::{
    CantBrowse,
    browser::Running,
    state::{News, Reply, Sight, WORLD, Watcher},
    wire::{Command, Wire},
};

/// What Zoba does on pages.
const TOOLS: &str = include_str!("page/tools.js");

/// How long most commands may take.
pub(crate) const SOON: Duration = Duration::from_secs(20);

/// How long a page may go on getting things once it has loaded.
const QUIET: Duration = Duration::from_millis(2_500);

/// How long nothing may have been added to a page before it counts as ready.
/// Many put themselves together only once they have loaded.
const CALM: Duration = Duration::from_millis(300);

/// Commands that are about the browser and all of its pages.
const FOR_ALL: [&str; 6] = [
    "Browser.",
    "Target.",
    "SystemInfo.",
    "Tethering.",
    "Extensions.",
    "PWA.",
];

/// The screen a page is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    /// Its width, in the units of the page.
    pub w: u32,
    /// Its height.
    pub h: u32,
    /// How many pixels each unit has.
    pub density: f64,
    /// Whether it is touched, as phones and tablets are.
    pub is_touched: bool,
    /// Whether whoever looks prefers dark pages.
    pub is_dark: bool,
}

impl Default for Screen {
    fn default() -> Self {
        Self {
            w: 1440,
            h: 900,
            density: 2.0,
            is_touched: false,
            is_dark: false,
        }
    }
}

/// How a page came to be somewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arrival {
    /// Whether everything it asks for is there. Otherwise it is still loading.
    pub is_loaded: bool,
    /// What the server answered, such as 200 or 404. Zero for files.
    pub status: u16,
}

/// A page. It closes with its last clone.
#[derive(Clone)]
pub struct Page(Arc<Inner>);

struct Inner {
    running: Arc<Running>,
    target: String,
    session: String,
    sight: Arc<Sight>,
    screen: Mutex<Screen>,
}

impl fmt::Debug for Page {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Page").field(&self.address()).finish()
    }
}

impl PartialEq for Page {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        let wire = &self.running.wire;
        wire.forget(&self.session);
        self.running.take(&self.target);
        wire.tell("", "Target.closeTarget", json!({"targetId": self.target}));
    }
}

impl Page {
    pub(crate) fn open(running: &Arc<Running>, screen: Screen) -> Result<Self, CantBrowse> {
        let ask = |method: &str, params: Json| {
            running.wire.call(&Command {
                session: "",
                method,
                params,
                most: SOON,
            })
        };
        let text = |json: &Json| json.as_str().unwrap_or_default().to_owned();
        // A window each, so that all of them are seen as far as they know.
        let made = ask(
            "Target.createTarget",
            json!({"url": "about:blank", "newWindow": true}),
        )?;
        let target = text(&made["targetId"]);
        let session = ask(
            "Target.attachToTarget",
            json!({"targetId": target, "flatten": true}),
        );
        let session = text(&session?["sessionId"]);
        let sight = Arc::new(Sight::default());
        running.put(&target, &session);
        let page = Self(Arc::new(Inner {
            running: Arc::clone(running),
            target,
            session: session.clone(),
            sight: Arc::clone(&sight),
            screen: Mutex::new(screen),
        }));
        let (wire, own) = (Arc::downgrade(&running.wire), session.clone());
        running.wire.listen(
            &session,
            Arc::new(move |method, params| {
                let reply = sight.hear(method, params);
                if let (Some((method, params)), Some(wire)) = (reply, wire.upgrade()) {
                    wire.tell(&own, method, params);
                }
            }),
        );
        let frames = page.call("Page.getFrameTree", json!({}))?;
        let frame = &frames["frameTree"]["frame"];
        {
            let mut seen = page.0.sight.now();
            seen.frame = text(&frame["id"]);
            seen.loader = text(&frame["loaderId"]);
            seen.address = text(&frame["url"]);
            seen.is_loaded = true;
        }
        for (method, params) in [
            ("Page.enable", json!({})),
            ("Page.setLifecycleEventsEnabled", json!({"enabled": true})),
            (
                "Page.addScriptToEvaluateOnNewDocument",
                json!({"source": TOOLS, "worldName": WORLD}),
            ),
            ("Runtime.enable", json!({})),
            ("Log.enable", json!({})),
        ] {
            page.call(method, params)?;
        }
        page.show_on(screen)?;
        Ok(page)
    }

    /// Gives the page a command, and waits for the answer.
    fn call(&self, method: &str, params: Json) -> Result<Json, CantBrowse> {
        self.call_for(method, params, SOON)
    }

    fn call_for(&self, method: &str, params: Json, most: Duration) -> Result<Json, CantBrowse> {
        if self.is_gone() {
            return Err(CantBrowse::Gone);
        }
        self.0.running.wire.call(&Command {
            session: &self.0.session,
            method,
            params,
            most,
        })
    }

    fn tell(&self, method: &str, params: Json) {
        self.0.running.wire.tell(&self.0.session, method, params);
    }

    /// Any command of the `DevTools` protocol that is about this page.
    ///
    /// # Errors
    ///
    /// Says why the browser won't, or that it is about more than this page.
    pub fn command(&self, method: &str, params: Json) -> Result<Json, CantBrowse> {
        if FOR_ALL.iter().any(|domain| method.starts_with(domain)) {
            return Err(CantBrowse::Refused {
                method: method.to_owned(),
                why: "it is about the whole browser, which others use too".to_owned(),
            });
        }
        let went = self.0.sight.now().went;
        let answer = self.call_for(method, params, Duration::from_secs(60))?;
        // One that goes somewhere is done when the page is there.
        if method == "Page.navigate" || method == "Page.reload" {
            let is_there = |seen: &crate::state::Seen| seen.went > went && seen.is_loaded;
            self.0.sight.wait(SOON, is_there);
        }
        Ok(answer)
    }

    /// Whether it can't be used any more.
    #[must_use]
    pub fn is_gone(&self) -> bool {
        self.0.sight.now().is_gone
    }

    /// Where it is.
    #[must_use]
    pub fn address(&self) -> String {
        self.0.sight.now().address.clone()
    }

    /// Whether it is still getting what it needs.
    #[must_use]
    pub fn is_loading(&self) -> bool {
        !self.0.sight.now().is_loaded
    }

    /// The errors it had since somebody last asked.
    #[must_use]
    pub fn troubles(&self) -> Vec<String> {
        self.0.sight.now().troubles.drain(..).collect()
    }

    /// What it asked in boxes that stop everything, since somebody last asked.
    /// All of them were answered with yes.
    #[must_use]
    pub fn questions(&self) -> Vec<String> {
        self.0.sight.now().questions.drain(..).collect()
    }

    /// The screen it is on.
    #[must_use]
    pub fn screen(&self) -> Screen {
        let screen = self.0.screen.lock();
        *screen.unwrap_or_else(PoisonError::into_inner)
    }

    /// Puts it on another screen.
    ///
    /// # Errors
    ///
    /// Fails when the page has gone.
    pub fn show_on(&self, screen: Screen) -> Result<(), CantBrowse> {
        let was = self.screen();
        let (w, h) = (screen.w.clamp(1, 10_000), screen.h.clamp(1, 10_000));
        self.call(
            "Emulation.setDeviceMetricsOverride",
            json!({
                "width": w, "height": h, "screenWidth": w, "screenHeight": h,
                "deviceScaleFactor": screen.density.clamp(0.1, 8.0),
                "mobile": screen.is_touched,
            }),
        )?;
        let agent = &self.0.running.agent;
        let version = &self.0.running.version;
        // Some sites send phones another page, and ask only for the name.
        let agent = if screen.is_touched {
            format!(
                "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) \
                 Chrome/{version}.0.0.0 Mobile Safari/537.36"
            )
        } else {
            agent.clone()
        };
        let brands = json!([
            {"brand": "Chromium", "version": version},
            {"brand": "Google Chrome", "version": version},
        ]);
        let platform = if screen.is_touched {
            "Android"
        } else {
            match std::env::consts::OS {
                "macos" => "macOS",
                "windows" => "Windows",
                _ => "Linux",
            }
        };
        self.call(
            "Emulation.setUserAgentOverride",
            json!({"userAgent": agent, "userAgentMetadata": {
                "brands": brands, "platform": platform, "platformVersion": "", "architecture": "",
                "model": "", "mobile": screen.is_touched,
            }}),
        )?;
        if screen.is_touched || was.is_touched {
            self.call(
                "Emulation.setTouchEmulationEnabled",
                json!({"enabled": screen.is_touched, "maxTouchPoints": 5}),
            )?;
        }
        let scheme = if screen.is_dark { "dark" } else { "light" };
        self.call(
            "Emulation.setEmulatedMedia",
            json!({"features": [{"name": "prefers-color-scheme", "value": scheme}]}),
        )?;
        *self.0.screen.lock().unwrap_or_else(PoisonError::into_inner) = screen;
        Ok(())
    }

    /// Has everything on the page stand still, so that it costs nothing while
    /// nobody looks, or go on. To the page that is as if it were in a tab
    /// behind others. Taking a picture sets it going again, and so can the
    /// opening of another page.
    pub fn hold(&self, is_held: bool) {
        // A page that has the user's attention can't be stopped, and one that
        // was stopped doesn't draw until it has it again.
        let focus = json!({"enabled": !is_held});
        let state = if is_held { "frozen" } else { "active" };
        let focus = ("Emulation.setFocusEmulationEnabled", focus);
        let state = ("Page.setWebLifecycleState", json!({"state": state}));
        let both = if is_held {
            [focus, state]
        } else {
            [state, focus]
        };
        for (method, params) in both {
            self.tell(method, params);
        }
    }

    /// Goes to an address, and waits until the page there is ready to be
    /// looked at.
    ///
    /// # Errors
    ///
    /// Says why there is no page.
    pub fn go(&self, address: &str, most: Duration) -> Result<Arrival, CantBrowse> {
        let until = Instant::now() + most;
        let too_long = |error| match error {
            CantBrowse::TooLong(_) => CantBrowse::Unreachable {
                address: address.to_owned(),
                why: format!("nothing came within {} seconds", most.as_secs()),
            },
            other => other,
        };
        let answer = self.call_for("Page.navigate", json!({"url": address}), most);
        let answer = answer.map_err(too_long)?;
        if let Some(why) = answer["errorText"].as_str().filter(|own| !own.is_empty()) {
            return Err(CantBrowse::Unreachable {
                address: address.to_owned(),
                why: spoken(why),
            });
        }
        // Without one it is only another place on the same page.
        if let Some(loader) = answer["loaderId"].as_str() {
            let left = until.saturating_duration_since(Instant::now());
            self.0.sight.wait(left, |seen| seen.loader == loader);
        }
        self.arrive(until)
    }

    /// Waits until the page that is loading is ready to be looked at.
    fn arrive(&self, until: Instant) -> Result<Arrival, CantBrowse> {
        let left = || until.saturating_duration_since(Instant::now());
        let is_loaded = self.0.sight.wait(left(), |seen| seen.is_loaded);
        if self.is_gone() {
            return Err(CantBrowse::Gone);
        }
        self.0.sight.wait(left().min(QUIET), |seen| seen.is_quiet);
        // Some pages go elsewhere at once, and take these with them.
        for _ in 0..3 {
            let most = left().clamp(Duration::from_millis(100), QUIET);
            let own = format!("settle({}, {})", most.as_millis(), CALM.as_millis());
            let settled = self.tool(&own);
            if settled.is_ok() || self.is_gone() {
                break;
            }
            self.0.sight.wait(left(), |seen| seen.is_loaded);
        }
        let status = self.tool("status()").unwrap_or_default();
        Ok(Arrival {
            is_loaded: is_loaded && !self.is_loading(),
            status: status
                .as_u64()
                .and_then(|own| own.try_into().ok())
                .unwrap_or(0),
        })
    }

    /// Waits until fonts and pictures are there, and what changed last is
    /// drawn.
    ///
    /// # Errors
    ///
    /// Fails when the page goes elsewhere meanwhile, or has gone.
    pub fn settle(&self, most: Duration) -> Result<(), CantBrowse> {
        self.tool(&format!("settle({})", most.as_millis()))
            .map(drop)
    }

    /// Goes down the whole page once and back, so that what only comes when
    /// somebody gets there is there.
    ///
    /// # Errors
    ///
    /// Fails when the page has gone.
    pub fn unroll(&self, most: Duration) -> Result<(), CantBrowse> {
        let script = format!("unroll({})", most.as_millis());
        self.tool_for(&script, most + SOON).map(drop)
    }

    /// Waits for something that the page does next: to go somewhere, or to
    /// stand still for a moment.
    pub(crate) fn follow(&self, went: u64) {
        // Links and forms take a moment until they go somewhere.
        let has_gone = |seen: &crate::state::Seen| seen.went != went;
        if self.0.sight.wait(Duration::from_millis(250), has_gone) {
            drop(self.arrive(Instant::now() + SOON));
        } else {
            drop(self.settle(Duration::from_millis(500)));
        }
    }

    /// Loads it again.
    ///
    /// # Errors
    ///
    /// Fails when the page has gone.
    pub fn reload(&self) -> Result<Arrival, CantBrowse> {
        let went = self.0.sight.now().went;
        self.call("Page.reload", json!({}))?;
        self.0.sight.wait(SOON, |seen| seen.went != went);
        self.arrive(Instant::now() + SOON)
    }

    /// Goes back to where it was before, or forward again. Whether there was
    /// anything.
    ///
    /// # Errors
    ///
    /// Fails when the page has gone.
    pub fn turn(&self, is_back: bool) -> Result<bool, CantBrowse> {
        let all = self.call("Page.getNavigationHistory", json!({}))?;
        let now = all["currentIndex"].as_i64().unwrap_or(0);
        let next = now + if is_back { -1 } else { 1 };
        let entry = usize::try_from(next).ok().map(|at| &all["entries"][at]);
        // The empty page everything starts with is nowhere to go back to.
        let entry = entry.filter(|own| !own["id"].is_null() && own["url"] != "about:blank");
        let Some(entry) = entry else { return Ok(false) };
        let went = self.0.sight.now().went;
        self.call(
            "Page.navigateToHistoryEntry",
            json!({"entryId": entry["id"]}),
        )?;
        self.0.sight.wait(SOON, |seen| seen.went != went);
        self.arrive(Instant::now() + SOON)?;
        Ok(true)
    }

    /// What the page calls itself.
    #[must_use]
    pub fn title(&self) -> String {
        let title = self.run("document.title").unwrap_or_default();
        title.as_str().unwrap_or_default().trim().to_owned()
    }

    /// Runs JavaScript on the page, as it does itself, and gives what comes of
    /// it.
    ///
    /// # Errors
    ///
    /// Says what the script did wrong.
    pub fn run(&self, script: &str) -> Result<Json, CantBrowse> {
        const HELD: &str = "zoba";
        let most = Duration::from_secs(60);
        let ask = json!({
            "expression": script, "awaitPromise": true, "objectGroup": HELD,
            "userGesture": true, "replMode": true,
        });
        let answer = self.call_for("Runtime.evaluate", ask, most)?;
        let held = answer["result"]["objectId"].as_str();
        let Some(held) = held.filter(|_| answer["exceptionDetails"].is_null()) else {
            return result_of(&answer);
        };
        // What it ends with may still have to come.
        let ask = json!({
            "objectId": held, "functionDeclaration": "function () { return this; }",
            "awaitPromise": true, "returnByValue": true,
        });
        let answer = self.call_for("Runtime.callFunctionOn", ask, most);
        self.tell("Runtime.releaseObjectGroup", json!({"objectGroup": HELD}));
        result_of(&answer?)
    }

    /// Runs JavaScript in Zoba's own world: with the same document, but out of
    /// sight of the page's scripts, and without them. Gives what comes of it.
    ///
    /// # Errors
    ///
    /// Says what the script did wrong.
    pub fn within(&self, script: &str, most: Duration) -> Result<Json, CantBrowse> {
        let world = self.world()?;
        let ask = json!({
            "expression": script, "contextId": world, "awaitPromise": true,
            "returnByValue": true, "userGesture": true,
        });
        result_of(&self.call_for("Runtime.evaluate", ask, most)?)
    }

    /// Runs one of Zoba's own functions.
    fn tool(&self, call: &str) -> Result<Json, CantBrowse> {
        self.tool_for(call, SOON)
    }

    fn tool_for(&self, call: &str, most: Duration) -> Result<Json, CantBrowse> {
        self.within(&format!("zoba.{call}"), most)
    }

    /// The file behind an address that the page shows, such as a picture,
    /// without asking for it again where the browser still has it. Getting it
    /// may take `most`.
    ///
    /// # Errors
    ///
    /// Fails when the browser doesn't have it and can't get it.
    pub fn file(&self, address: &str, most: Duration) -> Result<Vec<u8>, CantBrowse> {
        let frame = self.0.sight.now().frame.clone();
        let nothing = || CantBrowse::Nothing(format!("the file {address}"));
        let ask = json!({"frameId": frame, "url": address});
        // What is written in an address or made by the page isn't a file to the
        // browser.
        let is_file = !address.starts_with("data:") && !address.starts_with("blob:");
        if is_file && let Ok(own) = self.call("Page.getResourceContent", ask) {
            let text = own["content"].as_str().unwrap_or_default();
            let is_coded = own["base64Encoded"] == json!(true);
            let file = if is_coded {
                look::decoded(text)
            } else {
                Some(text.as_bytes().to_vec())
            };
            return file.filter(|own| !own.is_empty()).ok_or_else(nothing);
        }
        // It may have let go of it, or never have got it over the network.
        let got = self.tool_for(&format!("file({})", json!(address)), most)?;
        let file = got.as_str().and_then(look::decoded);
        file.filter(|own| !own.is_empty()).ok_or_else(nothing)
    }

    /// The world of Zoba's own scripts on the document that is there now.
    fn world(&self) -> Result<u64, CantBrowse> {
        let (world, frame) = {
            let seen = self.0.sight.now();
            (seen.world, seen.frame.clone())
        };
        if let Some(world) = world {
            return Ok(world);
        }
        // The first page of all has none.
        let made = self.call(
            "Page.createIsolatedWorld",
            json!({"frameId": frame, "worldName": WORLD}),
        )?;
        let world = made["executionContextId"]
            .as_u64()
            .ok_or(CantBrowse::Gone)?;
        self.call(
            "Runtime.evaluate",
            json!({"expression": TOOLS, "contextId": world}),
        )?;
        self.0.sight.now().world = Some(world);
        Ok(world)
    }

    /// Tells somebody whenever the page looks different, goes somewhere or is
    /// gone. They must not wait for the page while they are told. Pictures are
    /// at most as large as a side of `most`, and have one pixel to a unit. No
    /// more than two are on their way: the next one comes when one of them has
    /// been dropped.
    ///
    /// # Errors
    ///
    /// Fails when the page has gone.
    pub fn watch(
        &self,
        most: u32,
        hears: impl Fn(Change) + Send + Sync + 'static,
    ) -> Result<(), CantBrowse> {
        let (wire, session) = (
            Arc::downgrade(&self.0.running.wire),
            Arc::<str>::from(self.0.session.as_str()),
        );
        let watcher: Watcher = Arc::new(move |news| {
            hears(match news {
                News::Frame(picture, answer) => Change::Looks(Frame {
                    file: look::decoded(picture).unwrap_or_default(),
                    answer: Some(answer),
                    wire: Weak::clone(&wire),
                    session: Arc::clone(&session),
                }),
                News::Went => Change::Went,
                News::Gone => Change::Gone,
            });
        });
        self.0.sight.watch(Some(watcher));
        self.call(
            "Page.startScreencast",
            json!({"format": "jpeg", "quality": 80, "maxWidth": most, "maxHeight": most}),
        )?;
        Ok(())
    }

    /// Stops telling.
    pub fn rest(&self) {
        self.0.sight.watch(None);
        self.tell("Page.stopScreencast", json!({}));
    }
}

/// A quick picture of a page that somebody watches. The browser goes on
/// drawing for them when it is dropped.
pub struct Frame {
    file: Vec<u8>,
    answer: Option<Reply>,
    wire: Weak<Wire>,
    session: Arc<str>,
}

impl Frame {
    /// The picture, as a JPEG file.
    #[must_use]
    pub fn file(&self) -> &[u8] {
        &self.file
    }
}

impl fmt::Debug for Frame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Frame").field(&self.file.len()).finish()
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        if let (Some((method, params)), Some(wire)) = (self.answer.take(), self.wire.upgrade()) {
            wire.tell(&self.session, method, params);
        }
    }
}

/// Something that happened on a page.
#[derive(Debug)]
pub enum Change {
    /// It looks different.
    Looks(Frame),
    /// It shows another address.
    Went,
    /// It is gone for good.
    Gone,
}

/// What came of a script.
fn result_of(answer: &Json) -> Result<Json, CantBrowse> {
    let wrong = &answer["exceptionDetails"];
    if wrong.is_null() {
        let own = &answer["result"];
        // Some values have no JSON, such as NaN and elements.
        let other = || {
            own.get("unserializableValue")
                .or_else(|| own.get("description"))
        };
        return Ok(own.get("value").or_else(other).cloned().unwrap_or_default());
    }
    let thrown = &wrong["exception"];
    let words = thrown["description"]
        .as_str()
        .or_else(|| thrown["value"].as_str());
    let words = words
        .or_else(|| wrong["text"].as_str())
        .unwrap_or("it threw something");
    // Where in the browser that was helps nobody.
    let words = words
        .lines()
        .filter(|line| !line.trim_start().starts_with("at "));
    let words = words.collect::<Vec<_>>().join("\n");
    Err(CantBrowse::Script(words))
}

/// Why an address can't be opened, for people.
fn spoken(why: &str) -> String {
    let own = why.strip_prefix("net::ERR_").unwrap_or(why);
    let words = match own {
        "CONNECTION_REFUSED" => "nothing answers there. Is its server running?",
        "NAME_NOT_RESOLVED" => "there is no such address",
        "INTERNET_DISCONNECTED" => return format!("{} isn't online", crate::HERE),
        "FILE_NOT_FOUND" => "there is no such file",
        "ABORTED" => "it is no page, but something to download",
        "INVALID_URL" => "it isn't an address",
        "TIMED_OUT" | "CONNECTION_TIMED_OUT" => "nothing answers there",
        "CONNECTION_CLOSED" | "CONNECTION_RESET" | "EMPTY_RESPONSE" => {
            "its server hung up without an answer"
        }
        own if own.starts_with("CERT_") => "its certificate can't be trusted",
        "SSL_PROTOCOL_ERROR" => "it doesn't speak https",
        _ => return own.to_lowercase().replace('_', " "),
    };
    words.to_owned()
}

#[cfg(test)]
#[path = "page_tests.rs"]
mod tests;
