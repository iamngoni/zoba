//
//  Zoba
//  desk_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what everybody works at.

use serde_json::json;

use super::*;
use crate::testing::{Office, screen};

#[test]
fn everybody_looks_at_the_same_views() {
    let office = Office::new();
    let design = office.add("home.zob", &[screen()]);
    let other = office.add("other.zob", &[]);
    let desk = office.desk.clone();
    let views = desk.views(&design);
    assert!(Arc::ptr_eq(&views, &office.desk.views(&design)));
    assert!(!Arc::ptr_eq(&views, &desk.views(&other)));
    assert!(format!("{desk:?}").starts_with("Desk"));
    assert_eq!(desk.studio().library().map(|_| ()), None);
}

#[test]
fn a_closed_design_takes_no_room() {
    let office = Office::new();
    let design = office.add("home.zob", &[screen()]);
    let known = || lock(&office.desk.0.views).len();
    drop(office.desk.views(&design));
    assert_eq!(known(), 1);
    let user = zoba_engine::Author::User;
    office.desk.engine().close(&design, &user).unwrap();
    assert_eq!(known(), 0);
}

#[test]
fn pictures_are_found_next_to_the_design() {
    let office = Office::new();
    let layer = json!({"id": "photo001", "type": "rect", "w": 10, "h": 10});
    let design = office.add("home.zob", &[layer]);
    let around = office.desk.surroundings(&design);
    assert_eq!(around.look().folder, Some(&*office.folder.join("project")));
    assert_eq!(Surroundings::default().look().folder, None);
}

#[test]
fn a_lock_outlives_a_thread_that_gave_up() {
    let mutex = Mutex::new(1);
    let gave_up = std::thread::scope(|scope| {
        let thread = scope.spawn(|| {
            let _held = mutex.lock();
            // Quietly, because this one is meant.
            std::panic::resume_unwind(Box::new(()));
        });
        thread.join().is_err()
    });
    assert!(gave_up);
    assert_eq!(*lock(&mutex), 1);
}
