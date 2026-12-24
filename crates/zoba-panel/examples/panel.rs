//
//  Zoba
//  panel.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Prints what the panel says about layers of a design, and how long that
//! takes for all of them, for finding something, and for all variables.
//!
//! `cargo run -p zoba-panel --release --example panel -- design.zob fonts [layer…]`
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a tool for whoever works on Zoba"
)]

use std::{env, fs, time::Instant};

use zoba_doc::Document;
use zoba_file::Path;
use zoba_hand::Hand;
use zoba_panel::{
    inspect::{Panel, Shows},
    rows::fitting,
    search::Wanted,
};
use zoba_view::Studio;

fn print(panel: &Panel) {
    println!("{} {:?} {:?}", panel.title, panel.mark, panel.of);
    for section in &panel.sections {
        println!("  {}", section.title);
        for cell in &section.cells {
            let shows = match &cell.shows {
                Shows::Field(field) | Shows::Words(field) => {
                    format!("{} {}", field.text, field.hint)
                }
                shows => format!("{shows:?}").chars().take(90).collect(),
            };
            println!("    {:<24} {} {shows}", cell.id, cell.label);
        }
    }
}

fn main() {
    let mut args = env::args().skip(1);
    let file = args.next().expect("a .zob file");
    let fonts = args.next().expect("a folder of fonts");
    let studio = Studio::open(fonts).unwrap();
    let text = fs::read_to_string(file).unwrap();
    let doc = Document::from_file(zoba_file::read(&text).unwrap().file);
    let mut hand = Hand::new(&studio, 1, &doc);
    hand.resize((1200.0, 900.0));
    let wanted: Vec<Path> = args.filter_map(|own| own.parse().ok()).collect();
    if !wanted.is_empty() {
        hand.pick(wanted);
        print(&Panel::of(&hand, None).expect("layers of the first page"));
        return;
    }
    let page = hand.page();
    for words in ["b", "bill", "home rent"] {
        let start = Instant::now();
        let found = fitting(&doc, page, &Wanted::new(words), 40).len();
        println!("{words:?} is found {found} times in {:?}", start.elapsed());
    }
    let start = Instant::now();
    let table = Panel::of_variables(&hand, "");
    let count = table.sections[0].cells.len();
    println!(
        "the table of variables has {count} cells: {:?}",
        start.elapsed()
    );
    let mut times = Vec::new();
    for page in doc.pages() {
        hand.turn_to(page.id);
        for top in doc.children(&page.id.into()) {
            // Laying it out isn't what is measured.
            drop(hand.view().top(*top));
        }
        let mut own = Vec::new();
        doc.walk(&page.id.into(), &mut |layer, _| {
            own.push(Path::from(layer.id));
            true
        });
        for path in own {
            hand.pick(vec![path.clone()]);
            // The first time may lay something out, which isn't what is
            // measured.
            let runs = [(); 2].map(|()| {
                let start = Instant::now();
                drop(Panel::of(&hand, None));
                start.elapsed()
            });
            times.push((runs[1], path));
        }
    }
    times.sort();
    let at = |share: usize| times[(times.len() - 1) * share / 100].0;
    println!(
        "{} panels: half {:.0?}, 95% {:.0?}, 99% {:.0?}",
        times.len(),
        at(50),
        at(95),
        at(99)
    );
    for (time, path) in times.iter().rev().take(4) {
        println!("  {path} {time:.1?}");
    }
    // Many at once.
    let page = doc.pages()[0].id;
    hand.turn_to(page);
    let all: Vec<Path> = doc
        .children(&page.into())
        .iter()
        .map(|id| (*id).into())
        .collect();
    let count = all.len();
    hand.pick(all);
    let start = Instant::now();
    drop(Panel::of(&hand, None));
    println!("{count} layers at once: {:.1?}", start.elapsed());
}
