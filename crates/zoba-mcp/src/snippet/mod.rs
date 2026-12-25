//
//  Zoba
//  mod.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Runs the JavaScript that agents read and change designs with.

mod host;
mod pictures;
mod ready;
mod sizes;
mod wishes;

use std::{collections::VecDeque, time::Duration};

use serde_json::{Value as Json, json};
use zoba_script::{Job, Limits, Ran, Sandbox, ScriptError};

pub(crate) use host::{Hands, Stash, Work, edited, mime_of, read_picture, text_of};
pub(crate) use ready::{color, look, ready};
pub(crate) use wishes::Errand;

use crate::args::Answer;

const PRELUDE: &str = include_str!("prelude.js");

/// How much a snippet may use. The work Zoba does for it doesn't count.
const LIMITS: Limits = Limits {
    time: Duration::from_secs(10),
    memory: 256 << 20,
};

/// How many failed snippets can still be mended.
const KEPT: usize = 20;

/// What a snippet is called in errors.
const FILE: &str = "snippet.js";

/// Where the snippets of one agent for one design run. What they keep in
/// globals is there for the next one.
#[derive(Debug, Default)]
pub(crate) struct Bench {
    sandbox: Option<Sandbox>,
    failed: VecDeque<(usize, String)>,
    count: usize,
    /// Whether what the last snippet left behind has to go, because what it
    /// did to the design never happened.
    is_undone: bool,
}

impl Bench {
    /// Runs a snippet. Whatever it leaves behind is forgotten unless
    /// [`Self::keep`] is called.
    pub fn run(&mut self, code: &str, hands: &mut Hands<'_>) -> Result<Ran, ScriptError> {
        let sandbox = match self.sandbox.take() {
            Some(sandbox) => sandbox,
            None => Sandbox::new(LIMITS, PRELUDE)?,
        };
        let sandbox = self.sandbox.insert(sandbox);
        let job = Job {
            file: FILE.to_owned(),
            source: code.to_owned(),
            given: json!({"forget": self.is_undone}),
            fresh: false,
            shows_last: true,
        };
        self.is_undone = true;
        Ok(sandbox.run(job, hands))
    }

    /// Keeps what the last snippet left behind for the next one.
    pub const fn keep(&mut self) {
        self.is_undone = false;
    }

    /// Remembers a snippet that didn't work, and gives it a number.
    pub fn failed(&mut self, code: String) -> usize {
        self.count += 1;
        self.failed.push_back((self.count, code));
        if self.failed.len() > KEPT {
            self.failed.pop_front();
        }
        self.count
    }

    /// A snippet that didn't work, with some of its text changed. Without a
    /// number it is the last one.
    pub fn mended(&self, number: Option<usize>, changes: &Json) -> Answer<String> {
        let found = match number {
            None => self.failed.back(),
            Some(number) => self.failed.iter().find(|(own, _)| *own == number),
        };
        let Some((_, code)) = found else {
            return Err(if self.failed.is_empty() {
                "there is no snippet that failed, so there is nothing to fix. Give `code`"
                    .to_owned()
            } else {
                let numbers = self.failed.iter().map(|(number, _)| number.to_string());
                format!(
                    "that snippet isn't kept any more. These are: {}",
                    numbers.collect::<Vec<_>>().join(", ")
                )
            });
        };
        edited(code, changes)
    }
}

/// The line of a snippet that an error is about, with its number.
pub(crate) fn line_of(code: &str, line: usize) -> Option<String> {
    let text = code.lines().nth(line.checked_sub(1)?)?.trim();
    let mut letters = text.chars();
    let start: String = letters.by_ref().take(160).collect();
    let end = if letters.next().is_some() { "…" } else { "" };
    (!start.is_empty()).then(|| format!("{line} | {start}{end}"))
}

#[cfg(test)]
#[path = "snippet_tests.rs"]
mod tests;
