//
//  Zoba
//  check.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Says what looks wrong in designs, to see whether the checks are right.
//!
//! `cargo run -p zoba-view --release --example check -- fonts most design.zob…`
//!
//! `fonts` is a folder to keep Google's fonts in, and `most` is how many
//! findings of each kind to show.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a tool for whoever works on Zoba"
)]

use std::{
    collections::BTreeMap,
    env, fs,
    path::Path,
    time::{Duration, Instant},
};

use zoba_doc::Document;
use zoba_draw::Look;
use zoba_file::Id;
use zoba_view::{Finding, Studio, Views};

fn main() {
    let mut args = env::args().skip(1);
    let studio = Studio::open(args.next().expect("a folder of fonts")).unwrap();
    let most: usize = args.next().expect("how many").parse().unwrap();
    for file in args {
        let read = zoba_file::read(&fs::read_to_string(&file).unwrap()).unwrap();
        let doc = Document::from_file(read.file);
        let tops: Vec<Id> = doc
            .pages()
            .iter()
            .flat_map(|page| doc.children(&page.id.into()).to_vec())
            .collect();
        let view = Views::new(&studio).settled(&doc, &tops, Duration::from_secs(20));
        drop(view.tops(&tops));
        let start = Instant::now();
        let look = Look {
            folder: Path::new(&file).parent(),
            ..Look::default()
        };
        let mut found = view.check(&tops, &look);
        let took = start.elapsed();
        found.extend(view.leftovers());
        println!(
            "== {file}: {} on {} layers in {took:.1?}",
            found.len(),
            tops.len()
        );
        let mut kinds: BTreeMap<String, Vec<&Finding>> = BTreeMap::new();
        for finding in &found {
            let kind = format!("{:?}", finding.problem);
            let kind = kind.split([' ', '(', '{']).next().unwrap().to_owned();
            let key = format!("{:?} {kind}", finding.weight());
            kinds.entry(key).or_default().push(finding);
        }
        for (kind, findings) in kinds {
            println!("{kind}: {}", findings.len());
            for finding in findings.iter().take(most) {
                println!("    {finding}");
            }
        }
    }
}
