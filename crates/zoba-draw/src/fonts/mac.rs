//
//  Zoba
//  mac.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What a Mac calls its own fonts.

/// The Mac's own name for a family. CoreText hides the ones it draws its
/// windows with, but designs name them all the time.
pub(crate) fn own_name(name: &str) -> &str {
    let lower = name.to_lowercase();
    match lower.as_str() {
        "sf pro" | "sf pro text" | "sf pro display" | "san francisco" | "system-ui"
        | "-apple-system" | "blinkmacsystemfont" | "ui-sans-serif" => ".AppleSystemUIFont",
        "sf pro rounded" | "sf compact rounded" | "ui-rounded" => ".AppleSystemUIFontRounded",
        "sf mono" | "ui-monospace" => ".AppleSystemUIFontMonospaced",
        "new york" | "ui-serif" => ".AppleSystemUIFontSerif",
        "sans-serif" => "Helvetica",
        "serif" => "Times",
        "monospace" => "Menlo",
        _ => name,
    }
}

/// What a family is called in its file. The Mac's own fonts have names there
/// that nobody writes into a design.
pub(crate) fn in_its_file(name: &str) -> &str {
    match own_name(name) {
        ".AppleSystemUIFont" => "System Font",
        ".AppleSystemUIFontRounded" => ".SF NS Rounded",
        ".AppleSystemUIFontMonospaced" => ".SF NS Mono",
        ".AppleSystemUIFontSerif" => ".New York",
        name => name,
    }
}
