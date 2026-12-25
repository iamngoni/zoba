//
//  Zoba
//  linux.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The surface on Linux.

#[path = "others.rs"]
mod others;

use std::sync::Arc;

use gpui_kit::{AnyElement, Window};
use zoba_file::Color;

use super::{Painter, Shared};

pub use self::others::{Pane, Surface};

/// Stands for a hidden pointer. GPUI can't hide it here.
#[derive(Debug)]
pub struct Hidden(());

impl Hidden {
    /// Whether the pointer can be hidden at all.
    pub const WORKS: bool = false;

    /// Leaves it where it is.
    #[must_use]
    pub const fn hide() -> Self {
        Self(())
    }
}

/// A way to show frames under the window. There is none here.
enum Direct {}

/// Where the window shows what is under it, which is nowhere.
#[derive(Debug)]
enum Lens {}

impl Direct {
    const fn of(_: &Window, _: &Arc<Shared>) -> Option<(Self, Lens)> {
        None
    }

    fn draw(self, _: &Shared, _: &mut impl Painter, _: &mut dyn FnMut(bool)) {
        match self {}
    }
}

impl Lens {
    fn set_ground(&self, _: Color) {
        match *self {}
    }

    fn element(&self) -> AnyElement {
        match *self {}
    }
}
