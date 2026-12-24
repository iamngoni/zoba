//
//  Zoba
//  layers.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns SVGs into layers, draws those, and says how far off they are.
//!
//! `layers <fonts> <out> <too far, per thousand> file.svg…`
#![expect(
    clippy::print_stdout,
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a tool for whoever works on this"
)]

use std::{env, fs, path::Path as Folder, time::Instant};

use resvg::tiny_skia::{Color as Paper, Pixmap, Transform};
use serde_json::json;
use zoba_doc::testing::design_with;
use zoba_draw::{Format, Look, read_svg};
use zoba_file::{Asset, Color};
use zoba_image::{Pixels, layers_of};
use zoba_view::{Behind, Studio, Subject, Views, Wish};

fn main() {
    let mut args = env::args().skip(1);
    let studio = Studio::open(args.next().expect("a folder of fonts")).unwrap();
    let out = args.next().expect("a folder for the pictures");
    let most: f64 = args.next().expect("how far is too far").parse().unwrap();
    fs::create_dir_all(&out).unwrap();
    let mut all = Vec::new();
    for file in args {
        let name = Folder::new(&file).file_stem().unwrap().to_string_lossy();
        let bytes = fs::read(&file).unwrap();
        let start = Instant::now();
        let made = studio.draw(|artist| layers_of(&bytes, None, artist));
        let took = start.elapsed().as_millis();
        let drawing = match made {
            Ok(drawing) => drawing,
            Err(why) => {
                println!("{file}: {why}");
                continue;
            }
        };
        let (width, height) = (drawing.width, drawing.height);
        let is_patch = |asset: &&Asset| asset.id.to_string().starts_with("effect");
        let patches = drawing.assets.iter().filter(is_patch).count();
        let layers = serde_json::to_string(&drawing.layers).unwrap();
        let frame = json!({
            "id": "frame001", "type": "frame", "w": width, "h": height, "fill": "#FFFFFF",
            "clip": true, "children": drawing.layers,
        });
        let doc = design_with(&drawing.assets, &[frame]);
        let scale = (1200.0 / width.max(height)).min(4.0);
        #[expect(clippy::cast_possible_truncation, reason = "a small number")]
        let wish = Wish {
            scale: Some(scale as f32),
            most: 8_000,
            behind: Behind::Color(Color::WHITE),
            ..Wish::default()
        };
        let subject = Subject::Alone(vec!["frame001".parse().unwrap()]);
        let view = Views::new(&studio).of(&doc);
        let look = Look {
            snap: false,
            ..Look::default()
        };
        let taken = view.picture(&subject, &wish, &look).unwrap();
        let got = Pixels::of(&taken.image).unwrap();
        let tree = read_svg(&bytes).unwrap();
        let side = |side: usize| u32::try_from(side).unwrap();
        let mut pixmap = Pixmap::new(side(got.width), side(got.height)).unwrap();
        pixmap.fill(Paper::WHITE);
        let by = Transform::from_scale(taken.scale, taken.scale);
        resvg::render(&tree, by, &mut pixmap.as_mut());
        let wanted = Pixels {
            data: pixmap.take(),
            ..got.clone()
        };
        let mut count = 0u32;
        let pairs = wanted
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .zip(got.data.as_chunks::<4>().0);
        for (a, b) in pairs {
            let far = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
            count += u32::from(far > 40);
        }
        #[expect(clippy::cast_precision_loss, reason = "a rough number")]
        let share = f64::from(count) * 1000.0 / (got.width * got.height) as f64;
        println!(
            "{share:7.2}  {took:4} ms  {patches} patches  {:7} bytes  {file}",
            layers.len()
        );
        if share >= most {
            let place = |kind: &str| Folder::new(&out).join(format!("{name}-{kind}"));
            fs::write(place("1-wanted.png"), wanted.file(Format::Png).unwrap()).unwrap();
            fs::write(place("2-zoba.png"), got.file(Format::Png).unwrap()).unwrap();
            fs::write(place("layers.json"), layers).unwrap();
        }
        all.push(share);
    }
    all.sort_by(f64::total_cmp);
    println!(
        "{} files, worst {:?}",
        all.len(),
        all.iter().rev().take(5).collect::<Vec<_>>()
    );
}
