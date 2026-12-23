//
//  Zoba
//  speed.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Measures how long the things people wait for take with a real design.
//!
//! `cargo run -p zoba-view --release --example speed -- design.zob fonts [out]`
//!
//! `fonts` is a folder to keep Google's fonts in. `out` gets the pictures.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a tool for whoever works on Zoba"
)]

use std::{
    env, fs,
    time::{Duration, Instant},
};

use zoba_doc::{Document, Draft};
use zoba_draw::{Format, Look, encode};
use zoba_file::{Id, Key};
use zoba_view::{Studio, Subject, Views, Wish};

/// Says how long something took, and gives what came of it.
fn timed<T>(what: &str, work: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let done = work();
    println!("{what:<44} {:>10.2?}", start.elapsed());
    done
}

fn summary(what: &str, mut times: Vec<Duration>) {
    times.sort();
    let last = times.len() - 1;
    println!(
        "{what:<44} {:>10.2?} half, {:.2?} most ({})",
        times[last / 2],
        times[last],
        times.len()
    );
}

fn main() {
    let mut args = env::args().skip(1);
    let file = args.next().expect("a .zob file");
    let fonts = args.next().expect("a folder of fonts");
    let out = args.next();
    let studio = Studio::open(fonts).unwrap();
    let text = timed("read the file", || fs::read_to_string(&file).unwrap());
    let read = timed("understand it", || zoba_file::read(&text).unwrap().file);
    let doc = timed("make a design of it", || Document::from_file(read));
    println!(
        "{} layers on {} pages",
        doc.layer_count(),
        doc.pages().len()
    );

    let tops: Vec<Id> = doc
        .pages()
        .iter()
        .flat_map(|page| doc.children(&page.id.into()).to_vec())
        .collect();
    // Right after a start there is nothing yet: no artists and no fonts.
    let views = Views::new(&studio);
    timed("lay out one screen, cold", || {
        drop(views.of(&doc).tops(&tops[..1]));
    });
    timed("lay out all of it, cold", || {
        drop(views.of(&doc).tops(&tops));
    });
    timed("wait for its fonts", || {
        drop(views.settled(&doc, &tops, Duration::from_mins(3)));
    });

    // As if it had just been started, but with its fonts.
    let views = Views::new(&studio);
    let first = timed("lay out one screen", || {
        let view = views.of(&doc);
        drop(view.tops(&tops[..1]));
        view
    });
    let all = timed("lay out all of it", || first.tops(&tops));
    println!("{} layers on pages", all.len());

    let texts = doc
        .layers()
        .filter(|layer| layer.get(Key::FontSize).is_some());
    let one = texts.map(|layer| layer.id).nth(20).expect("some text");
    let mut now = doc.clone();
    let mut times = Vec::new();
    for size in 0..30 {
        let mut draft = Draft::new(&now);
        let keys = serde_json::json!({ "size": 14 + size });
        draft
            .update(&one.into(), keys.as_object().unwrap())
            .unwrap();
        now = draft.finish().0;
        let start = Instant::now();
        let view = views.of(&now);
        drop(view.holder(&one.into()));
        times.push(start.elapsed());
    }
    summary("follow a change of one text", times);

    let view = views.of(&doc);
    drop(view.tops(&tops));
    let (mut drawn, mut written) = (Vec::new(), Vec::new());
    for laid in &all {
        let subject = Subject::InPlace(vec![laid.node.path.clone()]);
        let start = Instant::now();
        let Ok(taken) = view.picture(&subject, &Wish::default(), &Look::default()) else {
            continue;
        };
        drawn.push(start.elapsed());
        let start = Instant::now();
        let png = encode(&taken.image, Format::Png).unwrap();
        written.push(start.elapsed());
        if let Some(out) = &out {
            fs::create_dir_all(out).unwrap();
            fs::write(format!("{out}/{}.png", laid.node.path), png).unwrap();
        }
    }
    summary("draw a screen", drawn);
    summary("write it as a PNG", written);
    let page = doc.pages()[0].id;
    timed("find what is at a point", || {
        view.at(page, (300.0, 300.0), 2.0)
    });
}
