//
//  Zoba
//  behind.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Glass and the like on canvases that can't be read back.
//!
//! A layer that blurs or bends what is behind it reads what has been drawn so
//! far. A PDF is written, not drawn, so there is nothing to read. There, the
//! page is first drawn as a picture up to that layer, and the part under it is
//! put where the change would have been.
//!
//! Shaders and blurs are pictures on paper too. Skia would make them itself,
//! but not sharp enough. So are colours that fade. In a file they are colours
//! with a mask, which not every reader puts in the right place: Apple's leaves
//! them out in a layer that is see-through itself, or a mask.

use std::{collections::HashMap, ptr};

use skia_safe::{
    Canvas, FilterMode, IRect, Image, Matrix, Paint, Rect as SkRect, RoundOut, SamplingOptions,
    image::RequiredProperties,
};
use zoba_doc::{Fill, FillKind, Fx, Node, Shape};
use zoba_file::Blend;

use crate::{
    export::{CantExport, Shot},
    look::Look,
    num::{from_sk, px},
    scene::{Artist, scale_of},
};

/// How many pixels a unit takes where a picture has to do.
const DENSITY: f32 = 2.0;

/// Where to stop drawing a page.
pub(crate) struct Halt {
    at: *const Node,
    /// Once the layer is finished, rather than before it is drawn itself.
    is_whole: bool,
    /// How far the layer reaches, once drawing got there.
    reached: Option<SkRect>,
}

/// The page up to a layer that changes what is behind it.
#[derive(Clone)]
pub(crate) struct Back {
    pub image: Image,
    /// Where it is on the page.
    pub at: SkRect,
    /// Whether the layer itself is in it.
    pub is_whole: bool,
}

/// What a page looks like behind some of its layers.
#[derive(Default)]
pub(crate) struct Backs {
    seen: HashMap<*const Node, Back>,
    /// From the page to the canvas.
    page: Matrix,
}

impl Backs {
    pub fn get(&self, node: &Node) -> Option<&Back> {
        self.seen.get(&ptr::from_ref(node))
    }

    /// Draws one, whatever space the canvas is in now. Whoever asks for it has
    /// already cut out where it goes.
    pub fn draw(&self, canvas: &Canvas, back: &Back) {
        let Some(to_page) = canvas.local_to_device_as_3x3().invert() else {
            return;
        };
        canvas.concat(&(to_page * self.page));
        canvas.draw_image_rect_with_sampling_options(
            &back.image,
            None,
            back.at,
            SamplingOptions::from(FilterMode::Linear),
            &Paint::default(),
        );
    }
}

impl Artist {
    /// Draws a page on a canvas that can't be read back.
    pub(crate) fn write(
        &mut self,
        canvas: &Canvas,
        nodes: &[&Node],
        shot: &Shot,
        look: &Look<'_>,
    ) -> Result<(), CantExport> {
        self.backs = self.look_behind(nodes, shot, look)?;
        self.backs.page = canvas.local_to_device_as_3x3();
        self.is_on_paper = true;
        for node in nodes {
            self.draw(canvas, node, look);
        }
        self.is_on_paper = false;
        self.backs = Backs::default();
        Ok(())
    }

    /// Draws something that paper can only show as a picture. `area` is how
    /// far it reaches, and how it mixes with the page comes from `over`.
    pub(crate) fn as_picture(
        &mut self,
        canvas: &Canvas,
        area: SkRect,
        over: &Paint,
        draw: &mut dyn FnMut(&mut Self, &Canvas),
    ) {
        if !self.is_on_paper {
            return draw(self, canvas);
        }
        let shot = Shot {
            area: from_sk(&area),
            scale: 1.0,
            background: None,
        };
        self.is_on_paper = false;
        let image = self.image(&shot.within(DENSITY * scale_of(canvas)), draw);
        self.is_on_paper = true;
        if let Ok(image) = image {
            let mut paint = Paint::default();
            paint.set_blender(over.blender());
            let smooth = SamplingOptions::from(FilterMode::Linear);
            canvas.draw_image_rect_with_sampling_options(&image, None, area, smooth, &paint);
        }
    }

    /// What is behind every layer that changes it.
    pub(crate) fn look_behind(
        &mut self,
        nodes: &[&Node],
        shot: &Shot,
        look: &Look<'_>,
    ) -> Result<Backs, CantExport> {
        let mut readers = Vec::new();
        for node in nodes {
            self.readers(node, &mut readers);
        }
        let mut backs = Backs::default();
        if readers.is_empty() {
            return Ok(backs);
        }
        let shot = shot.within(DENSITY);
        for (node, is_whole) in readers {
            let halt = Halt {
                at: node,
                is_whole,
                reached: None,
            };
            self.halt = Some(halt);
            let image = self.picture(nodes, &shot, look);
            let reached = self.halt.take().and_then(|halt| halt.reached);
            let (image, Some(reached)) = (image?, reached) else {
                continue;
            };
            let Some(part) = IRect::intersect(&image.bounds(), &reached.round_out()) else {
                continue;
            };
            let options = RequiredProperties::default();
            let Some(image) = image.make_subset(None, part, options) else {
                continue;
            };
            let mut place = Matrix::translate((px(shot.area.x), px(shot.area.y)));
            place.pre_scale((1.0 / shot.scale, 1.0 / shot.scale), None);
            let (at, _) = place.map_rect(SkRect::from(part));
            backs.seen.insert(
                node,
                Back {
                    image,
                    at,
                    is_whole,
                },
            );
        }
        Ok(backs)
    }

    /// Finds the layers that change what is behind them, and whether they are
    /// part of the picture themselves.
    fn readers<'n>(&mut self, node: &'n Node, found: &mut Vec<(&'n Node, bool)>) {
        if node.opacity <= 0.0 {
            return;
        }
        let mut is_whole = false;
        if let Shape::Text(words) = &node.shape {
            // Paper can't show a shader or a fade in the shape of letters.
            let mut fills = words.runs.iter().flat_map(|run| run.style.fills.iter());
            is_whole = fills.any(|fill| {
                matches!(fill.kind, FillKind::Shader { .. })
                    || is_unknown(fill.blend)
                    || fades(fill)
            });
        }
        is_whole |= is_unknown(node.blend);
        let borders = node.borders.iter().flat_map(|border| border.fills.iter());
        for fill in node.fills.iter().chain(borders) {
            is_whole |= self.fill_reads(fill);
        }
        let mut changes = false;
        for effect in node.effects.iter() {
            match effect {
                Fx::Shader { asset, inputs, .. } => {
                    let program = self.mixer.program(asset);
                    is_whole |= program.is_some_and(|own| own.backdrop(inputs).is_some());
                }
                Fx::BackdropBlur(radius) => changes |= *radius > 0.0,
                Fx::Glass { .. } => changes = true,
                Fx::Shadow { blend, .. } => is_whole |= is_unknown(*blend),
                Fx::Blur(_) => {}
            }
        }
        if is_whole || changes {
            found.push((node, is_whole));
        }
        if is_whole {
            return;
        }
        let before = found.len();
        for child in &node.children {
            self.readers(child, found);
        }
        // A layer that is put together before it goes on the page is a page of
        // its own to those inside it, so it becomes a picture as a whole.
        if found.len() > before && is_put_together(node) {
            found.truncate(before);
            found.push((node, true));
        }
    }

    fn fill_reads(&mut self, fill: &Fill) -> bool {
        if is_unknown(fill.blend) {
            return true;
        }
        match &fill.kind {
            FillKind::Shader { asset, inputs, .. } => {
                let program = self.mixer.program(asset);
                program.is_some_and(|own| own.backdrop(inputs).is_some())
            }
            _ => false,
        }
    }

    /// Whether drawing got as far as it was meant to.
    pub(crate) fn has_halted(&self) -> bool {
        self.halt
            .as_ref()
            .is_some_and(|halt| halt.reached.is_some())
    }

    /// Stops drawing here when that was asked for. `extent` is how far the
    /// layer reaches in the space the canvas is in.
    pub(crate) fn halt_at(
        &mut self,
        canvas: &Canvas,
        node: &Node,
        is_whole: bool,
        extent: impl FnOnce(&mut Self) -> SkRect,
    ) {
        let is_here = self
            .halt
            .as_ref()
            .is_some_and(|halt| ptr::eq(halt.at, node) && halt.is_whole == is_whole);
        if is_here {
            let extent = extent(self);
            let (reach, _) = canvas.local_to_device_as_3x3().map_rect(extent);
            if let Some(halt) = &mut self.halt {
                halt.reached = Some(reach);
            }
        }
    }
}

/// Whether files have no word for a way to mix.
const fn is_unknown(blend: Blend) -> bool {
    matches!(blend, Blend::LinearBurn | Blend::LinearDodge)
}

/// Whether the colours of a fill let more through in one place than in another.
pub(crate) fn fades(fill: &Fill) -> bool {
    match &fill.kind {
        FillKind::Linear { stops, .. }
        | FillKind::Radial { stops, .. }
        | FillKind::Angular { stops, .. } => stops.iter().any(|stop| stop.color.a < 255),
        _ => false,
    }
}

/// Whether a layer and what is in it are drawn on a sheet of their own first.
fn is_put_together(node: &Node) -> bool {
    node.opacity < 1.0
        || node.blend != Blend::Normal
        || node.children.iter().any(|child| child.mask)
        || node.effects.iter().any(|effect| match effect {
            Fx::Blur(radius) => *radius > 0.0,
            Fx::Shader { .. } => true,
            _ => false,
        })
}

#[cfg(test)]
#[path = "behind_tests.rs"]
mod tests;
