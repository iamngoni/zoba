//
//  Zoba
//  lib.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Pictures for designs.

mod cut;
mod found;
mod look;
mod mask;
mod net;
mod painter;
mod pixels;
mod sense;
#[cfg(any(test, feature = "testing"))]
mod shelf;
mod svg;
mod take;
#[cfg(test)]
mod testing;
mod trace;
#[cfg(target_os = "macos")]
mod vision;

pub use cut::{CantCut, cut_out};
pub use found::{CantFind, Found, Seen, Wanted, find};
pub use net::{CantFetch, Net, Reach, Web, data_in};
pub use painter::{CantPaint, ON_A_SHEET, Painter, Task, Ways, grid};
pub use pixels::Pixels;
#[cfg(any(test, feature = "testing"))]
pub use shelf::{Photo, Shelf};
pub use svg::{Drawing, layers_of};
pub use take::{CantTake, lighten, take_in};
pub use trace::{Care, Shape, Traced, trace};
