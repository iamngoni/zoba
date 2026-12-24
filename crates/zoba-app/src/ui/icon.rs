//
//  Zoba
//  icon.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Icons in the colour of the words around them.

use gpui_kit::{App, IntoElement, RenderOnce, SharedString, Styled as _, Window, px, svg};

/// An icon.
#[derive(IntoElement)]
pub struct Icon {
    path: SharedString,
    size: f32,
}

/// One of Lucide's icons, so many points wide.
#[must_use]
pub fn icon(name: &str, size: f32) -> Icon {
    icon_at(format!("icons/{name}.svg"), size)
}

/// An icon by where it is.
#[must_use]
pub fn icon_at(path: impl Into<SharedString>, size: f32) -> Icon {
    Icon {
        path: path.into(),
        size,
    }
}

impl RenderOnce for Icon {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        svg()
            .path(self.path)
            .size(px(self.size))
            .flex_none()
            .text_color(window.text_style().color)
    }
}
