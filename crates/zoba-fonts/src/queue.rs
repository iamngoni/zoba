//
//  Zoba
//  queue.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Things to do, some of them later.

use std::{
    collections::VecDeque,
    sync::{Condvar, Mutex, PoisonError},
    time::{Duration, Instant},
};

struct Jobs<J> {
    ready: VecDeque<(J, u32)>,
    /// When each of these can be tried again.
    later: Vec<(Instant, J, u32)>,
    is_closed: bool,
}

/// Jobs that any number of threads take from. Each comes with how many times it
/// was put off.
pub(crate) struct Queue<J> {
    jobs: Mutex<Jobs<J>>,
    bell: Condvar,
}

impl<J> Default for Queue<J> {
    fn default() -> Self {
        Self {
            jobs: Mutex::new(Jobs {
                ready: VecDeque::new(),
                later: Vec::new(),
                is_closed: false,
            }),
            bell: Condvar::new(),
        }
    }
}

impl<J> Queue<J> {
    pub fn add(&self, job: J) {
        self.change(|jobs| jobs.ready.push_back((job, 0)));
    }

    /// Puts a job back, to be taken again after a while.
    pub fn put_off(&self, job: J, times: u32, wait: Duration) {
        self.change(|jobs| jobs.later.push((Instant::now() + wait, job, times + 1)));
    }

    /// Ends the wait of everybody who takes jobs.
    pub fn close(&self) {
        self.change(|jobs| jobs.is_closed = true);
    }

    fn change(&self, change: impl FnOnce(&mut Jobs<J>)) {
        change(&mut self.jobs.lock().unwrap_or_else(PoisonError::into_inner));
        self.bell.notify_all();
    }

    /// Waits for a job. `None` once the queue is closed.
    pub fn take(&self) -> Option<(J, u32)> {
        let mut jobs = self.jobs.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            if jobs.is_closed {
                return None;
            }
            if let Some(job) = jobs.ready.pop_front() {
                return Some(job);
            }
            let now = Instant::now();
            let first = jobs
                .later
                .iter()
                .enumerate()
                .min_by_key(|(_, (at, ..))| *at);
            match first.map(|(place, (at, ..))| (place, *at)) {
                Some((place, at)) if at <= now => {
                    let (_, job, times) = jobs.later.swap_remove(place);
                    return Some((job, times));
                }
                Some((_, at)) => {
                    (jobs, _) = self
                        .bell
                        .wait_timeout(jobs, at - now)
                        .unwrap_or_else(PoisonError::into_inner);
                }
                None => jobs = self.bell.wait(jobs).unwrap_or_else(PoisonError::into_inner),
            }
        }
    }
}

#[cfg(test)]
#[path = "queue_tests.rs"]
mod tests;
