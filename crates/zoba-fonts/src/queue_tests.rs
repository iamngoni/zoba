//
//  Zoba
//  queue_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the queue.

use std::{sync::Arc, thread};

use super::*;

const SOON: Duration = Duration::from_millis(30);

#[test]
fn jobs_come_out_in_the_order_they_went_in() {
    let queue = Queue::default();
    for job in 1..=3 {
        queue.add(job);
    }
    let out: Vec<_> = (0..3).filter_map(|_| queue.take()).collect();
    assert_eq!(out, [(1, 0), (2, 0), (3, 0)]);
}

#[test]
fn what_is_put_off_comes_back_later() {
    let queue = Queue::default();
    let start = Instant::now();
    queue.put_off("second", 0, SOON * 2);
    queue.put_off("first", 3, SOON);
    queue.add("now");
    assert_eq!(queue.take(), Some(("now", 0)));
    assert_eq!(queue.take(), Some(("first", 4)));
    assert!(start.elapsed() >= SOON);
    assert_eq!(queue.take(), Some(("second", 1)));
    assert!(start.elapsed() >= SOON * 2);
}

#[test]
fn putting_something_off_wakes_those_who_wait() {
    let queue = Arc::new(Queue::default());
    let other = queue.clone();
    let waiting = thread::spawn(move || other.take());
    thread::sleep(SOON);
    queue.put_off("job", 0, SOON);
    assert_eq!(waiting.join().ok().flatten(), Some(("job", 1)));
}

#[test]
fn closing_it_ends_every_wait() {
    let queue = Arc::new(Queue::<u8>::default());
    let waiting: Vec<_> = (0..3)
        .map(|_| {
            let queue = queue.clone();
            thread::spawn(move || queue.take())
        })
        .collect();
    thread::sleep(SOON);
    queue.close();
    for thread in waiting {
        assert_eq!(thread.join().ok().flatten(), None);
    }
    queue.add(1);
    assert_eq!(queue.take(), None);
}
