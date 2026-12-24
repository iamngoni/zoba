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
//! named, or everything on every page. `boxes` says where each text and each
//! picture in them is, to compare that with what a browser makes of a page.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a tool for whoever works on Zoba"
)]

use std::{env, fs, path::Path as Folder, time::Duration};

use zoba_doc::{Document, Draft, Shape};
use zoba_draw::Look;
use zoba_export::{Kind, Order, To, layers_of, weight, write};
use zoba_file::{Id, Path};
use zoba_view::{Studio, View, Views};

/// Where the letters of the texts in a layer are, seen from its own corner:
/// left, top, right and bottom.
fn boxes(view: &View, layer: &Path) -> Vec<(String, [f64; 4])> {
    let laid = view.holder(layer).unwrap();
    let top = laid.find(layer).unwrap().node;
    let mut all = Vec::new();
    let mut open = vec![(top, -top.rect.x, -top.rect.y)];
    while let Some((node, x, y)) = open.pop() {
        let rect = node.rect.moved(x, y);
        // The script that compares them only knows places that aren't turned.
        if node.rotate != 0.0 || node.flip.is_some() {
            continue;
        }
        if let Shape::Text(words) = &node.shape {
            let setting = view.studio().draw(|artist| artist.setting(node));
            let places = setting.stretches.iter().map(|own| own.place);
            let ink = places
                .reduce(|all, own| all.union(&own))
                .unwrap_or_default();
            let ink = ink.moved(rect.x, rect.y);
            all.push((words.text(), [ink.x, ink.y, ink.right(), ink.bottom()]));
        }
        let children = node.children.iter().rev().filter(|child| !child.mask);
        let (x, y) = (rect.x + node.origin.0, rect.y + node.origin.1);
        open.extend(children.map(|child| (child, x, y)));
    }
    all
}

fn main() {
    let mut args = env::args().skip(1);
    let studio = Studio::open(args.next().expect("a folder of fonts")).unwrap();
    let out = args.next().expect("a folder for the files");
    let kind = args.next().expect("a kind of file");
    let wants_boxes = kind == "boxes";
    let (kind, wants_variables) = match kind.strip_prefix("variables-") {
        _ if wants_boxes => (Kind::Html, false),
        Some(kind) => (Kind::named(kind).expect("a kind that is known"), true),
        None => (Kind::named(&kind).expect("a kind that is known"), false),
    };
    let file = args.next().expect("a design");
    let read = zoba_file::read(&fs::read_to_string(&file).unwrap()).unwrap();
    let doc = Document::from_file(read.file);
    let order = Order::new(kind, To::Folder(out.clone().into()));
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
        if wants_boxes {
            let all: Vec<_> = layers.iter().map(|layer| boxes(&view, layer)).collect();
            fs::create_dir_all(&out).unwrap();
            let file = Folder::new(&out).join("boxes.json");
            fs::write(file, serde_json::to_string(&all).unwrap()).unwrap();
            return;
        }
        let look = Look {
            folder: Folder::new(&file).parent(),
            ..Look::default()
        };
        order.make(&view, &layers, &look)
    };
    let done = done.unwrap_or_else(|why| panic!("{why}"));
    write(&done.files).unwrap();
    write(&done.extras).unwrap();
    for made in done.files.iter().chain(&done.extras) {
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
