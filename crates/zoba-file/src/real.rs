//
//  Zoba
//  real.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Numbers as a design file stores them: finite, and rounded the same way
//! every time so a saved file reads back as exactly the design it came from.

/// The largest coordinate or length a file may hold, in either direction.
const LIMIT: f64 = 1.0e9;

/// A finite number, rounded when it is made.
///
/// Lengths and angles keep 3 decimals and fractions such as opacity keep 5.
/// Being finite and free of `-0`, it can be compared and hashed.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct Real(f64);

impl Eq for Real {}

impl std::hash::Hash for Real {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.to_bits().hash(state);
    }
}

impl Real {
    /// Zero.
    pub const ZERO: Self = Self(0.0);
    /// One.
    pub const ONE: Self = Self(1.0);

    /// A length, angle or count, kept to 3 decimals.
    ///
    /// `None` when the value isn't finite or is absurdly large.
    #[must_use]
    pub fn new(value: f64) -> Option<Self> {
        Self::rounded(value, 1_000.0)
    }

    /// A fraction such as an opacity or a gradient stop, kept to 5 decimals.
    #[must_use]
    pub fn fraction(value: f64) -> Option<Self> {
        Self::rounded(value, 100_000.0)
    }

    /// A length from a value that has already been worked out, such as a drag.
    /// Anything a file can't hold becomes the nearest value it can.
    #[must_use]
    pub fn clamped(value: f64) -> Self {
        if value.is_nan() {
            return Self::ZERO;
        }
        Self::new(value.clamp(-LIMIT, LIMIT)).unwrap_or(Self::ZERO)
    }

    fn rounded(value: f64, steps: f64) -> Option<Self> {
        if !value.is_finite() || value.abs() > LIMIT {
            return None;
        }
        // Adding zero turns -0 into 0.
        Some(Self((value * steps).round() / steps + 0.0))
    }

    /// The number itself.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }

    /// The number as Skia and GPUI take it.
    #[must_use]
    #[expect(clippy::cast_possible_truncation, reason = "drawing works in f32")]
    pub const fn to_f32(self) -> f32 {
        self.0 as f32
    }

    /// The number as JSON, without a trailing `.0`.
    #[must_use]
    pub fn to_json(self) -> serde_json::Value {
        #[expect(clippy::cast_possible_truncation, reason = "whole and below the limit")]
        if self.0.fract() == 0.0 {
            serde_json::Value::from(self.0 as i64)
        } else {
            serde_json::Value::from(self.0)
        }
    }
}

impl std::fmt::Display for Real {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl From<i32> for Real {
    fn from(value: i32) -> Self {
        Self::clamped(f64::from(value))
    }
}

#[cfg(test)]
#[path = "real_tests.rs"]
mod tests;
