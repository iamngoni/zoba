//
//  Zoba
//  mask.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What stands out in a picture. Each system has its own way to know.

#[cfg_attr(target_os = "macos", path = "mask/mac.rs")]
#[cfg_attr(target_os = "linux", path = "mask/linux.rs")]
#[cfg_attr(windows, path = "mask/windows.rs")]
mod system;

pub(crate) use self::system::mask;
/// Why there is no mask.
pub(crate) use crate::cut::CantCut as CantMask;
