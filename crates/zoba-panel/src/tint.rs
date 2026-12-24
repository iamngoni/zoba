//
//  Zoba
//  tint.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Colours the way somebody picks them: which hue, how strong, how bright, and
//! how solid.

use zoba_file::Color;

/// A colour that is being picked.
///
/// It says more than the colour itself: black is still a certain green when
/// that was only made darker, and is that green again when it gets brighter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tint {
    /// Where on the circle it is, from 0 to 360.
    pub hue: f64,
    /// From grey at 0 to all of the hue at 1.
    pub strong: f64,
    /// From black at 0 to as bright as it gets at 1.
    pub bright: f64,
    /// From nothing at 0 to all of it at 1.
    pub solid: f64,
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "kept between 0 and 255 first"
)]
fn byte(part: f64) -> u8 {
    (part * 255.0).round().clamp(0.0, 255.0) as u8
}

impl From<Color> for Tint {
    fn from(color: Color) -> Self {
        let [r, g, b, a] = [color.r, color.g, color.b, color.a].map(|own| f64::from(own) / 255.0);
        let (most, least) = (r.max(g).max(b), r.min(g).min(b));
        let far = most - least;
        let hue = if far <= 0.0 {
            0.0
        } else if most <= r {
            60.0 * ((g - b) / far).rem_euclid(6.0)
        } else if most <= g {
            60.0 * ((b - r) / far + 2.0)
        } else {
            60.0 * ((r - g) / far + 4.0)
        };
        Self {
            hue,
            strong: if most <= 0.0 { 0.0 } else { far / most },
            bright: most,
            solid: a,
        }
    }
}

impl From<Tint> for Color {
    fn from(tint: Tint) -> Self {
        let part = |shift: f64| {
            let at = (shift + tint.hue / 60.0).rem_euclid(6.0);
            let less = at.min(4.0 - at).clamp(0.0, 1.0);
            byte(tint.bright * (1.0 - tint.strong * less))
        };
        Self {
            r: part(5.0),
            g: part(3.0),
            b: part(1.0),
            a: byte(tint.solid),
        }
    }
}

impl Tint {
    /// A colour that has just changed. What it doesn't say itself stays as it
    /// was before.
    #[must_use]
    pub fn after(self, color: Color) -> Self {
        if Color::from(self) == color {
            return self;
        }
        let new = Self::from(color);
        let is_black = new.bright <= 0.0;
        let is_grey = is_black || new.strong <= 0.0;
        Self {
            hue: if is_grey { self.hue } else { new.hue },
            strong: if is_black { self.strong } else { new.strong },
            ..new
        }
    }

    /// All of its hue.
    #[must_use]
    pub fn pure(self) -> Color {
        Self {
            strong: 1.0,
            bright: 1.0,
            solid: 1.0,
            ..self
        }
        .into()
    }
}

/// A colour that goes well with another one: `turn` degrees further round, and
/// so much lighter. It looks as strong as the other.
#[must_use]
pub fn kin(color: Color, turn: f32, lighter: f32) -> Color {
    let own = csscolorparser::Color::from_rgba8(color.r, color.g, color.b, color.a);
    let [light, strong, hue, solid] = own.to_oklcha();
    let light = (light + lighter).clamp(0.12, 0.97);
    let new = csscolorparser::Color::from_oklcha(light, strong, hue + turn.to_radians(), solid);
    let [r, g, b, a] = new.clamp().to_rgba8();
    Color { r, g, b, a }
}

#[cfg(test)]
#[path = "tint_tests.rs"]
mod tests;
