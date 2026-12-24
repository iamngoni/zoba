//
//  Zoba
//  easel.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What holds the sheet in a window: the Metal view, or a picture of the sheet
//! where there is no screen to draw on.

use std::sync::Arc;

use gpui_kit::{
    AnyElement, App, IntoElement as _, NativeView, RenderImage, Styled as _, Window, img,
};
use zoba_draw::Stock;

use crate::{
    canvas::{
        Brush, Sheet,
        surface::{Surface, SurfaceError, Viewport},
    },
    look::paint,
    picture::from_pixels,
};

/// Holds a sheet in a window.
pub enum Easel {
    /// It is drawn on its own thread, as fast as the screen can show it.
    Live {
        /// The thread and its layer.
        surface: Surface,
        /// The view it is in.
        view: NativeView,
    },
    /// A picture of it is made whenever the window is drawn. This is for
    /// windows that nobody sees.
    Still {
        /// What draws it.
        brush: Box<Brush>,
        /// How big it is.
        viewport: Option<Viewport>,
        /// The last one.
        image: Option<Arc<RenderImage>>,
    },
    /// It isn't shown at all.
    Blind,
}

impl std::fmt::Debug for Easel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Live { .. } => "Live",
            Self::Still { .. } => "Still",
            Self::Blind => "Blind",
        })
    }
}

impl Easel {
    /// One that is drawn as fast as the screen can show it.
    ///
    /// # Errors
    ///
    /// Says why there can't be one, such as in a window without a screen.
    pub fn live(
        stock: &Stock,
        sheet: Sheet,
        window: &mut Window,
        cx: &mut App,
    ) -> Result<Self, SurfaceError> {
        let stock = stock.clone();
        let surface = Surface::new(move || Brush::new(&stock, sheet))?;
        // SAFETY: The view is alive, and in no other window.
        #[expect(unsafe_code, reason = "GPUI can't know that the view is alive")]
        let view = unsafe { NativeView::new(surface.view(), window, cx) };
        let view = view.map_err(|error| SurfaceError::NoView(error.to_string()))?;
        Ok(Self::Live { surface, view })
    }

    /// One that is a picture.
    #[must_use]
    pub fn still(stock: &Stock, sheet: Sheet) -> Self {
        Self::Still {
            brush: Box::new(Brush::new(stock, sheet)),
            viewport: None,
            image: None,
        }
    }

    /// Says how big the canvas is.
    pub fn resize(&mut self, new: Viewport) {
        match self {
            Self::Live { surface, .. } => surface.resize(new),
            Self::Still {
                viewport, image, ..
            } => {
                if *viewport != Some(new) {
                    *viewport = Some(new);
                    *image = None;
                }
            }
            Self::Blind => {}
        }
    }

    /// Has the sheet drawn again.
    pub fn redraw(&mut self) {
        match self {
            Self::Live { surface, .. } => surface.redraw(),
            Self::Still { image, .. } => *image = None,
            Self::Blind => {}
        }
    }

    /// The colour that shows before the first frame, and for a moment where
    /// the canvas has just become larger.
    pub fn set_ground(&self, ground: zoba_file::Color, cx: &mut App) {
        if let Self::Live { surface, view } = self {
            surface.set_ground(ground);
            view.set_background(paint(ground), cx);
        }
    }

    /// What is put in the window.
    pub fn element(&mut self) -> Option<AnyElement> {
        match self {
            Self::Live { view, .. } => Some(view.clone().into_any_element()),
            Self::Still {
                brush,
                viewport,
                image,
            } => {
                let viewport = (*viewport)?;
                if image.is_none() {
                    let pixels = brush.still(viewport)?;
                    *image = from_pixels(pixels, viewport.width, viewport.height);
                }
                let image = image.clone()?;
                Some(img(image).size_full().into_any_element())
            }
            Self::Blind => None,
        }
    }
}
