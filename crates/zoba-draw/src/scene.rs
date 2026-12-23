//
//  Zoba
//  scene.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Draws layers.

use std::sync::Arc;

use skia_safe::{
    BlendMode, Canvas, ClipOp, Matrix, Paint, PaintStyle, Path, PathEffect, PathOp, QuickReject,
    Rect as SkRect, canvas::SaveLayerRec, image_filters,
};
use zoba_doc::{Fill, FillKind, Fx, Icon, Node, Rect, Shape};
use zoba_file::{Blend, Color, Combine, Flip};
use zoba_layout::{NOTE_PADDING, note_words};

use crate::{
    border,
    fonts::Fonts,
    icons::{self, Icons, Sketch},
    look::Look,
    num::{from_sk, px, sk_color},
    paint::{Mixer, blend},
    picture::Pictures,
    shadow,
    shape::{Outline, Pixels, Shapes},
    text::{TextBox, TextCache, Typesetter},
};

/// The colour of the square that stands in for an icon nobody knows.
const UNKNOWN: Color = Color::rgb(0xD9, 0x6C, 0x5F);

/// What every thread that draws shares: fonts, text that has been set, and
/// pictures that have been read.
#[derive(Clone, Default)]
pub struct Stock {
    /// The typefaces.
    pub fonts: Fonts,
    /// Text that has been set.
    pub texts: TextCache,
    /// Pictures that have been read.
    pub pictures: Pictures,
}

/// Draws designs. Each thread needs its own, and they can share a [`Stock`].
pub struct Artist {
    pub(crate) setter: Typesetter,
    pub(crate) shapes: Shapes,
    pub(crate) mixer: Mixer,
    icons: Icons,
}

/// Opacity and mixing that a layer passes on to the only thing it draws, which
/// saves drawing it on a sheet of its own first.
#[derive(Clone, Copy)]
struct Tone {
    alpha: f32,
    blend: Blend,
}

impl Tone {
    const PLAIN: Self = Self {
        alpha: 1.0,
        blend: Blend::Normal,
    };

    fn apply(self, paint: &mut Paint) {
        paint.set_alpha_f(paint.alpha_f() * self.alpha);
        if self.blend != Blend::Normal {
            blend(paint, self.blend);
        }
    }
}

impl Artist {
    /// An artist that shares fonts, text and pictures with others.
    #[must_use]
    pub fn new(stock: &Stock) -> Self {
        Self {
            setter: Typesetter::new(stock.fonts.clone(), stock.texts.clone()),
            shapes: Shapes::default(),
            mixer: Mixer::new(stock.pictures.clone()),
            icons: Icons::default(),
        }
    }

    /// Draws a layer and everything in it. The canvas is in the space of its
    /// parent.
    pub fn draw(&mut self, canvas: &Canvas, node: &Node, look: &Look<'_>) {
        if node.opacity <= 0.0 {
            return;
        }
        let saved = canvas.save();
        canvas.concat(&stand(node));
        if !self.is_out_of_sight(canvas, node) {
            self.layer(canvas, node, look);
        }
        canvas.restore_to_count(saved);
    }

    /// How far a layer reaches when it is drawn, in the space of its parent.
    /// Shadows and whatever sticks out of it count.
    pub fn reach(&mut self, node: &Node) -> Rect {
        let (reach, _) = stand(node).map_rect(self.extent(node, true));
        from_sk(&reach)
    }

    /// Only worth asking where the answer is cheap.
    fn is_out_of_sight(&mut self, canvas: &Canvas, node: &Node) -> bool {
        let is_simple = node.clip || node.children.is_empty();
        is_simple && canvas.quick_reject(&self.extent(node, false))
    }

    /// How far a layer draws in its own space.
    fn extent(&mut self, node: &Node, with_children: bool) -> SkRect {
        let mut extent = SkRect::from_wh(px(node.rect.w), px(node.rect.h));
        match &node.shape {
            Shape::Text(words) => {
                let text = self.setter.set(words, Some(node.rect.w));
                let ink = text.ink(TextBox::new(words, node.rect.w, node.rect.h));
                extent = around(extent, ink);
            }
            Shape::Group { .. } | Shape::Script { .. } | Shape::Frame => {}
            _ => {
                if let Some(outline) = self.outline(node) {
                    extent = around(extent, outline.bounds());
                }
            }
        }
        if with_children && !node.clip {
            for child in &node.children {
                let (reach, _) = stand(child).map_rect(self.extent(child, true));
                extent = around(
                    extent,
                    reach.with_offset((px(node.origin.0), px(node.origin.1))),
                );
            }
        }
        let edge = node.borders.iter().map(|border| px(border.width.most()));
        let edge = edge.fold(0.0, f32::max);
        // A sharp corner of a border sticks out further than its sides.
        let mut extent = extent.with_outset((edge * 2.0, edge * 2.0));
        let still = extent;
        for effect in node.effects.iter() {
            extent = around(extent, shadow::spread(still, effect));
        }
        extent
    }

    fn layer(&mut self, canvas: &Canvas, node: &Node, look: &Look<'_>) {
        self.behind(canvas, node);
        let blur = node
            .effects
            .iter()
            .fold(None, |filter, effect| match effect {
                Fx::Blur(radius) if *radius > 0.0 => {
                    image_filters::blur((*radius, *radius), None, filter, None)
                }
                _ => filter,
            });
        let is_plain = node.opacity >= 1.0 && node.blend == Blend::Normal;
        if blur.is_none() && is_plain {
            return self.body(canvas, node, look, Tone::PLAIN);
        }
        if blur.is_none() && draws_once(node) {
            let tone = Tone {
                alpha: node.opacity,
                blend: node.blend,
            };
            return self.body(canvas, node, look, tone);
        }
        let mut paint = Paint::default();
        paint.set_alpha_f(node.opacity.min(1.0));
        paint.set_image_filter(blur);
        blend(&mut paint, node.blend);
        let extent = self.extent(node, true);
        canvas.save_layer(&SaveLayerRec::default().bounds(&extent).paint(&paint));
        self.body(canvas, node, look, Tone::PLAIN);
        canvas.restore();
    }

    /// What a layer does to the things behind it, before it is drawn itself.
    fn behind(&mut self, canvas: &Canvas, node: &Node) {
        for effect in node.effects.iter() {
            let Fx::BackdropBlur(radius) = effect else {
                continue;
            };
            let Some(outline) = self.outline(node).filter(|_| *radius > 0.0) else {
                continue;
            };
            let filter =
                image_filters::blur((*radius, *radius), skia_safe::TileMode::Mirror, None, None);
            let Some(filter) = filter else { continue };
            let mut paint = Paint::default();
            paint.set_alpha_f(node.opacity.min(1.0));
            canvas.save();
            outline.clip(canvas, ClipOp::Intersect);
            let bounds = outline.bounds();
            let sheet = SaveLayerRec::default()
                .bounds(&bounds)
                .paint(&paint)
                .backdrop(&filter);
            canvas.save_layer(&sheet);
            canvas.restore();
            canvas.restore();
        }
    }

    fn body(&mut self, canvas: &Canvas, node: &Node, look: &Look<'_>, tone: Tone) {
        let is_soft = matches!(&node.shape, Shape::Text(_) | Shape::Icon(_));
        let outline = if is_soft { None } else { self.outline(node) };
        let pixels = look.snap.then(|| Pixels::of(canvas)).flatten();
        let snapped = outline.map(|outline| outline.snapped(pixels));
        for effect in node.effects.iter() {
            if let Fx::Shadow { inner: false, .. } = effect {
                self.cast(canvas, node, look, effect, snapped.as_ref());
            }
        }
        self.paint(canvas, node, look, tone, snapped.as_ref(), pixels);
    }

    /// Draws the shadow a layer casts on what is behind it.
    fn cast(
        &mut self,
        canvas: &Canvas,
        node: &Node,
        look: &Look<'_>,
        effect: &Fx,
        outline: Option<&Outline>,
    ) {
        let cover = self.cover(node, look);
        if let Some(outline) = outline.filter(|_| cover != Cover::Uneven) {
            // Under something solid the shadow can't be seen. Under anything
            // else it would show through, so it is cut out.
            let outline = border::around(outline, &node.borders);
            shadow::outer(canvas, &outline, effect, cover == Cover::Clear);
            return;
        }
        let Some(paint) = shadow::of_a_sheet(effect) else {
            return;
        };
        let extent = self.extent(node, true);
        canvas.save_layer(&SaveLayerRec::default().bounds(&extent).paint(&paint));
        self.paint(canvas, node, look, Tone::PLAIN, outline, None);
        canvas.restore();
    }

    /// Draws a layer without its outer shadows.
    fn paint(
        &mut self,
        canvas: &Canvas,
        node: &Node,
        look: &Look<'_>,
        tone: Tone,
        outline: Option<&Outline>,
        pixels: Option<Pixels>,
    ) {
        let area = SkRect::from_wh(px(node.rect.w), px(node.rect.h));
        let scale = scale_of(canvas);
        if let Shape::Text(words) = &node.shape {
            let text = self.setter.set(words, Some(node.rect.w));
            let frame = TextBox::new(words, node.rect.w, node.rect.h);
            text.draw(canvas, words, frame, &mut |style| {
                self.paints(&style.fills, area, scale, look, tone)
            });
        } else if let Shape::Icon(icon) = &node.shape {
            self.icon(canvas, node, icon, look, tone);
        } else if let Some(outline) = outline {
            for paint in self.paints(&node.fills, area, scale, look, tone).iter() {
                outline.draw(canvas, paint);
            }
        }
        let shape = match (outline, &node.shape) {
            (Some(outline), _) => Some(outline.clone()),
            // Only worth working out when something follows it.
            (None, _) if node.borders.is_empty() && !has_inner_shadow(node) => None,
            (None, _) => self.outline(node),
        };
        for effect in node.effects.iter() {
            if let (Fx::Shadow { inner: true, .. }, Some(shape)) = (effect, &shape) {
                shadow::inner(canvas, shape, effect);
            }
        }
        self.content(canvas, node, look, outline);
        if let Some(shape) = &shape {
            for border in node.borders.iter() {
                let paints = self.paints(&border.fills, area, scale, look, Tone::PLAIN);
                border::draw(canvas, shape, border, &paints, pixels);
            }
        }
    }

    fn icon(&mut self, canvas: &Canvas, node: &Node, icon: &Icon, look: &Look<'_>, tone: Tone) {
        let (w, h) = (node.rect.w, node.rect.h);
        let area = SkRect::from_wh(px(w), px(h));
        let drawing = match self.icons.sketch(icon, self.setter.fonts()) {
            Sketch::Ready(drawing) => drawing,
            Sketch::Coming => return,
            Sketch::Unknown => {
                let (square, line) = icons::unknown(w, h);
                let mut pen = Paint::default();
                pen.set_anti_alias(true)
                    .set_color4f(sk_color(UNKNOWN), None)
                    .set_style(PaintStyle::Stroke)
                    .set_stroke_width(line)
                    .set_path_effect(PathEffect::dash(&[line * 2.0, line * 1.5], 0.0));
                tone.apply(&mut pen);
                canvas.draw_round_rect(square, line * 2.0, line * 2.0, &pen);
                return;
            }
        };
        let place = drawing.place(w, h);
        // The fill covers the layer's box, not the square the icon is in.
        let Some(back) = place.invert() else { return };
        let (area, _) = back.map_rect(area);
        canvas.save();
        canvas.concat(&place);
        let scale = scale_of(canvas);
        for paint in self.paints(&node.fills, area, scale, look, tone).iter() {
            if let Some(back) = &drawing.back {
                let mut faint = paint.clone();
                faint.set_alpha_f(faint.alpha_f() * icons::FAINT);
                canvas.draw_path(back, &faint);
            }
            canvas.draw_path(&drawing.front, paint);
        }
        canvas.restore();
    }

    /// What is inside a layer.
    fn content(
        &mut self,
        canvas: &Canvas,
        node: &Node,
        look: &Look<'_>,
        outline: Option<&Outline>,
    ) {
        match &node.shape {
            Shape::Note { text } => {
                let words = note_words(text);
                let w = node.rect.w - NOTE_PADDING * 2.0;
                let text = self.setter.set(&words, Some(w));
                let area = SkRect::from_wh(px(w), px(node.rect.h));
                canvas.save();
                canvas.translate((px(NOTE_PADDING), px(NOTE_PADDING)));
                text.draw(
                    canvas,
                    &words,
                    TextBox::new(&words, w, node.rect.h),
                    &mut |style| self.paints(&style.fills, area, 1.0, look, Tone::PLAIN),
                );
                canvas.restore();
            }
            Shape::Group { combine: Some(_) } => {}
            _ if node.children.is_empty() => {}
            _ => {
                canvas.save();
                if let Some(outline) = outline.filter(|_| node.clip) {
                    outline.clip(canvas, ClipOp::Intersect);
                }
                canvas.translate((px(node.origin.0), px(node.origin.1)));
                self.children(canvas, &node.children, look);
                canvas.restore();
            }
        }
    }

    /// Draws siblings. A mask hides what is outside it for those after it.
    fn children(&mut self, canvas: &Canvas, children: &[Node], look: &Look<'_>) {
        let mut masks = Vec::new();
        for child in children {
            if !child.mask {
                self.draw(canvas, child, look);
                continue;
            }
            // A solid mask cuts along its edge. Any other lets as much through
            // as it is solid.
            let edge = if self.cuts(child, look) {
                self.outline(child)
            } else {
                None
            };
            if let Some(edge) = edge {
                canvas.save();
                canvas.clip_path(&edge.path().with_transform(&stand(child)), None, true);
                masks.push(None);
            } else {
                canvas.save_layer(&SaveLayerRec::default());
                masks.push(Some(child));
            }
        }
        for mask in masks.into_iter().rev() {
            if let Some(mask) = mask {
                let mut keep = Paint::default();
                keep.set_blend_mode(BlendMode::DstIn);
                canvas.save_layer(&SaveLayerRec::default().paint(&keep));
                self.draw(canvas, mask, look);
                canvas.restore();
            }
            canvas.restore();
        }
    }

    fn cuts(&mut self, mask: &Node, look: &Look<'_>) -> bool {
        let is_whole = mask.opacity >= 1.0 && mask.effects.is_empty();
        let has_shape = !matches!(
            mask.shape,
            Shape::Group { combine: None } | Shape::Script { .. }
        );
        let is_bare = mask.fills.is_empty() && mask.children.is_empty();
        is_whole && has_shape && (is_bare || self.cover(mask, look) == Cover::Solid)
    }

    /// The outline of any layer.
    pub(crate) fn outline(&mut self, node: &Node) -> Option<Outline> {
        match &node.shape {
            Shape::Text(words) => {
                let text = self.setter.set(words, Some(node.rect.w));
                let frame = TextBox::new(words, node.rect.w, node.rect.h);
                Some(text.path(words, frame).into())
            }
            Shape::Icon(icon) => match self.icons.sketch(icon, self.setter.fonts()) {
                Sketch::Ready(drawing) => Some(drawing.outline(node.rect.w, node.rect.h)),
                Sketch::Coming | Sketch::Unknown => None,
            },
            Shape::Group { combine } => {
                let how = combine.unwrap_or(Combine::Union);
                combine.map(|_| self.joined(node, how).into())
            }
            _ => self.shapes.outline(node),
        }
    }

    /// The shapes of a group joined into one.
    fn joined(&mut self, node: &Node, how: Combine) -> Path {
        let op = match how {
            Combine::Union => PathOp::Union,
            Combine::Subtract => PathOp::Difference,
            Combine::Intersect => PathOp::Intersect,
            Combine::Exclude => PathOp::XOR,
        };
        let mut whole: Option<Path> = None;
        for child in &node.children {
            let part = match &child.shape {
                Shape::Group { combine: None } | Shape::Script { .. } => {
                    self.joined(child, Combine::Union)
                }
                _ => match self.outline(child) {
                    Some(outline) => outline.path(),
                    None => continue,
                },
            };
            let part = part.with_transform(&stand(child));
            whole = Some(match whole {
                None => part,
                // Skia gives up on some very tangled shapes. What there is so
                // far is better than nothing.
                Some(whole) => whole.op(&part, op).unwrap_or(whole),
            });
        }
        whole
            .unwrap_or_default()
            .with_offset((px(node.origin.0), px(node.origin.1)))
    }

    fn paints(
        &mut self,
        fills: &[Fill],
        area: SkRect,
        scale: f32,
        look: &Look<'_>,
        tone: Tone,
    ) -> Arc<[Paint]> {
        fills
            .iter()
            .filter_map(|fill| {
                let mut paint = self.mixer.paint(fill, area, scale, look)?;
                tone.apply(&mut paint);
                Some(paint)
            })
            .collect()
    }

    /// How well a layer's own paint hides what is behind it.
    fn cover(&mut self, node: &Node, look: &Look<'_>) -> Cover {
        let mut cover = Cover::Uneven;
        for fill in node.fills.iter() {
            let is_whole = fill.opacity >= 1.0 && fill.blend == Blend::Normal;
            let solid = match &fill.kind {
                FillKind::Solid(color) => color.a == 255,
                FillKind::Linear { stops, .. }
                | FillKind::Radial { stops, .. }
                | FillKind::Angular { stops, .. } => stops.iter().all(|stop| stop.color.a == 255),
                FillKind::Mesh { colors, .. } => colors.iter().all(|color| color.a == 255),
                FillKind::Image { .. } => {
                    if !self.mixer.fills_its_box(&fill.kind, look) {
                        continue;
                    }
                    true
                }
                FillKind::Shader { .. } | FillKind::Missing(_) => false,
            };
            if solid && is_whole {
                return Cover::Solid;
            }
            cover = Cover::Clear;
        }
        cover
    }
}

/// How well a layer hides what is behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cover {
    /// Completely.
    Solid,
    /// All of it a little, so it still has the shape of its outline.
    Clear,
    /// It has nothing but borders, or a picture with holes.
    Uneven,
}

/// Whether a layer is one coat of paint and nothing else.
fn draws_once(node: &Node) -> bool {
    let coats = match &node.shape {
        Shape::Text(words) => words
            .runs
            .iter()
            .map(|run| run.style.fills.len())
            .max()
            .unwrap_or(0),
        Shape::Note { .. } | Shape::Web { .. } | Shape::Missing(_) => return false,
        _ => node.fills.len(),
    };
    let has_blend = node.fills.iter().any(|fill| fill.blend != Blend::Normal);
    coats <= 1
        && !has_blend
        && node.borders.is_empty()
        && node.effects.is_empty()
        && (node.children.is_empty() || matches!(node.shape, Shape::Group { combine: Some(_) }))
}

fn has_inner_shadow(node: &Node) -> bool {
    node.effects
        .iter()
        .any(|effect| matches!(effect, Fx::Shadow { inner: true, .. }))
}

/// From a layer's own space to its parent's.
pub(crate) fn stand(node: &Node) -> Matrix {
    let mut matrix = Matrix::translate((px(node.rect.x), px(node.rect.y)));
    let middle = (px(node.rect.w / 2.0), px(node.rect.h / 2.0));
    if node.rotate != 0.0 {
        matrix.pre_rotate(px(node.rotate), skia_safe::Point::from(middle));
    }
    if let Some(flip) = node.flip {
        let by = match flip {
            Flip::X => (-1.0, 1.0),
            Flip::Y => (1.0, -1.0),
            Flip::Both => (-1.0, -1.0),
        };
        matrix.pre_scale(by, skia_safe::Point::from(middle));
    }
    matrix
}

/// How many pixels a unit takes.
fn scale_of(canvas: &Canvas) -> f32 {
    let matrix = canvas.local_to_device_as_3x3();
    matrix.map_radius(1.0).unwrap_or(1.0)
}

fn around(a: SkRect, b: SkRect) -> SkRect {
    SkRect::new(
        a.left.min(b.left),
        a.top.min(b.top),
        a.right.max(b.right),
        a.bottom.max(b.bottom),
    )
}

#[cfg(test)]
#[path = "scene_tests.rs"]
mod tests;
