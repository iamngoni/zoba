//
//  Zoba
//  page.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns a web page into layers, and shows both, to check by eye.
//!
//! `cargo run -p zoba-html --example page -- fonts profile out address [width×height] [what]`
//!
//! `fonts` is a folder to keep Google's fonts in, and `profile` one for the
//! browser. `out` gets the page as the browser shows it, the layers as Zoba
//! does, and the design. `what` is a part of the page, by a CSS selector.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a tool for whoever works on Zoba"
)]

use std::{
    collections::BTreeMap,
    env, fs,
    path::PathBuf,
    time::{Duration, Instant},
};

use serde_json::Value as Json;
use zoba_doc::{At, Document, Draft};
use zoba_draw::{Format, Look, encode};
use zoba_file::Id;
use zoba_html::layers_of;
use zoba_image::Pixels;
use zoba_view::{Behind, Studio, Subject, Views, Wish};
use zoba_web::{Browser, Part, Screen};

/// Counts layers by what they are, and frames by how they place things.
fn count(own: &Json, to: &mut BTreeMap<String, usize>) {
    let word = |key: &str| own[key].as_str().unwrap_or_default().to_owned();
    let kids = own["children"].as_array().map_or(&[][..], Vec::as_slice);
    let kind = match word("type").as_str() {
        "frame" if kids.is_empty() => "frame, empty".to_owned(),
        "frame" if word("layout").is_empty() => "frame, free".to_owned(),
        "frame" => format!("frame, {}", word("layout")),
        own => own.to_owned(),
    };
    *to.entry(kind).or_default() += 1;
    for kid in kids {
        count(kid, to);
    }
}

fn main() {
    zoba_web::stand_in();
    let mut args = env::args().skip(1);
    let fonts = PathBuf::from(args.next().expect("a folder of fonts"));
    let profile = PathBuf::from(args.next().expect("a folder for the browser"));
    let out = PathBuf::from(args.next().expect("a folder for what comes out"));
    let address = args.next().expect("an address");
    let size = args.next().unwrap_or_else(|| "1440x900".to_owned());
    let what = args.next();
    fs::create_dir_all(&out).unwrap();
    let (w, h) = size.split_once('x').expect("a size such as 1440x900");
    let screen = Screen {
        w: w.parse().unwrap(),
        h: h.parse().unwrap(),
        ..Screen::default()
    };

    let studio = Studio::open(fonts).unwrap();
    let browser = Browser::new(profile);
    let page = browser.open(screen).unwrap();
    let start = Instant::now();
    let arrival = page.go(&address, Duration::from_secs(40)).unwrap();
    println!("loaded {arrival:?} in {:?}", start.elapsed());
    let start = Instant::now();
    let most = Duration::from_secs(40);
    let found = layers_of(&page, what.as_deref(), most, &studio).unwrap();
    println!(
        "{} layers and {} pictures in {:?}, {}",
        found.count,
        found.assets.len(),
        start.elapsed(),
        if found.is_same {
            "all in place"
        } else {
            "NOT ALL IN PLACE"
        }
    );
    let mut kinds = BTreeMap::new();
    count(&found.layer, &mut kinds);
    println!("{kinds:?}");
    for note in &found.notes {
        println!("not as on the page: {note}");
    }
    let json = serde_json::to_string_pretty(&found.layer).unwrap();
    fs::write(out.join("layers.json"), json).unwrap();
    let seen = what.as_deref().map_or(Part::All, Part::Of);
    let picture = page.picture(seen).unwrap();
    let pixels = Pixels::read(&picture.file).unwrap();
    fs::write(out.join("page.png"), picture.file).unwrap();

    let page = Id::from_hash("page");
    let doc = Document::new(&found.title, Id::from_hash(&found.address), page);
    let mut draft = Draft::new(&doc);
    for asset in found.assets {
        draft.add_asset(asset);
    }
    let top = draft
        .insert_json(&page.into(), At::End, &found.layer)
        .unwrap();
    for warning in draft.warnings() {
        println!("warning: {warning}");
    }
    let (doc, _) = draft.finish();
    fs::write(
        out.join("design.zob"),
        zoba_file::write(&doc.to_file(|_| true)),
    )
    .unwrap();
    let view = Views::new(&studio).settled(&doc, &[top], Duration::from_secs(10));
    // As sharp as the browser's, which are smaller for long pages.
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "a scale"
    )]
    let scale = (pixels.width as f64 / picture.area.w) as f32;
    let wish = Wish {
        scale: Some(scale),
        most: 16_000,
        behind: Behind::Nothing,
        ..Wish::default()
    };
    let taken = view
        .picture(&Subject::Alone(vec![top.into()]), &wish, &Look::default())
        .unwrap();
    let file = encode(&taken.image, Format::Png).unwrap();
    fs::write(out.join("layers.png"), file).unwrap();
}
