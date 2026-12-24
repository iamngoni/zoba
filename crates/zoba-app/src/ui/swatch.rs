//
//  Zoba
//  swatch.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Small squares of paint.

use std::{collections::HashMap, sync::Arc};

use gpui_kit::{
    AnyElement, App, Global, IntoElement as _, ParentElement as _, RenderImage, Styled as _,
    checkerboard, div, hsla, img, px,
};
use skia_safe::{ImageInfo, surfaces};
use zoba_doc::{Fill, FillKind, Node, Rect, Shape};
use zoba_draw::{Artist, Look as Moment, Stock};
use zoba_file::{Blend, Color, Id};

use crate::{
    look::{Look, paint},
    picture::from_pixels,
};

/// How many pixels a point has in them, whatever the screen has.
const FINE: f32 = 2.0;

/// How many pictures are kept.
const MOST: usize = 256;

/// Draws what isn't one colour, and keeps the pictures of it.
pub struct Swatches {
    artist: Artist,
    made: HashMap<String, Arc<RenderImage>>,
}

impl std::fmt::Debug for Swatches {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Swatches")
            .field("made", &self.made.len())
            .finish_non_exhaustive()
    }
}

impl Global for Swatches {}

impl Swatches {
    /// Without any yet.
    #[must_use]
    pub fn new(stock: &Stock) -> Self {
        Self {
            artist: Artist::new(stock),
            made: HashMap::new(),
        }
    }

    fn picture(&mut self, fills: &[Fill], size: (f32, f32)) -> Option<Arc<RenderImage>> {
        let key = format!("{size:?}{fills:?}");
        if let Some(made) = self.made.get(&key) {
            return Some(Arc::clone(made));
        }
        #[expect(clippy::cast_possible_truncation, reason = "it is a few points wide")]
        let (w, h) = ((size.0 * FINE) as i32, (size.1 * FINE) as i32);
        let mut node = Node::new(Id::from_hash("swatch").into(), "", Shape::Rect);
        node.rect = Rect::new(0.0, 0.0, size.0.into(), size.1.into());
        node.fills = fills.into();
        let mut surface = surfaces::raster_n32_premul((w, h))?;
        let canvas = surface.canvas();
        canvas.scale((FINE, FINE));
        let look = Moment {
            wait: false,
            ..Moment::default()
        };
        self.artist.draw_in_place(canvas, &node, &look);
        let is_whole = !self.artist.stirred().coming;
        let info = ImageInfo::new(
            (w, h),
            skia_safe::ColorType::BGRA8888,
            skia_safe::AlphaType::Unpremul,
            None,
        );
        let row = usize::try_from(w).ok()? * 4;
        let mut pixels = vec![0; row * usize::try_from(h).ok()?];
        if !surface.read_pixels(&info, &mut pixels, row, (0, 0)) {
            return None;
        }
        let image = from_pixels(pixels, w.try_into().ok()?, h.try_into().ok()?)?;
        if is_whole {
            if self.made.len() >= MOST {
                self.made.clear();
            }
            self.made.insert(key, Arc::clone(&image));
        }
        Some(image)
    }
}

/// A square of paint, this large. Without paint, nobody knows what it is.
pub fn swatch(fills: &[Fill], size: f32, cx: &mut App) -> AnyElement {
    patch(fills, (size, size), 4.0, cx)
}

/// The same in any size, with corners of its own.
pub fn patch(fills: &[Fill], size: (f32, f32), radius: f32, cx: &mut App) -> AnyElement {
    let look = Look::of(cx);
    let edge = if look.is_dark {
        hsla(0.0, 0.0, 1.0, 0.16)
    } else {
        hsla(0.0, 0.0, 0.0, 0.14)
    };
    let own = div()
        .relative()
        .flex_none()
        .w(px(size.0))
        .h(px(size.1))
        .rounded(px(radius))
        .overflow_hidden();
    let around = div()
        .absolute()
        .inset_0()
        .rounded(px(radius))
        .border_1()
        .border_color(edge);
    let filled = match fills {
        [] => {
            let line = div()
                .size_full()
                .bg(gpui_kit::pattern_slash(look.faint, 1.0, 3.0));
            own.child(line)
        }
        [fill] if let Some(color) = plain(fill) => {
            if color.a == u8::MAX {
                own.bg(paint(color))
            } else {
                // Left as it is, and right without what is behind it.
                let solid = Color {
                    a: u8::MAX,
                    ..color
                };
                own.child(squares(look))
                    .child(div().absolute().inset_0().bg(paint(color)))
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left_0()
                            .w(px(size.0 / 2.0))
                            .bg(paint(solid)),
                    )
            }
        }
        fills => {
            let made = cx
                .has_global::<Swatches>()
                .then(|| cx.global_mut::<Swatches>().picture(fills, size))
                .flatten();
            own.child(squares(look))
                .children(made.map(|made| img(made).absolute().inset_0().size_full()))
        }
    };
    filled.child(around).into_any_element()
}

/// What shows through where paint isn't solid.
#[must_use]
pub fn squares(look: &'static Look) -> gpui_kit::Div {
    let (paper, square) = if look.is_dark {
        (hsla(0.0, 0.0, 0.42, 1.0), hsla(0.0, 0.0, 0.3, 1.0))
    } else {
        (hsla(0.0, 0.0, 1.0, 1.0), hsla(0.0, 0.0, 0.82, 1.0))
    };
    div()
        .absolute()
        .inset_0()
        .bg(paper)
        .child(div().size_full().bg(checkerboard(square, 4.0)))
}

/// Its colour, when that is all it is.
fn plain(fill: &Fill) -> Option<Color> {
    let FillKind::Solid(color) = fill.kind else {
        return None;
    };
    if fill.blend != Blend::Normal {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "it is between 0 and 255"
    )]
    let a = (f32::from(color.a) * fill.opacity.clamp(0.0, 1.0)).round() as u8;
    Some(Color { a, ..color })
}

#[cfg(test)]
#[path = "swatch_tests.rs"]
mod tests;
