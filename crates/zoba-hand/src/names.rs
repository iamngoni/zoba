//
//  Zoba
//  names.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What to call layers that nobody has given a name.

use std::borrow::Cow;

use zoba_doc::Document;
use zoba_file::{Kind, Layer};

/// What people call a kind of layer. The words of the file are shorter.
fn plain(kind: &Kind) -> Cow<'_, str> {
    let name = match kind {
        Kind::Rect => "rectangle",
        Kind::Use => "component",
        Kind::Web => "web page",
        kind => return kind.name().into(),
    };
    name.into()
}

/// What a layer is called where it stands by itself: its name, the words that
/// are in it, or else what it is, such as `Rectangle`.
#[must_use]
pub fn name_of(doc: &Document, layer: &Layer) -> String {
    doc.title(layer).map_or_else(
        || {
            let kind = plain(&layer.kind);
            let mut letters = kind.chars();
            let first = letters.next().into_iter().flat_map(char::to_uppercase);
            first.chain(letters).collect()
        },
        Cow::into_owned,
    )
}

/// The same in a sentence, such as `a rectangle`.
pub(crate) fn mentioned(doc: &Document, layer: &Layer) -> String {
    doc.title(layer).map_or_else(
        || {
            let kind = plain(&layer.kind);
            let is_vowel = kind.starts_with(['a', 'e', 'i', 'o', 'u']);
            format!("{} {kind}", if is_vowel { "an" } else { "a" })
        },
        Cow::into_owned,
    )
}

#[cfg(test)]
#[path = "names_tests.rs"]
mod tests;
