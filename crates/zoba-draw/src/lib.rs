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
#![cfg_attr(
    test,
    allow(
        clippy::needless_pass_by_value,
        reason = "tests write JSON where they use it"
    )
)]

mod behind;
mod border;
mod coat;
mod curve;
mod export;
mod fonts;
mod icons;
mod lean;
mod look;
mod measure;
mod mesh;
mod num;
mod paint;
mod pdf;
mod picture;
mod png;
mod scene;
mod setting;
mod shader;
mod shadow;
mod shape;
mod stand_in;
mod svg;
mod text;
mod touch;
mod typing;

pub use coat::Stir;
pub use curve::{Bond, Curve, Knot, Near, Piece, Place, Spot, Strand};
pub use export::{CantExport, Format, Shot, encode};
pub use fonts::{FontSource, Fonts, NoSource, Supply, WeakFonts};
pub use icons::{IconName, families, find_icons, icon, icon_font, icon_svg};
pub use lean::Lean;
pub use look::{Live, Look};
pub use mesh::Net;
pub use pdf::Page;
pub use picture::{Picture, Pictures};
pub use scene::{Artist, Stock};
pub use setting::{Setting, Stretch};
pub use shader::{InputKind, ShaderError, ShaderInput, shader_inputs};
pub use svg::Letters;
pub use text::{Glyphs, Line, SetText, TextCache, Typesetter, font_feature};
pub use typing::Caret;

#[cfg(test)]
mod testing;
