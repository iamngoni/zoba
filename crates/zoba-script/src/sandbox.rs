//
//  Zoba
//  sandbox.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Runs JavaScript that nobody has checked.
//!
//! It gets no files, no network and no clock to wait on, and it is stopped
//! when it runs for too long or uses too much memory. It has a thread of its
//! own, so its stack is always the same size and whatever it asks for is
//! answered on the thread that ran it, which can borrow what it likes.

use std::{
    fmt,
    sync::mpsc::{Receiver, Sender, channel},
    thread::{self, JoinHandle},
    time::Duration,
};

use serde_json::Value as Json;

use crate::{ScriptError, engine::Engine};

/// How much stack a script's calls can take before JavaScript says they go too
/// deep: about as many calls as a browser lets it make. Only what is used is
/// ever taken from the computer.
/// The same calls take about twice as much on Windows.
pub(crate) const STACK: usize = if cfg!(windows) { 40 << 20 } else { 16 << 20 };

/// How much a script may use before it is stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// How long it may run, without the time it waits for answers.
    pub time: Duration,
    /// How many bytes it may keep.
    pub memory: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            time: Duration::from_secs(5),
            memory: 128 << 20,
        }
    }
}

/// Answers what a script asks for.
pub trait Host {
    /// Does what the function `name` says.
    ///
    /// # Errors
    ///
    /// Gives the message of the error that the script sees.
    fn call(&mut self, name: &str, args: Vec<Json>) -> Result<Json, String>;
}

/// Has nothing to answer.
impl Host for () {
    fn call(&mut self, name: &str, _: Vec<Json>) -> Result<Json, String> {
        Err(format!("`{name}` can't be used here"))
    }
}

/// Something to run.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    /// What the script is called in errors.
    pub file: String,
    /// The body of a function. What it returns is the result, and it can wait
    /// for promises.
    pub source: String,
    /// What the prelude gets ready with.
    pub given: Json,
    /// Whether to forget what earlier scripts left behind.
    pub fresh: bool,
    /// Whether what its last statement comes to is the result, when that is
    /// an expression and nothing is returned before it. So `find("Home")`
    /// alone gives what it finds.
    pub shows_last: bool,
}

/// How a run went.
#[derive(Clone, Debug, PartialEq)]
pub struct Ran {
    /// What the script returned. `None` when that is nothing.
    pub result: Result<Option<Json>, ScriptError>,
    /// The lines it wrote to the console.
    pub log: Vec<String>,
    /// Where in the result a number isn't one, such as `[3].x is NaN`.
    pub odd: Option<String>,
    /// Whether nothing was returned on purpose, and the result is only what
    /// the last statement came to.
    pub is_last: bool,
}

pub(crate) enum Order {
    Run(Box<Job>),
    Answer(Result<Json, String>),
}

pub(crate) enum Message {
    Ready(Result<(), ScriptError>),
    Call(String, Vec<Json>),
    Done(Box<Ran>),
}

/// A place to run scripts, one at a time.
pub struct Sandbox {
    orders: Option<Sender<Order>>,
    messages: Receiver<Message>,
    thread: Option<JoinHandle<()>>,
}

impl fmt::Debug for Sandbox {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sandbox").finish_non_exhaustive()
    }
}

impl Sandbox {
    /// Starts one.
    ///
    /// `prelude` is a JavaScript expression that gives a function. It is
    /// called with `host(name, ...values)`, which asks the [`Host`], and it
    /// returns another function that is called with [`Job::given`] before
    /// every script.
    ///
    /// # Errors
    ///
    /// When there is no room for it, or `prelude` has a mistake.
    pub fn new(limits: Limits, prelude: impl Into<String>) -> Result<Self, ScriptError> {
        let (orders, inbox) = channel();
        let (outbox, messages) = channel();
        let prelude = prelude.into();
        let thread = thread::Builder::new()
            .name("zoba-script".to_owned())
            .stack_size(STACK + (4 << 20))
            .spawn(move || Engine::work(limits, &prelude, inbox, outbox))
            .map_err(ScriptError::engine)?;
        let sandbox = Self {
            orders: Some(orders),
            messages,
            thread: Some(thread),
        };
        match sandbox.messages.recv() {
            Ok(Message::Ready(ready)) => ready.map(|()| sandbox),
            _ => Err(ScriptError::engine("it stopped at once")),
        }
    }

    /// Runs a script to its end.
    pub fn run(&mut self, job: Job, host: &mut dyn Host) -> Ran {
        self.send(Order::Run(Box::new(job)));
        loop {
            match self.messages.recv() {
                Ok(Message::Call(name, args)) => {
                    let answer = host.call(&name, args);
                    self.send(Order::Answer(answer));
                }
                Ok(Message::Done(ran)) => return *ran,
                Ok(Message::Ready(_)) => {}
                Err(_) => {
                    return Ran {
                        result: Err(ScriptError::engine("it stopped")),
                        log: Vec::new(),
                        odd: None,
                        is_last: false,
                    };
                }
            }
        }
    }

    /// A thread that is gone shows when the next message is waited for.
    fn send(&self, order: Order) {
        if let Some(orders) = &self.orders {
            drop(orders.send(order));
        }
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        self.orders = None;
        if let Some(thread) = self.thread.take() {
            drop(thread.join());
        }
    }
}

#[cfg(test)]
#[path = "sandbox_tests.rs"]
mod tests;
