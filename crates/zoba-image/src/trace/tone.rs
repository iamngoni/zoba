//
//  Zoba
//  tone.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Colours as points, which is how a trace compares them.

/// How much of a difference in red, green and blue the eye sees. Black and
/// white are 1 apart.
const WEIGHTS: [f32; 3] = [0.471_404_5, 0.666_666_7, 0.577_350_3];

/// A colour as a point. How far two of them are apart is about how different
/// they look, and every blend of two lies on the line between them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Tone(pub(super) [f32; 4]);

impl Tone {
    pub(super) fn of([red, green, blue, solid]: [u8; 4]) -> Self {
        let solid = f32::from(solid) / 255.0;
        let part = |value: u8, weight: f32| f32::from(value) / 255.0 * solid * weight;
        Self([
            part(red, WEIGHTS[0]),
            part(green, WEIGHTS[1]),
            part(blue, WEIGHTS[2]),
            solid,
        ])
    }

    /// The colour, as solid as it is.
    pub(super) fn color(self) -> [u8; 4] {
        let [red, green, blue, solid] = self.0;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "it is kept between 0 and 255"
        )]
        let byte = |value: f32| (value * 255.0).round().clamp(0.0, 255.0) as u8;
        let part = |value: f32, weight: f32| byte(value / weight / solid.max(1.0 / 255.0));
        [
            part(red, WEIGHTS[0]),
            part(green, WEIGHTS[1]),
            part(blue, WEIGHTS[2]),
            byte(solid),
        ]
    }

    /// Whether nothing can be seen of it.
    pub(super) fn is_clear(self) -> bool {
        self.0[3] < 0.08
    }

    /// Whether nothing can be seen through it.
    pub(super) fn is_solid(self) -> bool {
        self.0[3] > 0.97
    }

    fn dot(self, other: Self) -> f32 {
        let [a, b, c, d] = self.0;
        let [e, f, g, h] = other.0;
        a * e + b * f + c * g + d * h
    }

    pub(super) fn plus(self, other: Self) -> Self {
        let mut sum = self.0;
        for (part, more) in sum.iter_mut().zip(other.0) {
            *part += more;
        }
        Self(sum)
    }

    pub(super) fn times(self, by: f32) -> Self {
        Self(self.0.map(|part| part * by))
    }

    fn minus(self, other: Self) -> Self {
        self.plus(other.times(-1.0))
    }

    /// How far it is from another, times itself.
    pub(super) fn apart(self, other: Self) -> f32 {
        let way = self.minus(other);
        way.dot(way)
    }

    /// How far it is from another.
    pub(super) fn away(self, other: Self) -> f32 {
        self.apart(other).sqrt()
    }

    /// The point on the way to another: 0 is here and 1 is there.
    pub(super) fn toward(self, other: Self, part: f32) -> Self {
        self.plus(other.minus(self).times(part))
    }

    /// How far on the way from one to another this is, from 0 to 1.
    pub(super) fn between(self, from: Self, to: Self) -> f32 {
        let way = to.minus(from);
        let length = way.dot(way);
        if length <= f32::EPSILON {
            return 0.0;
        }
        (self.minus(from).dot(way) / length).clamp(0.0, 1.0)
    }
}
