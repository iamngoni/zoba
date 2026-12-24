//
//  Zoba
//  svg.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Writes the screens of designs as SVGs, reads them back with another
//! program's reader, and says how far they are from Zoba's own pictures.
//!
//! `cargo run -p zoba-view --release --example svg -- fonts out most design.zob…`
//!
//! Screens that are more than `most` thousandths off leave three pictures in
//! `out`: how they should look, how the SVG looks, and where they differ.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a tool for whoever works on Zoba"
)]

use std::{env, fs, path::Path as Folder, time::Duration};

use resvg::{
    tiny_skia::{Color as Paper, Pixmap, Transform},
    usvg::{Options, Tree},
};
use skia_safe::{AlphaType, ColorSpace, ColorType, Image, ImageInfo, image::CachingHint};
use zoba_doc::Document;
use zoba_draw::{Format, Letters, Look, encode};
use zoba_file::Color;
use zoba_view::{Behind, Studio, Subject, Views, Wish};

fn pixels(image: &Image) -> Vec<u8> {
    let info = ImageInfo::new(
        image.dimensions(),
        ColorType::RGBA8888,
        AlphaType::Premul,
        ColorSpace::new_srgb(),
    );
    let row = info.min_row_bytes();
    let mut pixels = vec![0; row * usize::try_from(image.height()).unwrap()];
    assert!(image.read_pixels(&info, &mut pixels, row, (0, 0), CachingHint::Allow));
    pixels
}

/// How many of every thousand pixels are clearly another colour, and a
/// picture of where.
fn apart(a: &[u8], b: &[u8]) -> (f64, Vec<u8>) {
    let mut count = 0;
    let mut where_ = Vec::with_capacity(a.len());
    for (a, b) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0) {
        let most = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        let is_off = most > 40;
        count += u32::from(is_off);
        let light = 255 - most;
        where_.extend(if is_off {
            [255, 0, 0, 255]
        } else {
            [light, light, light, 255]
        });
    }
    #[expect(clippy::cast_precision_loss, reason = "it is rounded anyway")]
    let share = f64::from(count) * 1000.0 / (a.len() / 4) as f64;
    (share, where_)
}

fn save(path: &Folder, pixels: Vec<u8>, size: (u32, u32)) {
    let size = resvg::tiny_skia::IntSize::from_wh(size.0, size.1).unwrap();
    Pixmap::from_vec(pixels, size)
        .unwrap()
        .save_png(path)
        .unwrap();
}

fn main() {
    let mut args = env::args().skip(1);
    let studio = Studio::open(args.next().expect("a folder of fonts")).unwrap();
    let out = args.next().expect("a folder for the pictures");
    let most: f64 = args
        .next()
        .expect("how far off is too far")
        .parse()
        .unwrap();
    fs::create_dir_all(&out).unwrap();
    for file in args {
        let read = zoba_file::read(&fs::read_to_string(&file).unwrap()).unwrap();
        let doc = Document::from_file(read.file);
        let look = Look {
            folder: Folder::new(&file).parent(),
            snap: false,
            ..Look::default()
        };
        let wish = Wish {
            scale: Some(1.0),
            most: 8_000,
            behind: Behind::Color(Color::WHITE),
            ..Wish::default()
        };
        let views = Views::new(&studio);
        let name = Folder::new(&file).file_stem().unwrap().to_string_lossy();
        let mut all = Vec::new();
        for page in doc.pages() {
            let tops = doc.children(&page.id.into()).to_vec();
            let view = views.settled(&doc, &tops, Duration::from_secs(20));
            for top in tops {
                let layer = vec![top.into()];
                let svg = match view.svg(&layer, &wish, Letters::Outlines, &look) {
                    Ok(svg) => svg,
                    Err(why) => {
                        println!("{name} {top}: {why}");
                        continue;
                    }
                };
                let taken = view.picture(&Subject::Alone(layer), &wish, &look).unwrap();
                let tree = Tree::from_str(&svg, &Options::default()).unwrap();
                let side = |side: i32| u32::try_from(side).unwrap();
                let size = (side(taken.image.width()), side(taken.image.height()));
                let mut pixmap = Pixmap::new(size.0, size.1).unwrap();
                pixmap.fill(Paper::WHITE);
                let by = Transform::from_scale(taken.scale, taken.scale);
                resvg::render(&tree, by, &mut pixmap.as_mut());
                let (wanted, got) = (pixels(&taken.image), pixmap.take());
                let (off, where_) = apart(&wanted, &got);
                all.push((off, svg.len(), doc.called(&top.into())));
                if off > most {
                    let folder = Folder::new(&out).join(format!("{name}-{top}"));
                    fs::create_dir_all(&folder).unwrap();
                    save(&folder.join("1-zoba.png"), wanted, size);
                    save(&folder.join("2-svg.png"), got, size);
                    save(&folder.join("3-off.png"), where_, size);
                    fs::write(folder.join("it.svg"), svg).unwrap();
                    let png = encode(&taken.image, Format::Png).unwrap();
                    drop(png);
                }
            }
        }
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        #[expect(clippy::cast_precision_loss, reason = "a rough number")]
        let count = all.len().max(1) as f64;
        let mean = all.iter().map(|(off, ..)| off).sum::<f64>() / count;
        let bytes: usize = all.iter().map(|(_, bytes, _)| bytes).sum();
        println!(
            "{name}: {} screens, {mean:.1}‰ off, {} KB",
            all.len(),
            bytes / 1000
        );
        for (off, bytes, called) in all.iter().take(4) {
            println!("    {off:.1}‰ {called}, {} KB", bytes / 1000);
        }
    }
}
