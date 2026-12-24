//
//  Zoba
//  assets.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The window's icons. They come from the collections Zoba has for designs,
//! so there is only one set of them.

use std::borrow::Cow;

use gpui_kit::{AssetSource, Global, Result, SharedString, assets::Assets};
use zoba_draw::{Fonts, icon_svg};
use zoba_file::Pack;

/// How thick the lines of icons are. A little less than in designs, because
/// those of a window are small.
const WEIGHT: f32 = 340.0;

/// Where the window gets its icons.
///
/// `icons/house.svg` is Lucide's, and `icons/phosphor/house.svg` is the one of
/// another collection.
#[derive(Clone)]
pub struct Shelf {
    fonts: Fonts,
}

impl std::fmt::Debug for Shelf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Shelf")
    }
}

impl Shelf {
    /// The icons, with the fonts that some of them are in.
    #[must_use]
    pub const fn new(fonts: Fonts) -> Self {
        Self { fonts }
    }

    fn icon(&self, path: &str) -> Option<String> {
        let name = path.strip_prefix("icons/")?.strip_suffix(".svg")?;
        let Some((pack, name)) = name.split_once('/') else {
            return icon_svg(Pack::Lucide, name, WEIGHT, &self.fonts);
        };
        icon_svg(Pack::from_word(pack)?, name, 400.0, &self.fonts)
    }
}

/// A font has arrived, and with it perhaps the icons that are in it.
#[derive(Clone, Copy, Debug)]
pub struct Arrived;

impl Global for Arrived {}

/// Where an icon of a collection is.
#[must_use]
pub fn path_of(pack: Pack, name: &str) -> SharedString {
    format!("icons/{}/{name}.svg", pack.word()).into()
}

impl AssetSource for Shelf {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match self.icon(path) {
            Some(svg) => Ok(Some(svg.into_bytes().into())),
            // A design can name an icon that there isn't.
            None if path.starts_with("icons/") => Ok(Assets.load(path).ok().flatten()),
            None => Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Assets.list(path)
    }
}

#[cfg(test)]
#[path = "assets_tests.rs"]
mod tests;
