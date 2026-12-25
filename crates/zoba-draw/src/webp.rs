//
//  Zoba
//  webp.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Picture files as Skia has them, WebP among them. Skia comes with that on
//! some systems, and on others it is read and written here.

#[cfg_attr(unix, path = "webp/skia.rs")]
#[cfg_attr(windows, path = "webp/windows.rs")]
mod system;

use skia_safe::Image;

pub(crate) use self::system::write;

/// Opens a picture file of any kind that designs can have, the way up it was
/// taken. Its pixels may only be read once they are needed.
#[must_use]
pub fn opened(file: &[u8]) -> Option<Image> {
    system::opened(file)
}
