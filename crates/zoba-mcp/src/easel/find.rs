//
//  Zoba
//  find.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Looks for photos and art, and chooses one of them for a place.

use std::{
    collections::HashSet,
    sync::{Arc, PoisonError},
};

use zoba_image::{Seen, Wanted, find};

use super::{Easel, Order, land};
use crate::{args::Answer, desk::lock};

/// How many pictures there are to choose from.
const MOST: usize = 24;

/// How many searches are remembered. Each has a small version of its pictures.
const KEPT: usize = 16;

/// How many places a picture goes down that fills its place as badly as one
/// can.
const MISFIT: f64 = 12.0;

/// What somebody looks for.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct Asked {
    wanted: Wanted,
    words: String,
}

/// What was found, the best first.
pub(super) struct Search {
    asked: Asked,
    seen: Arc<[Seen]>,
}

/// Tells the others when a search has ended, however that was.
struct Looking<'a> {
    easel: &'a Easel,
    asked: Asked,
}

impl Drop for Looking<'_> {
    fn drop(&mut self) {
        lock(&self.easel.0.state).searching.remove(&self.asked);
        self.easel.0.changed.notify_all();
    }
}

impl Easel {
    /// Photos or art for some words, the best first. Whoever asks for the same
    /// again gets the same in the same order, so a number says which one is
    /// meant.
    ///
    /// # Errors
    ///
    /// Says when there is nothing like it, or nobody can be asked.
    pub fn search(&self, wanted: Wanted, words: &str) -> Answer<Arc<[Seen]>> {
        let same = words.split_whitespace().collect::<Vec<_>>().join(" ");
        let asked = Asked {
            wanted,
            words: same.to_lowercase(),
        };
        let mut state = lock(&self.0.state);
        loop {
            if let Some(known) = state.searches.iter().find(|own| own.asked == asked) {
                return Ok(Arc::clone(&known.seen));
            }
            if self.is_stopping() {
                return Err("Zoba is stopping".to_owned());
            }
            if !state.searching.contains(&asked) {
                break;
            }
            // Somebody looks for it already, and one answer is enough.
            let waited = self.0.changed.wait(state);
            state = waited.unwrap_or_else(PoisonError::into_inner);
        }
        state.searching.insert(asked.clone());
        drop(state);
        let looking = Looking { easel: self, asked };
        let net = &*self.0.supplies.net;
        let seen = find(net, wanted, words, MOST).map_err(|error| error.to_string())?;
        let seen: Arc<[Seen]> = seen.into();
        let mut state = lock(&self.0.state);
        state.searches.push_back(Search {
            asked: looking.asked.clone(),
            seen: Arc::clone(&seen),
        });
        if state.searches.len() > KEPT {
            state.searches.pop_front();
        }
        drop(state);
        Ok(seen)
    }

    /// The picture that suits a place best. One that the design has already,
    /// or is about to get, is only taken when there is no other. `tried` are
    /// the pages of those that can't be had.
    pub(super) fn choose<'a>(
        &self,
        number: u64,
        order: &Order,
        all: &'a [Seen],
        tried: &[String],
    ) -> Option<&'a Seen> {
        let shape = order.stand_ins.first().and_then(|(_, shape)| *shape);
        let there = land::pages(&order.design.now().doc);
        let mut state = lock(&self.0.state);
        let others = state.jobs.iter().filter(|(own, _)| **own != number);
        let others = others.filter(|(_, job)| job.order.design == order.design);
        let taken: HashSet<&str> = others
            .filter_map(|(_, job)| job.took.as_deref())
            .chain(there.iter().map(String::as_str))
            .collect();
        let mut ranked: Vec<(bool, f64, &Seen)> = all
            .iter()
            .enumerate()
            .filter(|(_, seen)| !tried.contains(&seen.found.page))
            .map(|(at, seen)| {
                #[expect(clippy::cast_precision_loss, reason = "a place in a short list")]
                let place = at as f64;
                let misfit = shape.map_or(0.0, |shape| seen.found.misfit(shape));
                let is_taken = taken.contains(seen.found.page.as_str());
                (is_taken, place + misfit * MISFIT, seen)
            })
            .collect();
        ranked.sort_by(|one, other| one.0.cmp(&other.0).then(one.1.total_cmp(&other.1)));
        let chosen = ranked.first().map(|(_, _, seen)| *seen)?;
        if let Some(job) = state.jobs.get_mut(&number) {
            job.took = Some(chosen.found.page.clone());
        }
        Some(chosen)
    }
}

#[cfg(test)]
#[path = "find_tests.rs"]
mod tests;
