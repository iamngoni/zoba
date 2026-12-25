//
//  Zoba
//  state.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What is known of a page from the news its browser sends.

use std::{
    collections::VecDeque,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use serde_json::{Value as Json, json};

use crate::wire::OVER;

/// The world on each page that Zoba's own scripts are in.
pub(crate) const WORLD: &str = "zoba";

/// The most troubles and questions of a page that are kept.
const KEPT: usize = 30;

/// How much of what a page says is kept, in letters.
const LONGEST: usize = 400;

/// Something that happened on a page.
pub(crate) enum News<'a> {
    /// It looks different now. This is a picture of it, in base64, and what
    /// the browser needs to hear before it sends the next one.
    Frame(&'a str, Reply),
    /// It shows another address.
    Went,
    /// It is gone for good.
    Gone,
}

pub(crate) type Watcher = Arc<dyn Fn(News<'_>) + Send + Sync>;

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
    /// How often it went somewhere else.
    pub went: u64,
    /// Where Zoba's own scripts run.
    pub world: Option<u64>,
    /// Errors since somebody last asked.
    pub troubles: VecDeque<String>,
    /// What it asked in boxes that stop everything, since somebody last asked.
    pub questions: VecDeque<String>,
    pub is_gone: bool,
}

/// What a page needs to hear back.
pub(crate) type Reply = (&'static str, Json);

fn keep(all: &mut VecDeque<String>, words: &str) {
    let words = words.trim();
    let end = words.char_indices().nth(LONGEST);
    let own = end.map_or_else(
        || words.to_owned(),
        |(end, _)| format!("{}…", &words[..end]),
    );
    // Some say the same with every frame.
    if own.is_empty() || all.contains(&own) {
        return;
    }
    if all.len() >= KEPT {
        all.pop_front();
    }
    all.push_back(own);
}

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
                self.went += 1;
                self.is_loaded = false;
                self.is_quiet = false;
            }
            "Page.navigatedWithinDocument" if is_own(&params["frameId"]) => {
                text(&params["url"]).clone_into(&mut self.address);
                self.went += 1;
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
            "Runtime.exceptionThrown" => {
                let own = &params["exceptionDetails"];
                let words = own["exception"]["description"].as_str();
                keep(
                    &mut self.troubles,
                    words.unwrap_or_else(|| text(&own["text"])),
                );
            }
            "Runtime.consoleAPICalled" if params["type"] == "error" => {
                let parts = params["args"].as_array().into_iter().flatten();
                let parts = parts.map(|own| match &own["value"] {
                    Json::Null => text(&own["description"]).to_owned(),
                    Json::String(words) => words.clone(),
                    other => other.to_string(),
                });
                keep(&mut self.troubles, &parts.collect::<Vec<_>>().join(" "));
            }
            "Log.entryAdded" if params["entry"]["level"] == "error" => {
                let own = &params["entry"];
                let words = format!("{} {}", text(&own["text"]), text(&own["url"]));
                keep(&mut self.troubles, &words);
            }
            "Page.javascriptDialogOpening" => {
                let words = format!("{}: {}", text(&params["type"]), text(&params["message"]));
                if params["type"] != "beforeunload" {
                    keep(&mut self.questions, &words);
                }
                // Everything stands still until it is answered.
                let answer = json!({"accept": true, "promptText": params["defaultPrompt"]});
                return Some(("Page.handleJavaScriptDialog", answer));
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
    watcher: Mutex<Option<Watcher>>,
}

impl Sight {
    pub fn now(&self) -> MutexGuard<'_, Seen> {
        self.seen.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes in the news, and says what the browser needs to hear back.
    pub fn hear(&self, method: &str, params: &Json) -> Option<Reply> {
        let mut now = self.now();
        let (went, was_gone) = (now.went, now.is_gone);
        let reply = now.hear(method, params);
        let news = if now.is_gone && !was_gone {
            Some(News::Gone)
        } else if now.went != went {
            Some(News::Went)
        } else if method == "Page.screencastFrame" {
            let answer = json!({"sessionId": params["sessionId"]});
            let answer = ("Page.screencastFrameAck", answer);
            Some(News::Frame(text(&params["data"]), answer))
        } else {
            None
        };
        drop(now);
        self.changed.notify_all();
        let watcher = self.watcher.lock().unwrap_or_else(PoisonError::into_inner);
        let watcher = watcher.clone();
        match (news, watcher) {
            (Some(news), Some(watcher)) => watcher(news),
            // Nobody has a use for it any more.
            (Some(News::Frame(_, answer)), None) => return Some(answer),
            _ => {}
        }
        reply
    }

    pub fn watch(&self, watcher: Option<Watcher>) {
        *self.watcher.lock().unwrap_or_else(PoisonError::into_inner) = watcher;
    }

    /// Waits until a page is as somebody wants it, and says whether it is.
    pub fn wait(&self, most: Duration, is_so: impl Fn(&Seen) -> bool) -> bool {
        let isnt_so = |seen: &mut Seen| !seen.is_gone && !is_so(seen);
        let now = self.now();
        let waited = self.changed.wait_timeout_while(now, most, isnt_so);
        let (now, _) = waited.unwrap_or_else(PoisonError::into_inner);
        !now.is_gone && is_so(&now)
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
