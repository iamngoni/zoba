//
//  Zoba
//  steps.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What each author can take back, and make again.

use std::{collections::HashMap, sync::Arc};

use crate::{Note, Turn};

/// Something an author did, all of which is taken back at once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Step {
    /// The versions it made, oldest first.
    pub made: Vec<u64>,
    /// The ones that made and took back the same before, when it was done
    /// again.
    pub before: Vec<u64>,
}

impl Step {
    /// Whether a version is a part of it, or was before it was done again.
    fn holds(&self, revision: u64) -> bool {
        self.made.contains(&revision) || self.before.contains(&revision)
    }
}

/// The steps of one author, the latest last.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Steps {
    pub undo: Vec<Step>,
    pub redo: Vec<Step>,
}

/// The steps of everyone, by their [key](crate::Author::key).
///
/// These are worked out from the log alone, so they are the same after Zoba
/// was closed as they were before.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct AllSteps(HashMap<Arc<str>, Steps>);

/// Takes the last few steps, and gives one that is instead of them.
fn instead(steps: &mut Vec<Step>, count: usize, revision: u64) -> Step {
    let gone = steps.split_off(steps.len().saturating_sub(count));
    let gone = gone.into_iter();
    Step {
        made: vec![revision],
        before: gone
            .flat_map(|own| [own.before, own.made].concat())
            .collect(),
    }
}

impl AllSteps {
    /// Works them out from changes, oldest first.
    pub fn of<'a>(notes: impl IntoIterator<Item = &'a Note>) -> Self {
        let mut all = Self::default();
        for note in notes {
            all.add(note);
        }
        all
    }

    /// Takes in the next change.
    pub fn add(&mut self, note: &Note) {
        let step = Step {
            made: vec![note.revision],
            before: Vec::new(),
        };
        let mine = self.0.entry(note.by.key().into()).or_default();
        match &note.turn {
            Turn::Undo(count) => {
                let step = instead(&mut mine.undo, *count, note.revision);
                mine.redo.push(step);
            }
            Turn::Redo(count) => {
                let step = instead(&mut mine.redo, *count, note.revision);
                mine.undo.push(step);
            }
            Turn::More if !mine.undo.is_empty() => {
                mine.redo.clear();
                mine.undo.last_mut().into_iter().for_each(|last| {
                    last.made.push(note.revision);
                });
            }
            // What was taken back can still be made again.
            Turn::With(revision) => {
                let own = |step: &&mut Step| step.holds(*revision);
                match mine.undo.iter_mut().rev().find(own) {
                    Some(step) => step.made.push(note.revision),
                    None => mine.undo.push(step),
                }
            }
            Turn::New | Turn::More | Turn::Back { .. } => {
                mine.redo.clear();
                mine.undo.push(step);
            }
        }
        if let Turn::Back { whose, steps } = &note.turn
            && let Some(theirs) = self.0.get_mut(whose)
        {
            let left = theirs.undo.len().saturating_sub(*steps);
            theirs.undo.truncate(left);
        }
    }

    /// What an author did.
    pub fn whose(&self, key: &str) -> &Steps {
        static NONE: Steps = Steps {
            undo: Vec::new(),
            redo: Vec::new(),
        };
        self.0.get(key).unwrap_or(&NONE)
    }
}

#[cfg(test)]
#[path = "steps_tests.rs"]
mod tests;
