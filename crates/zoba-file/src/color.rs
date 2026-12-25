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

/// The space in which one colour turns into another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mix {
    /// By the numbers of the file, as gradients in most programs do.
    Srgb,
    /// As light mixes.
    Linear,
    /// As it looks to people.
    Oklab,
    /// As it looks to people, and around the colour wheel the shorter way.
    Oklch,
}

impl Color {
    /// The colour that is a `share` of the way to another. What can't be seen
    /// has no say in how the rest looks.
    #[must_use]
    pub fn toward(self, other: Self, share: f32, mix: Mix) -> Self {
        let share = share.clamp(0.0, 1.0);
        let parts = |own: Self| {
            let own = csscolorparser::Color::from_rgba8(own.r, own.g, own.b, own.a);
            match mix {
                Mix::Srgb => [own.r, own.g, own.b, own.a],
                Mix::Linear => own.to_linear_rgba(),
                Mix::Oklab => own.to_oklaba(),
                Mix::Oklch => own.to_oklcha(),
            }
        };
        let (mut from, mut to) = (parts(self), parts(other));
        if mix == Mix::Oklch {
            // A grey has no hue of its own.
            if from[1] < 1e-3 {
                from[2] = to[2];
            }
            if to[1] < 1e-3 {
                to[2] = from[2];
            }
            let half = std::f32::consts::PI;
            to[2] = from[2] + (to[2] - from[2] + half).rem_euclid(half * 2.0) - half;
        }
        let between = |a: f32, b: f32| a + (b - a) * share;
        let alpha = between(from[3], to[3]);
        if alpha <= 0.0 {
            return Self::CLEAR;
        }
        let part = |at: usize| {
            if mix == Mix::Oklch && at == 2 {
                return between(from[at], to[at]);
            }
            between(from[at] * from[3], to[at] * to[3]) / alpha
        };
        let [a, b, c] = [part(0), part(1), part(2)];
        let mixed = match mix {
            Mix::Srgb => csscolorparser::Color::new(a, b, c, alpha),
            Mix::Linear => csscolorparser::Color::from_linear_rgba(a, b, c, alpha),
            Mix::Oklab => csscolorparser::Color::from_oklaba(a, b, c, alpha),
            Mix::Oklch => csscolorparser::Color::from_oklcha(a, b, c, alpha),
        };
        let [r, g, b, a] = mixed.to_rgba8();
        Self { r, g, b, a }
    }
}

/// Reads a colour in a space that has a name, such as
/// `color(display-p3 1 0.5 0 / 50%)`. What a screen for sRGB can't show
/// becomes the nearest it can.
fn in_space(text: &str) -> Option<csscolorparser::Color> {
    /// From the light of other primaries to that of sRGB.
    const P3: [[f32; 3]; 3] = [
        [1.224_94, -0.224_94, 0.0],
        [-0.042_057, 1.042_057, 0.0],
        [-0.019_637_6, -0.078_636, 1.098_273_6],
    ];
    const A98: [[f32; 3]; 3] = [
        [1.398_355_7, -0.398_355_7, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, -0.042_939, 1.042_939],
    ];
    const REC2020: [[f32; 3]; 3] = [
        [1.660_491, -0.587_641_1, -0.072_849_9],
        [-0.124_550_5, 1.132_899_9, -0.008_349_4],
        [-0.018_150_8, -0.100_578_9, 1.118_729_7],
    ];
    const XYZ: [[f32; 3]; 3] = [
        [3.240_97, -1.537_383_2, -0.498_610_8],
        [-0.969_243_6, 1.875_967_5, 0.041_555_1],
        [0.055_630_1, -0.203_977, 1.056_971_5],
    ];
    let own = text.strip_prefix("color(")?.strip_suffix(')')?;
    let (parts, alpha) = own.split_once('/').unwrap_or((own, "1"));
    let value = |text: &str| {
        let text = text.trim();
        if text == "none" {
            return Some(0.0);
        }
        let (text, whole) = text
            .strip_suffix('%')
            .map_or((text, 1.0), |own| (own, 100.0));
        let value = text.parse::<f32>().ok().filter(|own| own.is_finite())?;
        Some(value / whole)
    };
    let mut parts = parts.split_whitespace();
    let space = parts.next()?;
    let own = [
        value(parts.next()?)?,
        value(parts.next()?)?,
        value(parts.next()?)?,
    ];
    let alpha = value(alpha)?;
    if space == "srgb" {
        return Some(csscolorparser::Color::new(own[0], own[1], own[2], alpha));
    }
    let linear = |own: f32| {
        let size = own.abs();
        let light = if size <= 0.040_45 {
            size / 12.92
        } else {
            ((size + 0.055) / 1.055).powf(2.4)
        };
        light.copysign(own)
    };
    let power = |own: f32| own.abs().powf(563.0 / 256.0).copysign(own);
    let wide = |own: f32| {
        let size = own.abs();
        let light = if size < 0.081_24 {
            size / 4.5
        } else {
            ((size + 0.099_296_8) / 1.099_296_8).powf(1.0 / 0.45)
        };
        light.copysign(own)
    };
    let (light, way) = match space {
        "srgb-linear" => (own, None),
        "display-p3" => (own.map(linear), Some(P3)),
        "a98-rgb" => (own.map(power), Some(A98)),
        "rec2020" => (own.map(wide), Some(REC2020)),
        "xyz" | "xyz-d65" => (own, Some(XYZ)),
        _ => return None,
    };
    let light = way.map_or(light, |way| {
        way.map(|row| row.iter().zip(light).map(|(a, b)| a * b).sum())
    });
    let [r, g, b] = light;
    Some(csscolorparser::Color::from_linear_rgba(r, g, b, alpha))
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
        let own = text.trim();
        let color = in_space(own).or_else(|| csscolorparser::parse(own).ok());
        let color = color.ok_or_else(|| NotAColor(text.to_owned()))?;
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
