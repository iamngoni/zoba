//
//  Zoba
//  draw.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Draws the layers in a JSON file, to look at while working on the drawing
//! code.
//!
//! `cargo run -p zoba-draw --example draw -- layers.json out.png [scale] [fonts]`
//!
//! `fonts` is a folder with a folder of font files for each family. A layer
//! that uses a file names it from where the JSON file is, as in
//! `"asset": "glow.glsl"`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a tool for whoever works on Zoba"
)]

use std::{
    env, fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};

use serde_json::Value as Json;
use zoba_doc::{
    Resolver,
    testing::{PAGE, design_with, path},
};
use zoba_draw::{
    Artist, FontSource, Fonts, Format, Look, Shot, Stock, Supply, encode, shader_inputs,
};
use zoba_file::Asset;

struct Folder(Option<PathBuf>);

impl FontSource for Folder {
    fn family(&self, name: &str) -> Supply {
        let folder = self.0.as_ref().map(|root| root.join(name.replace(' ', "")));
        let Some(files) = folder.and_then(|folder| fs::read_dir(folder).ok()) else {
            return Supply::Unknown;
        };
        Supply::Files(
            files
                .filter_map(|file| fs::read(file.ok()?.path()).ok().map(Arc::from))
                .collect(),
        )
    }
}

/// Puts files in the place of their names.
fn bring(json: &mut Json, folder: &Path, assets: &mut Vec<Asset>) {
    match json {
        Json::Array(all) => {
            for json in all {
                bring(json, folder, assets);
            }
        }
        Json::Object(map) => {
            for json in map.values_mut() {
                bring(json, folder, assets);
            }
        }
        Json::String(name) if name.contains('.') && !name.contains(' ') => {
            let Ok(bytes) = fs::read(folder.join(name.as_str())) else {
                return;
            };
            let ending = Path::new(name)
                .extension()
                .and_then(|ending| ending.to_str());
            let asset = if matches!(ending, Some("glsl" | "sksl")) {
                let text = String::from_utf8(bytes).unwrap();
                if let Err(error) = shader_inputs(&text) {
                    println!("{name}: {error}");
                }
                Asset::text(name, "text/plain", &text)
            } else {
                Asset::picture(name, "image/png", (1, 1), bytes)
            };
            asset.id.as_str().clone_into(name);
            assets.push(asset);
        }
        _ => {}
    }
}

fn main() {
    let mut args = env::args().skip(1);
    let from = PathBuf::from(args.next().expect("a JSON file of layers"));
    let to = args.next().expect("where the picture goes");
    let scale = args
        .next()
        .map_or(1.0, |scale| scale.parse().expect("a number"));
    let fonts = args.next().map(PathBuf::from);
    let mut layers: Vec<Json> = serde_json::from_str(&fs::read_to_string(&from).unwrap()).unwrap();
    let folder = from.parent().unwrap_or(Path::new("."));
    let mut assets = Vec::new();
    for layer in &mut layers {
        bring(layer, folder, &mut assets);
    }

    let doc = design_with(&assets, &layers);
    let stock = Stock {
        fonts: Fonts::new(Folder(fonts)),
        ..Stock::default()
    };
    let mut artist = Artist::new(&stock);
    let mut resolver = Resolver::new(&doc);
    let start = Instant::now();
    let nodes: Vec<_> = doc
        .children(&path(PAGE))
        .iter()
        .filter_map(|id| resolver.resolve(*id))
        .map(|mut node| {
            zoba_layout::place(&mut node, &mut artist);
            node
        })
        .collect();
    let placed = start.elapsed();
    let area = nodes
        .iter()
        .map(zoba_doc::Node::bounds)
        .reduce(|a, b| a.union(&b))
        .expect("at least one layer");
    let shot = Shot {
        area,
        scale,
        background: None,
    };
    let all: Vec<_> = nodes.iter().collect();
    let start = Instant::now();
    let picture = artist.picture(&all, &shot, &Look::default()).unwrap();
    let drawn = start.elapsed();
    let start = Instant::now();
    fs::write(&to, encode(&picture, Format::Png).unwrap()).unwrap();
    println!(
        "placed in {placed:?}, drawn in {drawn:?}, written in {:?}",
        start.elapsed()
    );
    println!("missing fonts: {:?}", stock.fonts.missing());
}
