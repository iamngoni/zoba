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
mod spacing;
mod stand_in;
mod svg;
mod text;
mod touch;
mod typing;
mod vector;
mod webp;

pub use coat::Stir;
pub use curve::{Bond, Curve, Knot, Near, Piece, Place, Spot, Strand};
pub use export::{CantExport, Format, Shot, encode};
pub use fonts::{FontAxis, FontSource, Fonts, NoSource, Supply, WeakFonts};
pub use icons::{
    IconName, IconPaths, families, find_icons, icon, icon_drawn_as, icon_font, icon_paths,
    icon_svg, icon_weight,
};
pub use lean::Lean;
pub use look::{Live, Look};
pub use mesh::Net;
pub use num::learn_numbers;
pub use pdf::Page;
pub use picture::{Picture, Pictures, bytes_of};
pub use scene::{Artist, Cover, Stock};
pub use setting::{Setting, Stretch};
pub use shader::{InputKind, ShaderError, ShaderInput, shader_inputs};
pub use svg::{Letters, css_name};
pub use text::{Glyphs, Line, SetText, TextCache, Typesetter, font_feature, line_height};
pub use typing::Caret;
pub use vector::{has_font, read_svg};
pub use webp::opened;

#[cfg(test)]
mod testing;
