//
//  Zoba
//  trace.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns a picture into an SVG, to see how good that is.
//!
//! `trace <picture> <svg> [colors] [clear]`

use std::{env, error::Error, fs, time::Instant};

use zoba_image::{Care, Pixels, Shape, trace};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [from, to, rest @ ..] = args.as_slice() else {
        return Err("trace <picture> <svg> [colors] [clear]".into());
    };
    let picture = Pixels::read(&fs::read(from)?)?;
    let care = Care {
        colors: rest.iter().find_map(|word| word.parse().ok()),
        without_ground: rest.iter().any(|word| word == "clear"),
    };
    let start = Instant::now();
    let traced = trace(&picture, care);
    let took = start.elapsed().as_millis();
    let svg = traced.svg();
    let points: usize = traced.shapes.iter().map(Shape::points).sum();
    println!(
        "{took} ms, {} shapes, {points} points, {} KB",
        traced.shapes.len(),
        svg.len() / 1024
    );
    fs::write(to, svg)?;
    Ok(())
}
