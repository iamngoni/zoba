//
//  Zoba
//  find.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Looks for photos or art on the web and puts what it finds side by side.
//!
//! `find photo|art <out.png> "words"…`
//!
//! With a folder in `KEEP`, whatever the web answers stays there, so that
//! looking again asks nobody.
#![expect(
    clippy::print_stdout,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    reason = "a tool for whoever works on this"
)]

use std::{env, fs, path::PathBuf, time::Instant};

use skia_safe::{Color, Paint, Rect, surfaces};
use zoba_draw::Format;
use zoba_file::Id;
use zoba_image::{CantFetch, Net, Pixels, Reach, Wanted, Web, find};

const ACROSS: usize = 6;

/// The web, with what it answered so far.
#[derive(Debug)]
struct Kept {
    web: Web,
    folder: Option<PathBuf>,
}

impl Net for Kept {
    fn get(&self, address: &str, most: u64) -> Result<Vec<u8>, CantFetch> {
        let place = Id::from_hash(address).to_string();
        let path = self.folder.as_ref().map(|folder| folder.join(place));
        if let Some(known) = path.as_ref().and_then(|path| fs::read(path).ok()) {
            return Ok(known);
        }
        let answer = self.web.get(address, most)?;
        if let Some(path) = path {
            fs::write(path, &answer).unwrap();
        }
        Ok(answer)
    }
}

fn main() {
    let mut args = env::args().skip(1);
    let wanted = match args.next().as_deref() {
        Some("art") => Wanted::Art,
        _ => Wanted::Photo,
    };
    let out = args.next().expect("a picture to write");
    let all: Vec<String> = args.collect();
    let folder = env::var_os("KEEP").map(PathBuf::from);
    if let Some(folder) = &folder {
        fs::create_dir_all(folder).unwrap();
    }
    let net = Kept {
        web: Web::new(Reach::Public),
        folder,
    };
    let rows = i32::try_from(all.len()).unwrap() * 2;
    let mut sheet = surfaces::raster_n32_premul((6 * 210, rows * 160)).unwrap();
    sheet.canvas().clear(Color::WHITE);
    for (at, words) in all.iter().enumerate() {
        let start = Instant::now();
        let seen = match find(&net, wanted, words, 24) {
            Ok(seen) => seen,
            Err(why) => {
                println!("{words}: {why}");
                continue;
            }
        };
        println!("{words}: {} in {:?}", seen.len(), start.elapsed());
        for (number, own) in seen.iter().take(12).enumerate() {
            let (found, score) = (&own.found, own.score.unwrap_or_default());
            let (w, h) = found.size;
            println!("  {} {score:.2} {w}x{h} {}", number + 1, found.credit());
            let small = Pixels::read(&own.small)
                .unwrap()
                .within(200)
                .image()
                .unwrap();
            let (column, row) = (number % ACROSS, at * 2 + number / ACROSS);
            let (w, h) = (small.width() as f32, small.height() as f32);
            let scale = (200.0_f32 / w).min(150.0 / h);
            let place = Rect::from_xywh(
                column as f32 * 210.0,
                row as f32 * 160.0,
                w * scale,
                h * scale,
            );
            sheet
                .canvas()
                .draw_image_rect(&small, None, place, &Paint::default());
        }
    }
    let sheet = Pixels::of(&sheet.image_snapshot()).unwrap();
    fs::write(out, sheet.file(Format::Png).unwrap()).unwrap();
}
