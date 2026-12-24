//
//  Zoba
//  cut.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Cuts out what a picture shows, to see how good that is.
//!
//! `cut <picture> <png>`

use std::{env, error::Error, fs, time::Instant};

use zoba_draw::Format;
use zoba_image::{Pixels, cut_out};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [from, to] = args.as_slice() else {
        return Err("cut <picture> <png>".into());
    };
    let picture = Pixels::read(&fs::read(from)?)?;
    let start = Instant::now();
    let cut = cut_out(&picture, None)?;
    println!("{} ms", start.elapsed().as_millis());
    fs::write(to, cut.file(Format::Png)?)?;
    Ok(())
}
