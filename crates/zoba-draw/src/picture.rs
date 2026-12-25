//
//  Zoba
//  picture.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Reads pictures and keeps them ready to draw.
//!
//! A photo takes longer to read than a whole screen takes to draw, so the
//! canvas asks for pictures and carries on without them. They are read on other
//! threads, and [`Pictures::version`] goes up when one is ready.

use std::{
    borrow::Cow,
    collections::HashMap,
    fs,
    path::{Component, Path},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
};

use resvg::tiny_skia::{Pixmap, Transform};
use skia_safe::{
    AlphaType, ColorSpace, ColorType, CubicResampler, Data, Image, ImageInfo, SamplingOptions,
    images,
};
use zoba_file::{Asset, AssetData, AssetId};

use crate::vector::read_svg;

/// The longest side a picture keeps. Larger ones are made smaller, because no
/// screen can show more.
const LONGEST: i32 = 4096;

/// How many pixels a picture may have before it is refused. A small file can
/// claim to be enormous.
const MOST_PIXELS: i64 = 400_000_000;

/// How much memory pictures may take, in bytes, before the ones unused for
/// longest go.
const BUDGET: usize = 768 << 20;

/// The most a linked file may hold.
const LARGEST_FILE: u64 = 256 << 20;

/// The largest SVG that is drawn anew for being repeated, in bytes. That
/// happens while somebody waits for the canvas.
const LARGEST_TILE: usize = 256 << 10;

/// The most of those that are kept.
const TILES: usize = 100;

/// What became of a picture.
#[derive(Clone, Debug)]
pub enum Picture {
    /// Ready to draw.
    Ready(Image),
    /// Being read on another thread.
    Coming,
    /// It isn't there, or isn't a picture.
    Broken,
}

struct Slot {
    picture: Picture,
    used: u64,
}

#[derive(Default)]
struct Shelf {
    slots: HashMap<AssetId, Slot>,
    clock: u64,
}

impl Shelf {
    fn get(&mut self, id: &AssetId) -> Option<Picture> {
        self.clock += 1;
        let slot = self.slots.get_mut(id)?;
        slot.used = self.clock;
        Some(slot.picture.clone())
    }

    fn put(&mut self, id: AssetId, picture: Picture, budget: usize) {
        self.clock += 1;
        let used = self.clock;
        self.slots.insert(id, Slot { picture, used });
        self.trim(budget);
    }

    /// Drops the pictures that were used longest ago until the rest fit.
    fn trim(&mut self, budget: usize) {
        let mut sizes: Vec<_> = self
            .slots
            .iter()
            .filter_map(|(id, slot)| match &slot.picture {
                Picture::Ready(image) => Some((slot.used, id.clone(), bytes(image))),
                Picture::Coming | Picture::Broken => None,
            })
            .collect();
        let mut total: usize = sizes.iter().map(|(.., size)| size).sum();
        if total <= budget {
            return;
        }
        sizes.sort_unstable_by_key(|(used, ..)| *used);
        // The one that was just asked for always stays.
        sizes.pop();
        for (_, id, size) in sizes {
            if total <= budget {
                break;
            }
            self.slots.remove(&id);
            total -= size;
        }
    }
}

/// How much memory a picture and its smaller copies take.
fn bytes(image: &Image) -> usize {
    image.image_info().compute_min_byte_size() / 3 * 4
}

/// Which SVG is repeated, and how many pixels each unit of it has: 1 for two,
/// 2 for four and so on.
type Tile = (AssetId, u32);

#[derive(Default)]
struct Store {
    shelf: Mutex<Shelf>,
    /// Nothing for those that can't be drawn that way.
    tiles: Mutex<HashMap<Tile, Option<Image>>>,
    version: AtomicU64,
}

/// Pictures that have been read. Clones share them.
#[derive(Clone, Default)]
pub struct Pictures(Arc<Store>);

impl Pictures {
    /// A picture from a design in `folder`. Without waiting, one that hasn't
    /// been read yet is [`Picture::Coming`].
    #[must_use]
    pub fn get(&self, asset: &Asset, folder: Option<&Path>, wait: bool) -> Picture {
        match self.shelf(|shelf| shelf.get(&asset.id)) {
            Some(Picture::Coming) | None if wait => self.read(asset, folder),
            Some(picture) => picture,
            None => {
                self.shelf(|shelf| shelf.put(asset.id.clone(), Picture::Coming, BUDGET));
                let (pictures, asset) = (self.clone(), asset.clone());
                let folder = folder.map(Path::to_owned);
                rayon::spawn(move || {
                    pictures.read(&asset, folder.as_deref());
                });
                Picture::Coming
            }
        }
    }

    /// An SVG that is repeated, drawn as sharp as it is seen: its lines are
    /// often as thin as lines get. `None` for other pictures, and for large
    /// ones, which stay sharp enough as they are.
    #[must_use]
    pub fn tile(&self, asset: &Asset, folder: Option<&Path>, density: f32) -> Option<Image> {
        let AssetData::Text(text) = &asset.data else {
            return None;
        };
        if text.len() > LARGEST_TILE {
            return None;
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "from 2 to 4"
        )]
        let level = density.max(1.0).log2().ceil().clamp(2.0, 4.0) as u32;
        let key = (asset.id.clone(), level);
        let tiles = || self.0.tiles.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = tiles().get(&key) {
            return known.clone();
        }
        let image = bytes_of(asset, folder).and_then(|bytes| {
            let (w, h) = asset.natural()?;
            let side = |own: u32| own.checked_mul(1 << level).filter(|own| *own <= 2048);
            let size = (side(w)?, side(h)?);
            looks_like_svg(&bytes).then(|| drawn(&bytes, Some(size)))?
        });
        let mut tiles = tiles();
        if tiles.len() >= TILES {
            tiles.clear();
        }
        tiles.insert(key, image.clone());
        image
    }

    /// Goes up each time a picture that was coming is ready, or found to be
    /// broken.
    #[must_use]
    pub fn version(&self) -> u64 {
        self.0.version.load(Ordering::Acquire)
    }

    fn read(&self, asset: &Asset, folder: Option<&Path>) -> Picture {
        let picture = read(asset, folder).map_or(Picture::Broken, Picture::Ready);
        self.shelf(|shelf| shelf.put(asset.id.clone(), picture.clone(), BUDGET));
        self.0.version.fetch_add(1, Ordering::AcqRel);
        picture
    }

    fn shelf<T>(&self, run: impl FnOnce(&mut Shelf) -> T) -> T {
        let mut shelf = self.0.shelf.lock().unwrap_or_else(PoisonError::into_inner);
        run(&mut shelf)
    }
}

fn read(asset: &Asset, folder: Option<&Path>) -> Option<Image> {
    decode(&bytes_of(asset, folder)?)
}

/// The file of a picture, from a design in `folder`. `None` when it can't be
/// had.
#[must_use]
pub fn bytes_of<'a>(asset: &'a Asset, folder: Option<&Path>) -> Option<Cow<'a, [u8]>> {
    Some(match &asset.data {
        AssetData::Bytes(bytes) => Cow::Borrowed(bytes),
        AssetData::Text(text) => Cow::Borrowed(text.as_bytes()),
        AssetData::File(file) => Cow::Owned(linked(file, folder?)?),
        AssetData::Stored(_) => return None,
    })
}

/// The bytes of a picture beside a design. The link has to stay in the
/// design's own folder or one next to it, and point at an ordinary file.
fn linked(file: &str, folder: &Path) -> Option<Vec<u8>> {
    let link = Path::new(file);
    let ups = link
        .components()
        .filter(|part| *part == Component::ParentDir)
        .count();
    if link.is_absolute() || ups > 3 {
        return None;
    }
    let path = folder.join(link);
    let about = fs::metadata(&path).ok()?;
    (about.is_file() && about.len() <= LARGEST_FILE)
        .then(|| fs::read(path).ok())
        .flatten()
}

/// Turns the bytes of a picture into pixels, with smaller copies for when it
/// is drawn small.
fn decode(bytes: &[u8]) -> Option<Image> {
    if looks_like_svg(bytes) {
        return drawn(bytes, None);
    }
    let image = images::deferred_from_encoded_data(Data::new_copy(bytes), None)?;
    let (w, h) = (image.width(), image.height());
    if i64::from(w) * i64::from(h) > MOST_PIXELS {
        return None;
    }
    let image = if w.max(h) > LONGEST {
        smaller(&image)?
    } else {
        image.make_raster_image(None, None)?
    };
    image.with_default_mipmaps()
}

/// A picture whose longest side is [`LONGEST`].
fn smaller(image: &Image) -> Option<Image> {
    let scale = f64::from(LONGEST) / f64::from(image.width().max(image.height()));
    #[expect(clippy::cast_possible_truncation, reason = "smaller than it was")]
    let side = |length: i32| ((f64::from(length) * scale).round() as i32).max(1);
    let info = ImageInfo::new(
        (side(image.width()), side(image.height())),
        ColorType::RGBA8888,
        AlphaType::Premul,
        ColorSpace::new_srgb(),
    );
    image.make_scaled(&info, SamplingOptions::from(CubicResampler::mitchell()))
}

pub(crate) fn looks_like_svg(bytes: &[u8]) -> bool {
    let start = &bytes[..bytes.len().min(1024)];
    let text = String::from_utf8_lossy(start);
    let text = text.trim_start_matches('\u{feff}').trim_start();
    text.starts_with("<svg") || (text.starts_with('<') && text.contains("<svg"))
}

/// Draws an SVG as large as it is said, or large enough to stay sharp.
fn drawn(bytes: &[u8], size: Option<(u32, u32)>) -> Option<Image> {
    const SIDE: f32 = 2048.0;
    let tree = read_svg(bytes).ok()?;
    let (w, h) = (tree.size().width(), tree.size().height());
    let (wide, high) = size.unwrap_or_else(|| {
        let scale = SIDE / w.max(h);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "from 1 to SIDE"
        )]
        let side = |length: f32| (length * scale).round().max(1.0) as u32;
        (side(w), side(h))
    });
    let mut pixels = Pixmap::new(wide, high)?;
    #[expect(clippy::cast_precision_loss, reason = "a few thousand pixels")]
    let to = Transform::from_scale(wide as f32 / w, high as f32 / h);
    resvg::render(&tree, to, &mut pixels.as_mut());
    let info = ImageInfo::new(
        (
            i32::try_from(pixels.width()).ok()?,
            i32::try_from(pixels.height()).ok()?,
        ),
        ColorType::RGBA8888,
        AlphaType::Premul,
        ColorSpace::new_srgb(),
    );
    let row = info.min_row_bytes();
    images::raster_from_data(&info, Data::new_with_owner(pixels.take()), row)?
        .with_default_mipmaps()
}

#[cfg(test)]
#[path = "picture_tests.rs"]
mod tests;
