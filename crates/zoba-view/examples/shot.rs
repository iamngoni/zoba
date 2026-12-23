//
//  Zoba
//  shot.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Takes a picture of layers in a design.
//!
//! `cargo run -p zoba-view --release --example shot -- fonts design.zob out margin path…`
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a tool for whoever works on Zoba"
)]

use std::{env, fs, path::Path as Folder, time::Duration};

use zoba_doc::Document;
use zoba_draw::{Format, Look, encode};
use zoba_file::{Id, Path};
use zoba_view::{Studio, Subject, Views, Wish};

fn main() {
    let mut args = env::args().skip(1);
    let studio = Studio::open(args.next().expect("a folder of fonts")).unwrap();
    let file = args.next().expect("a design");
    let out = args.next().expect("a folder for the pictures");
    let margin: f64 = args.next().expect("a margin").parse().unwrap();
    let read = zoba_file::read(&fs::read_to_string(&file).unwrap()).unwrap();
    let doc = Document::from_file(read.file);
    let look = Look {
        folder: Folder::new(&file).parent(),
        ..Look::default()
    };
    let wish = Wish {
        margin,
        ..Wish::default()
    };
    fs::create_dir_all(&out).unwrap();
    let views = Views::new(&studio);
    for path in args {
        let place: Path = path.parse().unwrap();
        let tops: Vec<Id> = doc.top_of(place.first()).into_iter().collect();
        let view = views.settled(&doc, &tops, Duration::from_secs(20));
        match view.picture(&Subject::InPlace(vec![place]), &wish, &look) {
            Ok(taken) => {
                let name = path.replace('/', "-");
                let png = encode(&taken.image, Format::Png).unwrap();
                fs::write(format!("{out}/{name}.png"), png).unwrap();
            }
            Err(why) => println!("{path}: {why}"),
        }
    }
}
