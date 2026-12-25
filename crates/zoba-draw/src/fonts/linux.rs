//
//  Zoba
//  linux.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What Linux calls the fonts that designs name.

/// The system's own name for a family. Designs name fonts that only a Mac has
/// all the time, so what is closest to those takes their place.
pub(crate) fn own_name(name: &str) -> &str {
    let lower = name.to_lowercase();
    match lower.as_str() {
        "sans-serif" | "helvetica" | "helvetica neue" => "Liberation Sans",
        "serif" | "times" => "Liberation Serif",
        "monospace" | "menlo" | "sf mono" | "ui-monospace" => "DejaVu Sans Mono",
        _ => name,
    }
}

/// What a family is called in its file.
pub(crate) fn in_its_file(name: &str) -> &str {
    own_name(name)
}
