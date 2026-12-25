//
//  Zoba
//  vector.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Reads SVGs.

use std::{
    borrow::Cow,
    str,
    sync::{Arc, LazyLock},
};

use resvg::usvg::{
    Font, FontFamily, FontResolver, FontStretch, FontStyle, ImageHrefResolver, Options, Tree,
    fontdb::{Database, Family, ID, Query, Source, Stretch, Style, Weight},
};
use zoba_doc::css;
use zoba_file::{Color, whole_svg};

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
        Ok(text) => Tree::from_str(&plain_colors(&whole_svg(text)), &options),
        // It may be packed.
        Err(_) => Tree::from_data(bytes, &options),
    };
    tree.map_err(|why| why.to_string())
}

/// Colours in the ways to write them that every reader of SVGs knows. Newer
/// ones would become black, and so would variables of a page that isn't there.
/// Those may say what to take instead.
fn plain_colors(text: &str) -> Cow<'_, str> {
    let mut plain = String::new();
    let (mut done, mut from) = (0, 0);
    while let Some(open) = text[from..].find('(').map(|at| from + at) {
        from = open + 1;
        let is_name = |own: &u8| own.is_ascii_alphanumeric() || *own == b'-';
        let name = text[done..open].bytes().rev().take_while(is_name).count();
        let start = open - name;
        let name = &text[start..open];
        let is_old = matches!(name, "rgb" | "rgba" | "hsl" | "hsla");
        let is_new = matches!(name, "oklch" | "oklab" | "lch" | "lab" | "hwb" | "color");
        let is_other = matches!(name, "var" | "light-dark");
        if !is_old && !is_new && !is_other {
            continue;
        }
        let Some(end) = closing(text, open) else {
            break;
        };
        let inside = &text[from..end];
        let other = if is_other {
            // The first after the name of a variable, and the light one of two.
            let own = css::split(inside, ',');
            let own = own.get(usize::from(name == "var"));
            own.map(|own| plain_colors(own).into_owned())
        } else if is_new || inside.contains('/') {
            let color = text[start..=end].parse::<Color>();
            color.ok().map(|own| own.to_string())
        } else {
            None
        };
        if let Some(other) = other {
            plain.push_str(&text[done..start]);
            plain.push_str(&other);
            (done, from) = (end + 1, end + 1);
        }
    }
    if done == 0 {
        return Cow::Borrowed(text);
    }
    plain.push_str(&text[done..]);
    Cow::Owned(plain)
}

/// Where a bracket closes that opens at `open`.
fn closing(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0_usize;
    for (at, own) in text[open..].bytes().enumerate() {
        match own {
            b'(' => depth += 1,
            b')' if depth == 1 => return Some(open + at),
            b')' => depth -= 1,
            _ => {}
        }
    }
    None
}

#[cfg(test)]
#[path = "vector_tests.rs"]
mod tests;
