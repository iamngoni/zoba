//
//  Zoba
//  num.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Between the precise numbers designs are laid out in and the ones Skia
//! draws with.

use std::{ffi::c_void, ptr, sync::Once};

use skia_safe::{Color as SkColor, Color4f, Path, Rect as SkRect};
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

unsafe extern "C" {
    /// How numbers are written in a locale. Without one, the plain one of C.
    fn localeconv_l(locale: *const c_void) -> *const c_void;
}

/// Has the Mac look up how decimal numbers are written, once and by itself.
///
/// It keeps a table for that, which is filled in when something first needs
/// it. Skia copies that table whenever it reads numbers, such as those in path
/// data, and the Mac doesn't lock it for that. So a copy made while another
/// thread has the table filled in can lack the decimal point, and then the Mac
/// ends the whole program (`loc->decimal_point is NULL`, seen on 27.3).
/// Everything that draws comes by here first, and programs do before they
/// start any threads.
pub fn learn_numbers() {
    static FIRST: Once = Once::new();
    FIRST.call_once(|| {
        // SAFETY: no locale is the one of C, which is always there.
        unsafe { localeconv_l(ptr::null()) };
    });
}

/// Reads path data. `None` when it isn't any.
pub(crate) fn read_path(data: &str) -> Option<Path> {
    learn_numbers();
    Path::from_svg(data)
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
