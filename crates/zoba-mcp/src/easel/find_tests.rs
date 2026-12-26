//
//  Zoba
//  find_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::{sync::Barrier, thread};

use zoba_image::{CantFetch, Net, Photo, Shelf, Wanted};

use super::*;
use crate::{
    Supplies, Wish,
    easel::Kind,
    testing::{Office, drawn},
};

/// Photos of bread that differ in shape and colour.
fn web() -> Shelf {
    let photo = |title, size: (u32, u32), color| Photo {
        title,
        size,
        licence: "CC0",
        file: drawn((30, 20), color, &[]),
    };
    Shelf::default().photos(&[
        photo("Bread first", (3_000, 2_000), "#C08040"),
        photo("Bread high", (1_000, 3_000), "#4080C0"),
        photo("Bread wide", (3_000, 1_000), "#40C080"),
        photo("Bread square", (2_000, 2_000), "#8040C0"),
    ])
}

fn order(office: &Office, shape: Option<(f64, f64)>) -> Order {
    let wish = Wish {
        kind: Kind::Photo("bread".to_owned()),
        is_cut: false,
        holes: None,
        pick: None,
        painter: None,
        colors: Vec::new(),
    };
    Order {
        design: office.any(),
        by: zoba_engine::Author::User,
        part_of: None,
        stand_ins: vec![(wish.stand_in(0, shape).id, shape)],
        wish,
        on: Vec::new(),
        is_loose: false,
    }
}

#[test]
fn the_same_words_always_find_the_same() {
    let office = Office::with(web(), &[]);
    let easel = office.desk.easel();
    let titles = |words: &str| -> Vec<String> {
        let all = easel.search(Wanted::Photo, words).unwrap();
        all.iter().map(|own| own.found.title.clone()).collect()
    };
    let first = titles("bread");
    assert_eq!(first.len(), 4);
    assert_eq!(titles("  Bread "), first);
    assert_eq!(office.web.count("rest.php"), 1);
    // Only so many are kept.
    for number in 0..KEPT {
        titles(&format!("bread {number}"));
    }
    assert_eq!(titles("bread"), first);
    assert!(office.web.count("rest.php") > KEPT + 1);
    assert_eq!(lock(&easel.0.state).searches.len(), KEPT);
}

/// A web that only answers when so many have asked something else first.
#[derive(Debug)]
struct Slow {
    web: Shelf,
    gate: Barrier,
}

impl Net for Slow {
    fn get(&self, address: &str, most: u64) -> Result<Vec<u8>, CantFetch> {
        if address.contains("rest.php") {
            self.gate.wait();
        }
        self.web.get(address, most)
    }
}

#[test]
fn whoever_looks_for_the_same_at_once_waits_for_one_answer() {
    let slow = Arc::new(Slow {
        web: web(),
        gate: Barrier::new(2),
    });
    let ways = || zoba_image::Ways {
        path: "/nowhere".into(),
        home: "/nowhere".into(),
        codex: "/nowhere".into(),
    };
    let easel = Easel::new(Supplies {
        net: slow.clone(),
        near: slow.clone(),
        ways: Box::new(ways),
        browser: None,
    });
    let found = thread::scope(|scope| {
        let look = || easel.search(Wanted::Photo, "bread").unwrap().len();
        let looking: Vec<_> = (0..4).map(|_| scope.spawn(look)).collect();
        // All of them have asked, or will find the answer there.
        slow.gate.wait();
        looking
            .into_iter()
            .map(|own| own.join().unwrap())
            .collect::<Vec<_>>()
    });
    assert_eq!(found, [4; 4]);
    assert_eq!(slow.web.count("rest.php"), 1);
}

#[test]
fn it_says_why_nothing_was_found() {
    let office = Office::with(Shelf::default().without("wikimedia", 503), &[]);
    let easel = office.desk.easel();
    let why = easel.search(Wanted::Photo, "bread").err().unwrap();
    assert!(!why.is_empty());
    // A search that failed isn't remembered.
    let asked = office.web.count("rest.php");
    assert!(easel.search(Wanted::Photo, "bread").is_err());
    assert!(office.web.count("rest.php") > asked);
    assert!(lock(&easel.0.state).searching.is_empty());
    // Photos whose files nobody gives are no use.
    let mut web = web();
    web.has.retain(|(words, _)| !words.starts_with("/photo-"));
    let office = Office::with(web, &[]);
    let why = office.desk.easel().search(Wanted::Photo, "bread").err();
    assert_eq!(
        why.as_deref(),
        Some("what was found for \"bread\" can't be fetched just now")
    );
}

#[test]
fn the_photo_suits_its_place() {
    let office = Office::with(web(), &[]);
    let easel = office.desk.easel();
    let all = easel.search(Wanted::Photo, "bread").unwrap();
    let best = |shape: Option<(f64, f64)>, tried: &[String]| {
        let order = order(&office, shape);
        let chosen = easel.choose(0, &order, &all, tried).unwrap();
        chosen.found.title.clone()
    };
    assert_eq!(best(Some((100.0, 300.0)), &[]), "Bread high");
    assert_eq!(best(Some((900.0, 300.0)), &[]), "Bread wide");
    // Without a shape it is the first, and then the next one.
    assert_eq!(best(None, &[]), all[0].found.title);
    assert_eq!(best(None, &[all[0].found.page.clone()]), all[1].found.title);
    let every: Vec<_> = all.iter().map(|own| own.found.page.clone()).collect();
    let order = order(&office, None);
    assert!(easel.choose(0, &order, &all, &every).is_none());
}
