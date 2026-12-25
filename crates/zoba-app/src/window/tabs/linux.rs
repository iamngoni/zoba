//
//  Zoba
//  linux.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What is beside the tabs on Linux. There is nothing
//! yet.

use gpui_kit::{AnyElement, App, Entity, Window};

use crate::ui::floats::Floats;

/// What comes before the first tab.
pub(super) const fn before(_: &Entity<Floats>, _: &App) -> Option<AnyElement> {
    None
}

/// What comes after the last one.
pub(super) const fn after(_: &Window, _: &App) -> Option<AnyElement> {
    None
}
