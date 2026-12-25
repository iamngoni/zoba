//
//  Zoba
//  mac.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! How a Mac knows the way numbers are written.

use std::{ffi::c_void, ptr};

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
pub(super) fn learn_numbers() {
    // SAFETY: no locale is the one of C, which is always there.
    unsafe { localeconv_l(ptr::null()) };
}
