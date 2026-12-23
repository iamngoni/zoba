//
//  Zoba
//  studio_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the threads that draw.

use std::{collections::HashSet, thread};

use super::*;
use crate::testing::studio;

#[test]
fn answers_come_in_order() {
    let studio = studio();
    let items: Vec<u32> = (0..200).collect();
    let answers = studio.each(&items, |_, item| item * 2);
    assert_eq!(
        answers,
        items.iter().map(|item| item * 2).collect::<Vec<_>>()
    );
    assert_eq!(studio.each(&[7], |_, item| item + 1), [8]);
    assert_eq!(studio.each(&[0_u8; 0], |_, item| *item), [0; 0]);
}

#[test]
fn work_runs_on_its_own_threads() {
    let studio = studio();
    let name = || thread::current().name().unwrap_or_default().to_owned();
    assert!(studio.draw(|_| name()).starts_with("zoba-studio-"));
    let names: HashSet<String> = studio
        .each(&[(); 64], |_, ()| {
            thread::sleep(std::time::Duration::from_millis(1));
            name()
        })
        .into_iter()
        .collect();
    assert!(names.len() > 1, "{names:?}");
}

#[test]
fn an_artist_that_is_busy_gets_help() {
    let studio = studio();
    let inner = studio.clone();
    assert_eq!(studio.draw(move |_| inner.draw(|_| 5)), 5);
    assert!(studio.library().is_none());
    assert_eq!(format!("{studio:?}"), "Studio { .. }");
}

#[test]
fn a_studio_with_googles_fonts_can_be_looked_through() {
    let folder = std::env::temp_dir().join("zoba-no-fonts-here");
    let studio = Studio::open(folder).unwrap();
    let found = studio.library().unwrap().search("inter", 3);
    assert_eq!(&*found[0].name, "Inter");
}
