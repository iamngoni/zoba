//
//  Zoba
//  look.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! How a design is looked at.

use std::path::Path;

use skia_safe::Image;
use zoba_doc::Node;

/// The latest picture of a live web page, when there is one.
pub type Live<'a> = &'a (dyn Fn(&Node) -> Option<Image> + Sync);

/// The moment a design is looked at, and the things around it that change what
/// is drawn.
#[derive(Clone, Copy)]
pub struct Look<'a> {
    /// The time shaders are told, in seconds.
    pub time: f32,
    /// Where the pointer is, in the space of the canvas before anything is
    /// drawn.
    pub pointer: Option<(f32, f32)>,
    /// Whether the sides of boxes are moved onto the edges of pixels, so they
    /// are sharp. A PDF has no pixels.
    pub snap: bool,
    /// Whether to wait for pictures to be read. Without waiting they are left
    /// out until they are ready.
    pub wait: bool,
    /// The folder of the design, where pictures it links to are.
    pub folder: Option<&'a Path>,
    /// Pictures of live web pages.
    pub live: Live<'a>,
}

impl Default for Look<'_> {
    fn default() -> Self {
        Self {
            time: 0.0,
            pointer: None,
            snap: true,
            wait: true,
            folder: None,
            live: &|_| None,
        }
    }
}
