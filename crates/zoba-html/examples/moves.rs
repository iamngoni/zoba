//
//  Zoba
//  moves.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Says what an expression gives on a page before it is read, after that, and
//! after a picture of all of it: `moves <profile> <address> <expression>`.

use std::{path::PathBuf, time::Duration};

use zoba_draw::Stock;
use zoba_html::layers_of;
use zoba_view::Studio;
use zoba_web::{Browser, Part, Screen};

fn main() {
    let mut words = std::env::args().skip(1);
    let mut next = || words.next().expect("three words");
    let (profile, address, ask) = (next(), next(), next());
    let browser = Browser::new(PathBuf::from(&profile));
    let page = browser.open(Screen::default()).unwrap();
    page.go(&address, Duration::from_secs(40)).unwrap();
    std::thread::sleep(Duration::from_secs(2));
    let tell = |when: &str| println!("{when}: {}", page.run(&ask).unwrap());
    tell("arrived");
    page.unroll(Duration::from_secs(20)).unwrap();
    tell("unrolled");
    let _ = layers_of(&page, None, &Studio::with(Stock::default()).unwrap()).unwrap();
    tell("read");
    let _ = page.picture(Part::Seen).unwrap();
    tell("window's picture");
    let _ = page.picture(Part::All).unwrap();
    tell("picture of all");
}
