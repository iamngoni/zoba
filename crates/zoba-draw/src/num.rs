//
//  Zoba
//  num.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Between the precise numbers designs are laid out in and the ones Skia
//! draws with.

use skia_safe::{Color as SkColor, Color4f, Rect as SkRect};
use zoba_doc::Rect;
use zoba_file::Color;

/// A length for Skia, which works in single precision.
#[expect(
    clippy::cast_possible_truncation,
    reason = "single precision is what the GPU has"
)]
pub(crate) const fn px(value: f64) -> f32 {
    value as f32
}

/// A box from Skia.
pub(crate) fn from_sk(rect: &SkRect) -> Rect {
    Rect::new(
        f64::from(rect.left),
        f64::from(rect.top),
        f64::from(rect.width()),
        f64::from(rect.height()),
    )
}

/// A colour for Skia.
pub(crate) fn sk_color(color: Color) -> Color4f {
    SkColor::from_argb(color.a, color.r, color.g, color.b).into()
}
