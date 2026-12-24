//
//  Zoba
//  vector.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Reads SVGs.

use std::{
    str,
    sync::{Arc, LazyLock},
};

use resvg::usvg::{
    Font, FontFamily, FontResolver, FontStretch, FontStyle, ImageHrefResolver, Options, Tree,
    fontdb::{Database, Family, ID, Query, Source, Stretch, Style, Weight},
};
use zoba_file::whole_svg;

use crate::fonts::{INTER, mac_name};

/// The Mac's fonts and Zoba's own. Finding them all takes a moment.
static FONTS: LazyLock<Arc<Database>> = LazyLock::new(|| {
    let mut fonts = Database::new();
    fonts.load_system_fonts();
    for font in INTER {
        fonts.load_font_source(Source::Binary(Arc::new(font)));
    }
    Arc::new(fonts)
});

/// Whether a font is there without fetching it.
#[must_use]
pub fn has_font(name: &str) -> bool {
    let name = in_its_file(name);
    FONTS.faces().any(|face| {
        let mut names = face.families.iter();
        names.any(|(own, _)| own.eq_ignore_ascii_case(name))
    })
}

/// What a family is called in its file. The Mac's own fonts have names there
/// that nobody writes into a design.
fn in_its_file(name: &str) -> &str {
    match mac_name(name) {
        ".AppleSystemUIFont" => "System Font",
        ".AppleSystemUIFontRounded" => ".SF NS Rounded",
        ".AppleSystemUIFontMonospaced" => ".SF NS Mono",
        ".AppleSystemUIFontSerif" => ".New York",
        name => name,
    }
}

/// The font a text gets, which is the one it would get in a design.
fn choose(font: &Font, fonts: &Database) -> Option<ID> {
    let words = font.families().iter().map(|family| match family {
        FontFamily::Named(name) => name.as_str(),
        FontFamily::Serif => "serif",
        FontFamily::Monospace => "monospace",
        FontFamily::SansSerif | FontFamily::Cursive | FontFamily::Fantasy => "sans-serif",
    });
    let families: Vec<Family<'_>> = words
        .chain(["serif"])
        .map(|name| Family::Name(in_its_file(name)))
        .collect();
    fonts.query(&Query {
        families: &families,
        weight: Weight(font.weight()),
        stretch: match font.stretch() {
            FontStretch::UltraCondensed => Stretch::UltraCondensed,
            FontStretch::ExtraCondensed => Stretch::ExtraCondensed,
            FontStretch::Condensed => Stretch::Condensed,
            FontStretch::SemiCondensed => Stretch::SemiCondensed,
            FontStretch::Normal => Stretch::Normal,
            FontStretch::SemiExpanded => Stretch::SemiExpanded,
            FontStretch::Expanded => Stretch::Expanded,
            FontStretch::ExtraExpanded => Stretch::ExtraExpanded,
            FontStretch::UltraExpanded => Stretch::UltraExpanded,
        },
        style: match font.style() {
            FontStyle::Normal => Style::Normal,
            FontStyle::Italic => Style::Italic,
            FontStyle::Oblique => Style::Oblique,
        },
    })
}

/// Reads an SVG, also one that was written into a web page.
///
/// # Errors
///
/// Says what is wrong with it.
pub fn read_svg(bytes: &[u8]) -> Result<Tree, String> {
    let has_words = bytes.windows(5).any(|part| part == b"<text");
    // An SVG may point at files on the disk. Those stay unread.
    let options = Options {
        image_href_resolver: ImageHrefResolver {
            resolve_string: Box::new(|_, _| None),
            ..ImageHrefResolver::default()
        },
        fontdb: if has_words {
            Arc::clone(&FONTS)
        } else {
            Arc::default()
        },
        font_resolver: FontResolver {
            select_font: Box::new(|font, fonts| choose(font, fonts)),
            ..FontResolver::default()
        },
        ..Options::default()
    };
    let tree = match str::from_utf8(bytes) {
        Ok(text) => Tree::from_str(&whole_svg(text), &options),
        // It may be packed.
        Err(_) => Tree::from_data(bytes, &options),
    };
    tree.map_err(|why| why.to_string())
}

#[cfg(test)]
#[path = "vector_tests.rs"]
mod tests;
