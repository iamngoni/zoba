//
//  Zoba
//  state.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What Zoba knows about a page from what the browser says by itself.

use std::{
    sync::{Condvar, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use serde_json::{Value as Json, json};

use crate::wire::OVER;

/// The world on each page that Zoba's own scripts are in.
pub(crate) const WORLD: &str = "zoba";

/// A page as it is now.
#[derive(Debug, Default)]
pub(crate) struct Seen {
    /// The frame that the page is.
    pub frame: String,
    /// What its document was loaded as.
    pub loader: String,
    pub address: String,
    /// Whether everything its document asks for is there.
    pub is_loaded: bool,
    /// Whether it has stopped getting more.
    pub is_quiet: bool,
    /// Where Zoba's own scripts run.
    pub world: Option<u64>,
    /// When it last looked different, while somebody wants to know.
    pub drawn: Option<Instant>,
    pub is_gone: bool,
}

/// What a page needs to hear back.
pub(crate) type Reply = (&'static str, Json);

fn text(json: &Json) -> &str {
    json.as_str().unwrap_or_default()
}

impl Seen {
    /// Takes in what the browser says.
    fn hear(&mut self, method: &str, params: &Json) -> Option<Reply> {
        let is_own = |frame: &Json| text(frame) == self.frame;
        match method {
            "Page.frameNavigated" if is_own(&params["frame"]["id"]) => {
                let frame = &params["frame"];
                let part = text(&frame["urlFragment"]);
                // A page of the browser's own that says why there is none.
                let address = frame["unreachableUrl"].as_str();
                let address = address.unwrap_or_else(|| text(&frame["url"]));
                self.address = format!("{address}{part}");
                text(&frame["loaderId"]).clone_into(&mut self.loader);
                self.is_loaded = false;
                self.is_quiet = false;
            }
            "Page.navigatedWithinDocument" if is_own(&params["frameId"]) => {
                text(&params["url"]).clone_into(&mut self.address);
            }
            "Page.lifecycleEvent" if is_own(&params["frameId"]) => {
                let is_this = text(&params["loaderId"]) == self.loader;
                match text(&params["name"]) {
                    "load" if is_this => self.is_loaded = true,
                    "networkAlmostIdle" if is_this => self.is_quiet = true,
                    _ => {}
                }
            }
            "Runtime.executionContextCreated" => {
                let context = &params["context"];
                if text(&context["name"]) == WORLD && is_own(&context["auxData"]["frameId"]) {
                    self.world = context["id"].as_u64();
                }
            }
            "Runtime.executionContextDestroyed" => {
                if self.world == params["executionContextId"].as_u64() {
                    self.world = None;
                }
            }
            "Runtime.executionContextsCleared" => self.world = None,
            "Page.javascriptDialogOpening" => {
                // Everything stands still until it is answered.
                let answer = json!({"accept": true, "promptText": params["defaultPrompt"]});
                return Some(("Page.handleJavaScriptDialog", answer));
            }
            "Page.screencastFrame" => {
                self.drawn = Some(Instant::now());
                let answer = json!({"sessionId": params["sessionId"]});
                return Some(("Page.screencastFrameAck", answer));
            }
            "Inspector.targetCrashed" | "Inspector.detached" | OVER => self.is_gone = true,
            _ => {}
        }
        None
    }
}

/// A page as it is now, for everybody who waits for it to be otherwise.
#[derive(Default)]
pub(crate) struct Sight {
    seen: Mutex<Seen>,
    changed: Condvar,
}

impl Sight {
    pub fn now(&self) -> MutexGuard<'_, Seen> {
        self.seen.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes in the news, and says what the browser needs to hear back.
    pub fn hear(&self, method: &str, params: &Json) -> Option<Reply> {
        let reply = self.now().hear(method, params);
        self.changed.notify_all();
        reply
    }

    /// Waits until a page is as somebody wants it, and says whether it is.
    pub fn wait(&self, most: Duration, is_so: impl Fn(&Seen) -> bool) -> bool {
        let isnt_so = |seen: &mut Seen| !seen.is_gone && !is_so(seen);
        let now = self.now();
        let waited = self.changed.wait_timeout_while(now, most, isnt_so);
        let (now, _) = waited.unwrap_or_else(PoisonError::into_inner);
        !now.is_gone && is_so(&now)
    }

    /// Whether a page has looked different after a moment.
    pub fn has_drawn_since(&self, moment: Instant) -> bool {
        self.now().drawn.is_some_and(|drawn| drawn > moment)
    }

    /// Waits until a page has looked the same for as long as `quiet`, and says
    /// whether it has.
    pub fn rest(&self, quiet: Duration, most: Duration) -> bool {
        let start = Instant::now();
        let mut now = self.now();
        now.drawn = Some(start);
        while !now.is_gone {
            let same = now.drawn.unwrap_or(start).elapsed();
            if same >= quiet {
                return true;
            }
            let left = most.saturating_sub(start.elapsed());
            if left.is_zero() {
                return false;
            }
            let waited = self
                .changed
                .wait_timeout(now, left.min(quiet.saturating_sub(same)));
            (now, _) = waited.unwrap_or_else(PoisonError::into_inner);
        }
        false
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
