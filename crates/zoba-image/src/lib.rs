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
mod mask;
mod net;
mod painter;
mod pixels;
mod score;
mod svg;
mod take;
#[cfg(test)]
mod testing;
mod trace;

pub use cut::{CantCut, cut_out};
pub use found::{CantFind, Found, Seen, Wanted, find, see};
pub use net::{CantFetch, Net, Reach, Web};
pub use painter::{CantPaint, ON_A_SHEET, Painter, Task, Ways, grid};
pub use pixels::Pixels;
pub use svg::{Drawing, layers_of};
pub use take::{CantTake, take_in};
pub use trace::{Care, Shape, Traced, trace};
