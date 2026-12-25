//
//  Zoba
//  wire.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Speaks with a browser through its pipe.
//!
//! Each message is JSON with a zero byte behind it. Commands have a number,
//! and answers come back with that. Everything else is news of a page, which
//! goes to whoever listens to that page.

use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Read, Write},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        mpsc::{self, RecvTimeoutError, Sender},
    },
    thread,
    time::Duration,
};

use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::CantBrowse;

/// Hears the news of a page: what happened, and more about it. It is told on
/// the thread that reads, so it may `tell` the browser something but never
/// wait for an answer.
pub(crate) type Listener = Arc<dyn Fn(&str, &Json) + Send + Sync>;

/// What a listener hears when nothing will come any more.
pub(crate) const OVER: &str = "over";

/// A command, and how long its answer may take.
pub(crate) struct Command<'a> {
    /// The page it is for. Empty for the browser itself.
    pub session: &'a str,
    pub method: &'a str,
    pub params: Json,
    pub most: Duration,
}

pub(crate) struct Wire {
    to: Mutex<Box<dyn Write + Send>>,
    state: Mutex<State>,
}

type Answer = Result<Json, String>;

/// Who waits for the answer of a page.
struct Waiting {
    session: String,
    tell: Sender<Answer>,
}

#[derive(Default)]
struct State {
    count: u64,
    waiting: HashMap<u64, Waiting>,
    listeners: HashMap<String, Listener>,
    is_over: bool,
}

/// What the browser writes.
#[derive(Deserialize)]
struct Message {
    id: Option<u64>,
    #[serde(default)]
    result: Json,
    error: Option<Refusal>,
    method: Option<String>,
    #[serde(default)]
    params: Json,
    #[serde(default, rename = "sessionId")]
    session: String,
}

#[derive(Deserialize)]
struct Refusal {
    message: String,
    data: Option<String>,
}

impl Wire {
    /// Begins to listen. That ends when the browser does.
    pub fn new(
        to: impl Write + Send + 'static,
        from: impl Read + Send + 'static,
    ) -> std::io::Result<Arc<Self>> {
        let wire = Arc::new(Self {
            to: Mutex::new(Box::new(to)),
            state: Mutex::default(),
        });
        let own = Arc::clone(&wire);
        let thread = thread::Builder::new().name("browser".to_owned());
        thread.spawn(move || own.read(from))?;
        Ok(wire)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn read(&self, from: impl Read) {
        let mut from = BufReader::with_capacity(1 << 16, from);
        let mut line = Vec::new();
        while from.read_until(0, &mut line).is_ok_and(|read| read > 0) {
            if line.last() == Some(&0) {
                line.pop();
            }
            if let Ok(message) = serde_json::from_slice(&line) {
                self.hear(message);
            }
            line.clear();
        }
        self.end();
    }

    /// Says to everybody that nothing will come any more.
    pub fn end(&self) {
        let mut state = self.state();
        state.is_over = true;
        // Whoever waits for an answer hears that there won't be one.
        state.waiting.clear();
        let listeners = std::mem::take(&mut state.listeners);
        drop(state);
        for listener in listeners.values() {
            listener(OVER, &Json::Null);
        }
    }

    fn hear(&self, message: Message) {
        let mut state = self.state();
        if let Some(id) = message.id {
            if let Some(waiting) = state.waiting.remove(&id) {
                let answer = match message.error {
                    Some(Refusal { message, data }) => {
                        let more = data.map_or_default(|data| format!(": {data}"));
                        Err(format!("{message}{more}"))
                    }
                    None => Ok(message.result),
                };
                // Somebody who has waited long enough doesn't hear it.
                drop(waiting.tell.send(answer));
            }
            return;
        }
        let listener = state.listeners.get(&message.session).cloned();
        drop(state);
        let method = message.method.as_deref().unwrap_or_default();
        if let Some(listener) = listener {
            listener(method, &message.params);
        }
        match method {
            "Inspector.targetCrashed" | "Inspector.detached" => self.lose(&message.session),
            "Target.detachedFromTarget" => {
                self.lose(message.params["sessionId"].as_str().unwrap_or_default());
            }
            _ => {}
        }
    }

    /// Tells everybody who waits for a page that it is gone. It will never
    /// answer.
    fn lose(&self, session: &str) {
        let mut state = self.state();
        if session.is_empty() {
            return;
        }
        state.waiting.retain(|_, own| own.session != session);
        let listener = state.listeners.remove(session);
        drop(state);
        if let Some(listener) = listener {
            listener(OVER, &Json::Null);
        }
    }

    /// Whether the browser has ended.
    pub fn is_over(&self) -> bool {
        self.state().is_over
    }

    /// Tells the news of a page to somebody from now on.
    pub fn listen(&self, session: &str, listener: Listener) {
        let mut state = self.state();
        if !state.is_over {
            state.listeners.insert(session.to_owned(), listener);
        }
    }

    pub fn forget(&self, session: &str) {
        self.state().listeners.remove(session);
    }

    /// Gives a command and waits for the answer.
    pub fn call(&self, command: &Command<'_>) -> Result<Json, CantBrowse> {
        let (tell, hear) = mpsc::channel();
        let id = self.send(command, Some(tell))?;
        let refused = |why: String| CantBrowse::Refused {
            method: command.method.to_owned(),
            why,
        };
        match hear.recv_timeout(command.most) {
            Ok(answer) => answer.map_err(refused),
            Err(RecvTimeoutError::Disconnected) => Err(CantBrowse::Gone),
            Err(RecvTimeoutError::Timeout) => {
                self.state().waiting.remove(&id);
                Err(CantBrowse::TooLong(command.most))
            }
        }
    }

    /// Gives a command whose answer nobody needs.
    pub fn tell(&self, session: &str, method: &str, params: Json) {
        let command = Command {
            session,
            method,
            params,
            most: Duration::ZERO,
        };
        // Without a browser there is nobody to tell.
        drop(self.send(&command, None));
    }

    fn send(
        &self,
        command: &Command<'_>,
        waiting: Option<Sender<Answer>>,
    ) -> Result<u64, CantBrowse> {
        let mut state = self.state();
        if state.is_over {
            return Err(CantBrowse::Gone);
        }
        state.count += 1;
        let id = state.count;
        let session = command.session;
        state.waiting.extend(waiting.map(|tell| {
            let session = session.to_owned();
            (id, Waiting { session, tell })
        }));
        drop(state);
        let mut message = json!({"id": id, "method": command.method, "params": command.params});
        if !command.session.is_empty() {
            message["sessionId"] = json!(command.session);
        }
        let mut line = message.to_string().into_bytes();
        line.push(0);
        let mut to = self.to.lock().unwrap_or_else(PoisonError::into_inner);
        if to.write_all(&line).and_then(|()| to.flush()).is_err() {
            self.state().waiting.remove(&id);
            return Err(CantBrowse::Gone);
        }
        Ok(id)
    }
}

#[cfg(test)]
#[path = "wire_tests.rs"]
mod tests;
