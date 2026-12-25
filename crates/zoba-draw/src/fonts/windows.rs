//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What Windows calls the fonts that designs name.
//!
//! Designs are often made on a Mac, and many name fonts that only a Mac has. The
//! closest one that every Windows has takes the place of each.

use zoba_doc::FONT;

/// The system's own name for a family.
pub(crate) fn own_name(name: &str) -> &str {
    let lower = name.to_lowercase();
    match lower.as_str() {
        // Its letters are as wide, each of them.
        "sans-serif" | "helvetica" | "helvetica neue" => "Arial",
        "serif" | "times" | "ui-serif" | "new york" => "Times New Roman",
        "monospace" | "menlo" | "monaco" | "sf mono" | "ui-monospace" => "Consolas",
        "courier" => "Courier New",
        // It was drawn to be as good on screens as Apple's own.
        "sf pro" | "sf pro text" | "sf pro display" | "san francisco" | "system-ui"
        | "-apple-system" | "blinkmacsystemfont" | "ui-sans-serif" | "ui-rounded"
        | "sf pro rounded" | "sf compact rounded" => FONT,
        _ => name,
    }
}

/// What a family is called in its file.
pub(crate) fn in_its_file(name: &str) -> &str {
    own_name(name)
}
