//
//  Zoba
//  linux.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What Linux has for the fonts that designs name.
//!
//! Designs are often made on a Mac, and many name fonts that only a Mac has. The
//! closest one that is installed takes the place of each.

use std::{collections::HashMap, sync::LazyLock};

use zoba_doc::FONT;

use super::system;

/// What can take the place of a family, the closest first.
const INSTEAD: [(&[&str], &[&str]); 9] = [
    (
        &["sans-serif", "helvetica", "helvetica neue"],
        &["Helvetica", "Liberation Sans", "Arimo", "Nimbus Sans"],
    ),
    (&["arial"], &["Arial", "Liberation Sans", "Arimo"]),
    (
        &["serif", "times", "ui-serif", "new york"],
        &["Times", "Liberation Serif", "Tinos", "Nimbus Roman"],
    ),
    (
        &["times new roman"],
        &["Times New Roman", "Liberation Serif", "Tinos"],
    ),
    (&["georgia"], &["Georgia", "Gelasio"]),
    // DejaVu's is what Menlo was made from, as wide and as tall.
    (
        &["monospace", "menlo", "ui-monospace", "sf mono", "monaco"],
        &["Menlo", "DejaVu Sans Mono", "Liberation Mono"],
    ),
    (
        &["courier", "courier new"],
        &["Courier New", "Liberation Mono", "Cousine"],
    ),
    // It was drawn to be as good on screens as Apple's own.
    (
        &["sf pro", "sf pro text", "sf pro display", "san francisco"],
        &["SF Pro Text", "SF Pro Display", "SF Pro", FONT],
    ),
    (
        &[
            "system-ui",
            "-apple-system",
            "blinkmacsystemfont",
            "ui-sans-serif",
            "ui-rounded",
            "sf pro rounded",
            "sf compact rounded",
        ],
        &[FONT],
    ),
];

/// The families above, and what each is here.
static HERE: LazyLock<HashMap<&str, String>> = LazyLock::new(|| {
    let mut all = HashMap::new();
    for (names, instead) in INSTEAD {
        for name in names {
            // The very one may be installed.
            let mut wanted = std::iter::once(name).chain(instead);
            if let Some(own) = wanted.find_map(|own| installed(own)) {
                all.insert(*name, own);
            }
        }
    }
    all
});

/// What an installed family is called in its file. The system knows fonts by
/// the names of others that are as wide, letter for letter.
fn installed(name: &str) -> Option<String> {
    if name == FONT {
        return Some(FONT.to_owned());
    }
    // These mean whatever the desktop likes.
    if matches!(name, "serif" | "sans-serif" | "monospace" | "system-ui") {
        return None;
    }
    system(|fonts| {
        let mut own = fonts.match_family(name);
        let own = (own.count() > 0).then(|| own.new_typeface(0));
        own.flatten().map(|own| own.family_name())
    })
}

/// The system's own name for a family.
pub(crate) fn own_name(name: &str) -> &str {
    let own = HERE.get(&*name.to_lowercase());
    own.map_or(name, String::as_str)
}

/// What a family is called in its file.
pub(crate) fn in_its_file(name: &str) -> &str {
    own_name(name)
}

#[cfg(test)]
#[path = "linux_tests.rs"]
mod tests;
