//
//  Zoba
//  kind.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What a design can be turned into.

use serde::{Deserialize, Serialize};

/// A kind of file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A picture that keeps every pixel and can be see-through.
    Png,
    /// A picture for photos, which can't be see-through.
    Jpeg,
    /// A picture that is smaller than either.
    Webp,
    /// A drawing that is sharp at any size.
    Svg,
    /// A document with a page for each layer.
    Pdf,
    /// A web page.
    Html,
    /// A web page with Tailwind's classes, or a theme for Tailwind.
    Tailwind,
    /// The styles of layers, or variables for style sheets.
    Css,
    /// A web page with all screens in it, to click through.
    Prototype,
    /// Variables for Flutter.
    Dart,
    /// Variables for `SwiftUI`.
    Swift,
    /// Variables for Rust.
    Rust,
}

impl Kind {
    /// All of them, those for layers first.
    pub const ALL: [Self; 12] = [
        Self::Png,
        Self::Jpeg,
        Self::Webp,
        Self::Svg,
        Self::Pdf,
        Self::Html,
        Self::Tailwind,
        Self::Css,
        Self::Prototype,
        Self::Dart,
        Self::Swift,
        Self::Rust,
    ];

    /// Its name, as somebody asks for it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpeg",
            Self::Webp => "webp",
            Self::Svg => "svg",
            Self::Pdf => "pdf",
            Self::Html => "html",
            Self::Tailwind => "tailwind",
            Self::Css => "css",
            Self::Prototype => "prototype",
            Self::Dart => "dart",
            Self::Swift => "swift",
            Self::Rust => "rust",
        }
    }

    /// Its name, as people write it.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
            Self::Webp => "WebP",
            Self::Svg => "SVG",
            Self::Pdf => "PDF",
            Self::Html => "HTML",
            Self::Tailwind => "Tailwind",
            Self::Css => "CSS",
            Self::Prototype => "Prototype",
            Self::Dart => "Dart",
            Self::Swift => "Swift",
            Self::Rust => "Rust",
        }
    }

    /// What its files end with. A Tailwind theme is a style sheet, so this is
    /// only right for its pages.
    #[must_use]
    pub const fn ending(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Tailwind | Self::Prototype => "html",
            Self::Rust => "rs",
            _ => self.name(),
        }
    }

    /// The kind with a name or an ending, however it is written.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        let name = name.trim().trim_start_matches('.').to_lowercase();
        match &*name {
            "htm" => Some(Self::Html),
            "flutter" => Some(Self::Dart),
            "swiftui" => Some(Self::Swift),
            _ => {
                let mut all = Self::ALL.into_iter();
                all.find(|kind| kind.name() == name || kind.ending() == name)
            }
        }
    }

    /// Whether files with this ending are of this kind.
    #[must_use]
    pub fn takes_ending(self, ending: &str) -> bool {
        let ending = ending.to_lowercase();
        match self {
            Self::Jpeg => matches!(&*ending, "jpg" | "jpeg"),
            Self::Html | Self::Prototype => matches!(&*ending, "html" | "htm"),
            Self::Tailwind => matches!(&*ending, "html" | "htm" | "css"),
            _ => ending == self.ending(),
        }
    }

    /// Whether layers can be written as it.
    #[must_use]
    pub const fn is_for_layers(self) -> bool {
        !matches!(self, Self::Dart | Self::Swift | Self::Rust)
    }

    /// Whether variables can be written as it.
    #[must_use]
    pub const fn is_for_variables(self) -> bool {
        matches!(
            self,
            Self::Css | Self::Tailwind | Self::Dart | Self::Swift | Self::Rust
        )
    }

    /// Whether all layers go in one file.
    #[must_use]
    pub const fn is_for_all(self) -> bool {
        matches!(self, Self::Pdf | Self::Prototype)
    }

    /// Whether it is made of pixels, so that it needs a size.
    #[must_use]
    pub const fn has_pixels(self) -> bool {
        matches!(self, Self::Png | Self::Jpeg | Self::Webp)
    }

    /// Whether it is words that somebody can read.
    #[must_use]
    pub const fn is_text(self) -> bool {
        !matches!(self, Self::Png | Self::Jpeg | Self::Webp | Self::Pdf)
    }
}

#[cfg(test)]
#[path = "kind_tests.rs"]
mod tests;
