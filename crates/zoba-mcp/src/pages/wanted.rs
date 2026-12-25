//
//  Zoba
//  wanted.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What a web layer says about the page in it.

use std::path::Path;

use zoba_doc::{Node, Shape};
use zoba_file::Device;
use zoba_web::{Screen, address_of};

/// The schemes of addresses that a design can show. Others can run something,
/// or show what is the browser's own.
const SHOWN: [&str; 4] = ["http:", "https:", "file:", "data:"];

/// The most pixels a picture of a page has. More takes too long and too much
/// memory.
const MOST: f64 = 16e6;

/// The page a web layer shows, and how.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wanted {
    /// Where it is.
    pub address: String,
    /// What it is seen on.
    pub screen: Screen,
    /// How far it is scrolled to the right and down.
    pub scroll: (f64, f64),
}

impl Wanted {
    /// What a layer says, when it is a web page and says one that can be
    /// shown. `folder` is where files are that it names.
    pub fn of(node: &Node, folder: Option<&Path>) -> Option<Self> {
        let Shape::Web {
            url,
            device,
            zoom,
            scroll,
            is_dark,
        } = &node.shape
        else {
            return None;
        };
        let zoom = f64::from(*zoom);
        let screen = screen((node.rect.w / zoom, node.rect.h / zoom), *device, *is_dark)?;
        Some(Self {
            address: shown_at(url, folder.unwrap_or(Path::new("")))?,
            screen,
            scroll: (f64::from(scroll[0]), f64::from(scroll[1])),
        })
    }
}

/// The address that some words mean, when a design can show what is there.
pub(crate) fn shown_at(words: &str, folder: &Path) -> Option<String> {
    let address = address_of(words, folder)?;
    let is_shown = |scheme: &&str| {
        let start = address.get(..scheme.len());
        start.is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    };
    SHOWN
        .iter()
        .any(|scheme| is_shown(&scheme))
        .then_some(address)
}

/// A screen of a size, as sharp as its pictures can be. `None` when it has no
/// room for anything.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to what browsers can"
)]
pub(crate) fn screen((w, h): (f64, f64), device: Device, is_dark: bool) -> Option<Screen> {
    if !(w >= 1.0 && h >= 1.0) {
        return None;
    }
    let side = |own: f64| own.round().clamp(1.0, 10_000.0);
    let (w, h) = (side(w), side(h));
    Some(Screen {
        w: w as u32,
        h: h as u32,
        density: (MOST / (w * h)).sqrt().clamp(0.5, 2.0),
        is_touched: device != Device::Desktop,
        is_dark,
    })
}

#[cfg(test)]
#[path = "wanted_tests.rs"]
mod tests;
