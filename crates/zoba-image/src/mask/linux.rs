//
//  Zoba
//  linux.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What stands out in a picture on Linux.
//!
//! `MODNet` says so, a small network that was made to find people, and mostly
//! finds animals and things in front as well. Its code and what it has learned
//! are both under Apache-2.0 (<https://github.com/ZHKKKe/MODNet#license>). It is
//! no part of Zoba: it is fetched once, when somebody first cuts out a photo.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use rten::{Model, ValueOrView};
use rten_tensor::{NdTensor, prelude::*};
use sha2::{Digest as _, Sha256};

use super::CantMask;
use crate::{
    net::{Net, Reach, Web},
    pixels::Pixels,
};

/// Where it is. This very version of it stays there.
const ADDRESS: &str = "https://huggingface.co/Xenova/modnet/resolve/\
                       fa2fa546052fba4c08921230a26cc69a333fca12/onnx/model.onnx";

/// What its bytes add up to. Nothing else is ever run.
const SUM: [u8; 32] = [
    0x07, 0xc3, 0x08, 0xcf, 0x0f, 0xc7, 0xe6, 0xe8, 0xb2, 0x06, 0x5a, 0x12, 0xed, 0x7f, 0xc0, 0x7e,
    0x1d, 0xe8, 0xfe, 0xbb, 0x7d, 0xc7, 0x83, 0x9d, 0x7b, 0x7f, 0x15, 0xdd, 0x66, 0x58, 0x4d, 0xf9,
];

/// More bytes than it has.
const MOST: u64 = 32 << 20;

/// How many pixels the shorter side has for it.
const SIDE: usize = 512;

/// How many the longer one can have.
const LONGEST: usize = 1_024;

/// Its sides are so many pixels, times something.
const STEP: usize = 32;

/// What stands out is at least one part in so many of a picture.
const SPECK: usize = 200;

/// Only one picture at a time, so that there is always room for it.
static TURN: Mutex<()> = Mutex::new(());

/// How much of each pixel is in front, from 0 to 1.
pub(crate) fn mask(picture: &Pixels) -> Result<Vec<f32>, CantMask> {
    let folder = folder(env::var_os("ZOBA_HOME").map(PathBuf::from));
    let folder = folder.ok_or_else(|| CantMask::Fetch("there is no home folder".to_owned()))?;
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let model = model(&folder.join("modnet.onnx"), &Web::new(Reach::Public), SUM)?;
    front(picture, model)
}

/// Where what was fetched is kept. It can be deleted at any time.
fn folder(own: Option<PathBuf>) -> Option<PathBuf> {
    let cache = match own {
        Some(own) => own.join(".cache"),
        None => env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .filter(|own| own.is_absolute())
            .or_else(|| Some(env::home_dir()?.join(".cache")))?,
    };
    Some(cache.join("zoba/models"))
}

/// The network, which is fetched when it isn't there, or isn't whole.
fn model(path: &Path, net: &dyn Net, sum: [u8; 32]) -> Result<Vec<u8>, CantMask> {
    let is_right = |bytes: &Vec<u8>| Sha256::digest(bytes)[..] == sum;
    if let Some(own) = fs::read(path).ok().filter(is_right) {
        return Ok(own);
    }
    let own = net
        .get(ADDRESS, MOST)
        .map_err(|error| CantMask::Fetch(error.to_string()))?;
    if !is_right(&own) {
        return Err(CantMask::Fetch("something else was there".to_owned()));
    }
    // It works without being kept as well. It is only fetched again then.
    if let Err(error) = keep(path, &own) {
        eprintln!("zoba: {} can't be kept: {error}", path.display());
    }
    Ok(own)
}

/// Writes a file that is either whole or not there.
fn keep(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let folder = path.parent().unwrap_or(path);
    fs::create_dir_all(folder)?;
    let mut new = tempfile::NamedTempFile::new_in(folder)?;
    io::Write::write_all(&mut new, bytes)?;
    new.persist(path)?;
    Ok(())
}

/// How large a picture is for it: in its own shape, or close to that.
fn size(width: usize, height: usize) -> (usize, usize) {
    let short = width.min(height).max(1);
    let side = |own: usize| {
        let own = (own * SIDE / short).min(LONGEST);
        (own / STEP).max(1) * STEP
    };
    (side(width), side(height))
}

/// Has the network look at a picture.
fn front(picture: &Pixels, model: Vec<u8>) -> Result<Vec<f32>, CantMask> {
    fn failed(error: impl std::fmt::Display) -> CantMask {
        CantMask::Failed(format!("{error}"))
    }
    let (width, height) = size(picture.width, picture.height);
    let small = picture.clone().sized(width, height);
    if (small.width, small.height) != (width, height) {
        return Err(failed("it can't be made smaller"));
    }
    // What one can see through lies on white, and colours go from -1 to 1.
    let seen = NdTensor::from_fn([1, 3, height, width], |[_, part, y, x]| {
        let own = small.at(x, y);
        let solid = f32::from(own[3]) / 255.0;
        (f32::from(own[part]) / 255.0).mul_add(solid, 1.0 - solid) * 2.0 - 1.0
    });
    let model = Model::load(model).map_err(failed)?;
    let (Some(input), Some(output)) = (model.input_ids().first(), model.output_ids().first())
    else {
        return Err(failed("the network has no ends"));
    };
    let input = (*input, ValueOrView::from(seen.view()));
    let said = model.run(vec![input], &[*output], None).map_err(failed)?;
    let said = said
        .into_iter()
        .next()
        .ok_or_else(|| failed("it said nothing"))?;
    let said: NdTensor<f32, 4> = said.try_into().map_err(failed)?;
    if said.shape() != [1, 1, height, width] {
        return Err(failed("its mask has another size"));
    }
    let said: Vec<f32> = said.iter().copied().collect();
    let mask = stretched(&said, (width, height), (picture.width, picture.height));
    let solid = mask.iter().filter(|solid| **solid > 0.5).count();
    // Specks are what it says when there is nobody.
    if solid * SPECK > mask.len() {
        Ok(mask)
    } else {
        Err(CantMask::Nothing)
    }
}

/// A mask in another size.
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "sides of pictures, which are small and never below nought"
)]
fn stretched(mask: &[f32], from: (usize, usize), to: (usize, usize)) -> Vec<f32> {
    // The two pixels a place is between, and how far it is to the second.
    let places = |from: usize, to: usize| -> Vec<(usize, usize, f32)> {
        let last = from.saturating_sub(1);
        let place = |at: usize| {
            let own = (at as f32 + 0.5) * from as f32 / to as f32 - 0.5;
            let own = own.clamp(0.0, last as f32);
            let first = own as usize;
            (first, (first + 1).min(last), own.fract())
        };
        (0..to).map(place).collect()
    };
    let across = places(from.0, to.0);
    let mut all = Vec::with_capacity(to.0 * to.1);
    for (upper, lower, down) in places(from.1, to.1) {
        let (upper, lower) = (&mask[upper * from.0..], &mask[lower * from.0..]);
        all.extend(across.iter().map(|&(left, right, along)| {
            let between = |row: &[f32]| (row[right] - row[left]).mul_add(along, row[left]);
            let (upper, lower) = (between(upper), between(lower));
            (lower - upper).mul_add(down, upper)
        }));
    }
    all
}

#[cfg(test)]
#[path = "linux_tests.rs"]
mod tests;
