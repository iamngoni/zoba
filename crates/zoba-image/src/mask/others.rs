//
//  Zoba
//  others.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What stands out in a picture where the system can't say.

use super::super::CantMask;
use crate::pixels::Pixels;

/// How much of each pixel is in front, from 0 to 1.
pub(crate) const fn mask(_: &Pixels) -> Result<Vec<f32>, CantMask> {
    Err(CantMask::NotHere)
}
