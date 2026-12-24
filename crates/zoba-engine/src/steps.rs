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

/// The versions that one step made, oldest first.
pub(crate) type Step = Vec<u64>;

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

fn drop_last(steps: &mut Vec<Step>, count: usize) {
    steps.truncate(steps.len().saturating_sub(count));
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
        let step = vec![note.revision];
        let mine = self.0.entry(note.by.key().into()).or_default();
        match &note.turn {
            Turn::Undo(count) => {
                drop_last(&mut mine.undo, *count);
                mine.redo.push(step);
            }
            Turn::Redo(count) => {
                drop_last(&mut mine.redo, *count);
                mine.undo.push(step);
            }
            Turn::More if !mine.undo.is_empty() => {
                mine.redo.clear();
                mine.undo.last_mut().into_iter().for_each(|last| {
                    last.push(note.revision);
                });
            }
            // What was taken back can still be made again.
            Turn::With(revision) => {
                let own = |step: &&mut Step| step.contains(revision);
                match mine.undo.iter_mut().rev().find(own) {
                    Some(step) => step.push(note.revision),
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
            drop_last(&mut theirs.undo, *steps);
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
