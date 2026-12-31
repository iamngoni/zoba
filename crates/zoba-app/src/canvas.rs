//
//  Zoba
//  canvas.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The drawing area: a surface under the panels, drawn on its own thread,
//! and what the mouse and the keyboard do on it.

mod easel;
mod painter;
pub mod player;
mod press;
pub mod surface;
mod view;
mod write;

pub use easel::Easel;
pub use painter::{Brush, Sheet, Shown};
pub use view::{CanvasView, Wish};
