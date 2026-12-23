//
//  Zoba
//  lib.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Draws designs with Skia and exports them.
//!
//! What goes in is a [`Node`](zoba_doc::Node) that layout has already placed.

mod behind;
mod border;
mod coat;
mod export;
mod fonts;
mod icons;
mod look;
mod measure;
mod mesh;
mod num;
mod paint;
mod pdf;
mod picture;
mod scene;
mod shader;
mod shadow;
mod shape;
mod stand_in;
mod text;

pub use coat::Stir;
pub use export::{CantExport, Format, Shot, encode};
pub use fonts::{FontSource, Fonts, NoSource, Supply, WeakFonts};
pub use icons::{IconName, find_icons, icon};
pub use look::{Live, Look};
pub use pdf::Page;
pub use picture::{Picture, Pictures};
pub use scene::{Artist, Stock};
pub use shader::{InputKind, ShaderError, ShaderInput, shader_inputs};
pub use text::{Glyphs, Line, SetText, TextCache, Typesetter};

#[cfg(test)]
mod testing;
