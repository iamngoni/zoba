//
//  Zoba
//  color.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Colours, in sRGB. Files hold them as hex; agents and people may write any
//! CSS colour, which becomes hex on the way in.

use std::{fmt, str::FromStr};

use thiserror::Error;

/// Why a piece of text isn't a colour.
#[derive(Debug, Error, PartialEq, Eq)]
#[error("`{0}` isn't a colour. Write it like `#2F9E80`, or as any CSS colour")]
pub struct NotAColor(pub String);

/// An sRGB colour with alpha.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Color {
    /// Red, 0 to 255.
    pub r: u8,
    /// Green, 0 to 255.
    pub g: u8,
    /// Blue, 0 to 255.
    pub b: u8,
    /// Alpha, 0 (clear) to 255 (solid).
    pub a: u8,
}

impl Color {
    /// Solid black.
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    /// Solid white.
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    /// Nothing at all.
    pub const CLEAR: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };

    /// The colour that words stand for when they may as well be other words.
    /// CSS writes hex with a `#`, so `B612` is a typeface and `Cafe` a name.
    /// Where a colour is asked for, both would do: that is what parsing takes.
    #[must_use]
    pub fn guess(words: &str) -> Option<Self> {
        let is_bare = words.trim().bytes().all(|byte| byte.is_ascii_hexdigit());
        if is_bare { None } else { words.parse().ok() }
    }

    /// A solid colour.
    #[must_use]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// The same colour with another alpha.
    #[must_use]
    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    /// Alpha from 0 to 1.
    #[must_use]
    pub fn alpha(self) -> f32 {
        f32::from(self.a) / 255.0
    }

    /// How light it looks, from 0 to 1, as WCAG measures contrast.
    #[must_use]
    pub fn luminance(self) -> f64 {
        let part = |value: u8| {
            let value = f64::from(value) / 255.0;
            if value <= 0.040_45 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(self.r) + 0.7152 * part(self.g) + 0.0722 * part(self.b)
    }

    /// The WCAG contrast between two solid colours, from 1 to 21.
    #[must_use]
    pub fn contrast(self, other: Self) -> f64 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// This colour laid over `under`.
    #[must_use]
    pub fn over(self, under: Self) -> Self {
        let (top, below) = (f32::from(self.a) / 255.0, f32::from(under.a) / 255.0);
        let alpha = top + below * (1.0 - top);
        if alpha <= 0.0 {
            return Self::CLEAR;
        }
        let mix = |a: u8, b: u8| {
            let value = (f32::from(a) * top + f32::from(b) * below * (1.0 - top)) / alpha;
            to_byte(value)
        };
        Self {
            r: mix(self.r, under.r),
            g: mix(self.g, under.g),
            b: mix(self.b, under.b),
            a: to_byte(alpha * 255.0),
        }
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to a byte first"
)]
fn to_byte(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

impl FromStr for Color {
    type Err = NotAColor;

    fn from_str(text: &str) -> Result<Self, NotAColor> {
        let color = csscolorparser::parse(text.trim()).map_err(|_| NotAColor(text.to_owned()))?;
        let [r, g, b, a] = color.to_rgba8();
        Ok(Self { r, g, b, a })
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02X}{:02X}{:02X}", self.r, self.g, self.b)?;
        if self.a != 255 {
            write!(f, "{:02X}", self.a)?;
        }
        Ok(())
    }
}

impl fmt::Debug for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

#[cfg(test)]
#[path = "color_tests.rs"]
mod tests;
