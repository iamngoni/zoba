//
//  Zoba
//  page.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A page that is open.

mod look;

use std::{
    fmt,
    sync::Arc,
    time::{Duration, Instant},
};

use serde_json::{Value as Json, json};

pub use look::{Area, Part, Picture};

use crate::{
    CantBrowse,
    address::path_of,
    browser::Running,
    state::{Sight, WORLD},
    wire::Command,
};

/// What Zoba does on pages.
const TOOLS: &str = concat!(include_str!("page/tools.js"), include_str!("page/walk.js"));

/// How long most commands may take.
pub(crate) const SOON: Duration = Duration::from_secs(20);

/// How long a page may go on getting things once it has loaded.
const QUIET: Duration = Duration::from_millis(2_500);

/// How long nothing may have been added to a page before it counts as ready.
/// Many put themselves together only once they have loaded.
const CALM: Duration = Duration::from_millis(300);

/// How long a page may look the same before it counts as standing still.
const STILL: Duration = Duration::from_millis(80);

/// How long to look at something that moves. What goes on for longer mostly
/// does so for ever.
const MOVING: Duration = Duration::from_millis(1_500);

/// The same right after something that has gone on for longer.
const STILL_MOVING: Duration = Duration::from_millis(400);

/// How long to look in any case, however little time there is left.
const LOOKING: Duration = Duration::from_millis(120);

/// How long all the pictures of a page may take that weren't asked for before
/// somebody got there. It only takes so long while they are coming.
const PICTURES: Duration = Duration::from_secs(12);

/// How long something may take to come back to the top of a page that went
/// along with whoever scrolled.
const BACK: Duration = Duration::from_secs(3);

/// How long the way down a page may take. Much draws itself then.
const WAY: Duration = Duration::from_secs(10);

/// How far down a page to go. Some never end.
const FAR: f64 = 60_000.0;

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
    screen: Screen,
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
            screen,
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
        ] {
            page.call(method, params)?;
        }
        page.show()?;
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
    /// Says why the browser won't.
    pub fn command(&self, method: &str, params: Json) -> Result<Json, CantBrowse> {
        self.call_for(method, params, Duration::from_secs(60))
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

    /// The screen it is on.
    #[must_use]
    pub fn screen(&self) -> Screen {
        self.0.screen
    }

    /// Puts it on its screen.
    fn show(&self) -> Result<(), CantBrowse> {
        let screen = self.screen();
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
        if screen.is_touched {
            self.call(
                "Emulation.setTouchEmulationEnabled",
                json!({"enabled": true, "maxTouchPoints": 5}),
            )?;
        }
        let scheme = if screen.is_dark { "dark" } else { "light" };
        self.call(
            "Emulation.setEmulatedMedia",
            json!({"features": [{"name": "prefers-color-scheme", "value": scheme}]}),
        )?;
        Ok(())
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
            let blind = self.0.running.blind.as_deref();
            return Err(unreachable(address, why, blind));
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
            is_loaded: is_loaded && self.0.sight.now().is_loaded,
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

    /// Waits until nothing moves any more of what can be seen, but no longer
    /// than `most`. Says whether it stands still.
    ///
    /// # Errors
    ///
    /// Fails when the page has gone.
    pub fn still(&self, most: Duration) -> Result<bool, CantBrowse> {
        // The browser sends a picture whenever something looks different. How
        // it looks doesn't matter here, so they are as small as can be.
        let small = json!({"format": "jpeg", "quality": 1, "maxWidth": 16, "maxHeight": 16});
        self.call("Page.startScreencast", small)?;
        let start = Instant::now();
        let is_still = loop {
            if !self
                .0
                .sight
                .rest(STILL, most.saturating_sub(start.elapsed()))
            {
                break false;
            }
            // A computer with much to do may only be late with the next one.
            let now = Instant::now();
            self.tool("drawn(1000)")?;
            if !self.0.sight.has_drawn_since(now) {
                break true;
            }
        };
        self.tell("Page.stopScreencast", json!({}));
        Ok(is_still)
    }

    /// Goes down the whole page and back, or only to the part of it that a CSS
    /// selector means, so that what only comes when somebody gets there is
    /// there, and what draws itself then is done. Where much moves or pictures
    /// are slow to come that takes `most`.
    ///
    /// # Errors
    ///
    /// Fails when the page has gone.
    pub fn unroll(&self, what: Option<&str>, most: Duration) -> Result<(), CantBrowse> {
        let (end, until) = (Instant::now() + most, Instant::now() + WAY.min(most / 2));
        let left = || until.saturating_duration_since(Instant::now());
        // As much of some time as there is.
        let up_to = |own: Duration| {
            let left = end.saturating_duration_since(Instant::now());
            own.min(left).max(LOOKING).as_millis()
        };
        let mut before = None;
        // Some of it waits for somebody to come again before it shows itself.
        for _ in 0..2 {
            let way = self.tool(&format!("way({})", json!(what)))?;
            let side = |name: &str| way[name].as_f64().unwrap_or(0.0);
            let count = way["count"].as_u64();
            if before.is_some_and(|before| before == count || left().is_zero()) {
                break;
            }
            before = Some(count);
            let (mut at, mut to, mut moves) = (side("from"), side("to").min(FAR), false);
            loop {
                // Some of it has to be seen as a whole. Without much time that
                // matters less than to get to all of it.
                let next = |share: f64| (side("seen") * share).max(200.0);
                let stops = |share: f64| (to - at - side("seen")).max(0.0) / next(share) + 1.0;
                let is_short = left().as_secs_f64() < stops(0.4) * 2.0 * LOOKING.as_secs_f64();
                let share = if is_short { 0.8 } else { 0.4 };
                // What one stop doesn't need is for the others.
                let fair = left().div_f64(stops(share)) * 3;
                let now = self.tool(&format!("step({at})"))?;
                to = now.as_f64().unwrap_or(to).min(FAR);
                let most = fair.clamp(LOOKING, MOVING);
                self.tool(&format!("rest({})", most.as_millis()))?;
                moves = !self.still(most.min(if moves { STILL_MOVING } else { MOVING }))?;
                self.tool("keep()")?;
                if at + side("seen") >= to {
                    break;
                }
                at += next(share);
            }
            self.tool(&format!("step({})", side("at")))?;
            // What was seen may have asked for more.
            let most = up_to(PICTURES);
            self.tool(&format!("settle({most}, {}, true)", CALM.as_millis()))?;
        }
        // What goes along with whoever scrolls comes back to the top as well.
        self.tool(&format!("rest({})", up_to(BACK)))?;
        self.still(MOVING)?;
        self.tool(&format!("films({})", up_to(QUIET)))?;
        Ok(())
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

/// What there is to say when an address can't be opened. `blind` is why the
/// browser doesn't see some files, which are there all the same.
fn unreachable(address: &str, why: &str, blind: Option<&str>) -> CantBrowse {
    let blind = blind.filter(|_| path_of(address).is_some_and(|own| own.exists()));
    CantBrowse::Unreachable {
        address: address.to_owned(),
        why: blind.map_or_else(|| spoken(why), str::to_owned),
    }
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
