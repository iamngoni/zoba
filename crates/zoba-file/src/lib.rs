//
//  Zoba
//  lib.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The `.zob` file format: its values, layers and lines, and how they are
//! read and written. The contract is the Kanso note "Zoba · File format".
//!
//! Text comes in once, here, and leaves as types that can't hold a wrong
//! value. Nothing in this crate knows about layout, drawing or editing.

mod color;
mod comment;
mod file;
mod go;
mod id;
mod json;
mod key;
mod layer;
mod paint;
mod real;
mod refs;
mod size;
mod svg;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
mod text;
mod title;
mod value;
mod var;
mod way;

pub use color::{Color, Mix};
pub use comment::{Comment, Reply};
pub use file::{
    Asset, AssetData, DEEPEST, File, Header, Library, Line, NotAPicture, NotZob, PageLines,
    Problem, Reading, VERSION, read, write, write_comment, write_layer, write_page, write_var,
};
pub use go::{Go, Motion};
pub use id::{AssetId, Id, IdMaker, Name, Path, Ref};
pub use json::{Expected, JsonMap};
pub use key::{Key, Opaque, SetValues, Value, alias};
pub use layer::{Guides, Kind, Layer, Page, Props};
pub use paint::{
    Blend, Cap, Effect, EffectKind, Fit, Input, Inputs, Join, MeshPoint, Paint, PaintKind, Paints,
    Point, Stop, Stroke, StrokeAlign, is_amount,
};
pub use real::Real;
pub use refs::Refs;
pub use size::way_up;
pub use svg::{Aspect, has_size, sized_svg, whole_svg};
pub use text::{Case, Run, TextAlign, TextValue, VAlign};
pub use title::file_title;
pub use value::{
    Align, Bind, Combine, Corners, Device, Edges, FillRule, Flip, Gap, Justify, LayoutMode,
    Overrides, Pack, Pin, PinX, PinY, Place, PropDef, PropDefs, Size, Theme, Track, Tracks,
    VariantAxes,
};
pub use var::{Axis, Var, VarValue};
pub use way::{absolute, relative};
