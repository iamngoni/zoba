//
//  Zoba
//  export.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns a design into files, to look at what comes of it.
//!
//! `cargo run -p zoba-export --release --example export -- fonts out kind design.zob [layer…]`
//!
//! Kinds for variables write those. All others write the layers that are
//! named, or everything on every page.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a tool for whoever works on Zoba"
)]

use std::{env, fs, path::Path as Folder, time::Duration};

use zoba_doc::{Document, Draft};
use zoba_draw::Look;
use zoba_export::{Kind, Order, To, layers_of, weight, write};
use zoba_file::{Id, Path};
use zoba_view::{Studio, Views};

fn main() {
    let mut args = env::args().skip(1);
    let studio = Studio::open(args.next().expect("a folder of fonts")).unwrap();
    let out = args.next().expect("a folder for the files");
    let kind = args.next().expect("a kind of file");
    let (kind, wants_variables) = match kind.strip_prefix("variables-") {
        Some(kind) => (Kind::named(kind).expect("a kind that is known"), true),
        None => (Kind::named(&kind).expect("a kind that is known"), false),
    };
    let file = args.next().expect("a design");
    let read = zoba_file::read(&fs::read_to_string(&file).unwrap()).unwrap();
    let doc = Document::from_file(read.file);
    let order = Order::new(kind, To::Folder(out.into()));
    let done = if wants_variables || !kind.is_for_layers() {
        order.variables(&doc)
    } else {
        let draft = Draft::new(&doc);
        let mut targets: Vec<Path> = args.map(|name| draft.find(&name).unwrap()).collect();
        if targets.is_empty() {
            targets = doc.pages().iter().map(|page| page.id.into()).collect();
        }
        let layers = layers_of(&doc, &targets);
        let tops: Vec<Id> = layers
            .iter()
            .filter_map(|layer| doc.top_of(layer.first()))
            .collect();
        let view = Views::new(&studio).settled(&doc, &tops, Duration::from_secs(20));
        let look = Look {
            folder: Folder::new(&file).parent(),
            ..Look::default()
        };
        order.make(&view, &layers, &look)
    };
    let done = done.unwrap_or_else(|why| panic!("{why}"));
    write(&done.files).unwrap();
    for made in &done.files {
        println!(
            "{} ({}, {})",
            made.path.display(),
            made.what,
            weight(made.data.len())
        );
    }
    for note in &done.notes {
        println!("Note: {note}");
    }
}
