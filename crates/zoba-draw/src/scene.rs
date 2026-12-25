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
    BlendMode, Canvas, ClipOp, Data, ImageFilter, Matrix, Paint, PaintStyle, Path, PathEffect,
    PathOp, Point, QuickReject, Rect as SkRect, RuntimeEffect, annotate, canvas::SaveLayerRec,
    image_filters,
};
use zoba_doc::{FillKind, Fx, Icon, Node, Rect, Shape, Words};
use zoba_file::{Asset, Blend, Combine, Flip};
use zoba_layout::{NOTE_PADDING, note_words};

use crate::{
    behind::{Backs, Halt},
    border,
    coat::{Coat, Finish, Ground, Stir, Tone, change_behind, recorded},
    fonts::Fonts,
    icons::{self, Icons, Sketch},
    lean::{self, is_ground},
    look::Look,
    num::{from_sk, learn_numbers, px, sk_color},
    paint::{Mixer, blend},
    picture::{Picture, Pictures},
    shader::Fields,
    shadow,
    shape::{Outline, Pixels, Shapes},
    stand_in,
    text::{SetText, TextBox, TextCache, Typesetter},
};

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
    pub(crate) icons: Icons,
    pub(crate) fields: Fields,
    pub(crate) glass: Option<RuntimeEffect>,
    pub(crate) stir: Stir,
    /// What is behind layers, for a canvas that can't be read back.
    pub(crate) backs: Backs,
    /// Where to stop drawing.
    pub(crate) halt: Option<Halt>,
    /// Whether the canvas is written to a file, so it can't be read back.
    pub(crate) is_on_paper: bool,
    /// How far layers that change what is behind them can see, in the space
    /// the canvas is in. Without it they see everything.
    pub(crate) room: Option<SkRect>,
}

impl Artist {
    /// An artist that shares fonts, text and pictures with others.
    #[must_use]
    pub fn new(stock: &Stock) -> Self {
        learn_numbers();
        Self {
            setter: Typesetter::new(stock.fonts.clone(), stock.texts.clone()),
            shapes: Shapes::default(),
            mixer: Mixer::new(stock.pictures.clone()),
            icons: Icons::default(),
            fields: Fields::default(),
            glass: None,
            stir: Stir::default(),
            backs: Backs::default(),
            halt: None,
            is_on_paper: false,
            room: None,
        }
    }

    /// The fonts it draws with.
    #[must_use]
    pub const fn fonts(&self) -> &Fonts {
        self.setter.fonts()
    }

    /// Whether a picture is there and is one. Any other shows as squares.
    pub fn can_show(&mut self, picture: &Asset, look: &Look<'_>) -> bool {
        let look = Look {
            wait: true,
            ..*look
        };
        matches!(self.mixer.picture(picture, &look), Picture::Ready(_))
    }

    /// Sets words, in lines at most this wide.
    pub fn set(&mut self, words: &Words, width: Option<f64>) -> Arc<SetText> {
        self.setter.set(words, width)
    }

    /// The outline of a layer in its own space, whatever it is.
    pub fn silhouette(&mut self, node: &Node) -> Option<Path> {
        self.outline(node).map(|outline| outline.path())
    }

    /// The shape of each of a layer's borders in its own space, in the order
    /// they are drawn in.
    pub fn borders(&mut self, node: &Node) -> Vec<Path> {
        let Some(outline) = self.outline(node).filter(|_| !node.borders.is_empty()) else {
            return Vec::new();
        };
        let borders = node.borders.iter();
        borders
            .filter_map(|border| border::shape(&outline, border, None))
            .collect()
    }

    /// Draws a layer and everything in it. The canvas is in the space of its
    /// parent.
    pub fn draw(&mut self, canvas: &Canvas, node: &Node, look: &Look<'_>) {
        self.stood(canvas, node, look, &stand(node));
    }

    /// The same on a canvas whose 0, 0 is where the layer is, whatever its
    /// place says. Far out on a page, numbers get too big to be exact.
    pub fn draw_in_place(&mut self, canvas: &Canvas, node: &Node, look: &Look<'_>) {
        self.stood(canvas, node, look, &stand_at(node, (0.0, 0.0)));
    }

    fn stood(&mut self, canvas: &Canvas, node: &Node, look: &Look<'_>, stand: &Matrix) {
        if node.opacity <= 0.0 || self.has_halted() {
            return;
        }
        let saved = canvas.save();
        canvas.concat(stand);
        if !self.is_out_of_sight(canvas, node) {
            let room = self.room;
            self.room = room.and_then(|room| Some(stand.invert()?.map_rect(room).0));
            self.layer(canvas, node, look);
            self.halt_at(canvas, node, true, |this| this.extent(node, true));
            self.room = room;
        }
        canvas.restore_to_count(saved);
    }

    /// What it has drawn since this was last asked that won't stay the same.
    pub fn stirred(&mut self) -> Stir {
        let mut stir = std::mem::take(&mut self.stir);
        stir.coming |= std::mem::take(&mut self.mixer.coming);
        stir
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
    pub(crate) fn extent(&mut self, node: &Node, with_children: bool) -> SkRect {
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
                    let own = if with_children {
                        outline.reach()
                    } else {
                        outline.bounds()
                    };
                    extent = around(extent, own);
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

    /// Draws a layer on a canvas in its own space.
    pub(crate) fn layer(&mut self, canvas: &Canvas, node: &Node, look: &Look<'_>) {
        let back = self.is_on_paper.then(|| self.backs.get(node)).flatten();
        if let Some(back) = back.cloned() {
            canvas.save();
            if back.is_whole {
                canvas.clip_rect(self.extent(node, true), None, true);
            } else if let Some(outline) = self.outline(node) {
                outline.clip(canvas, ClipOp::Intersect);
            }
            self.backs.draw(canvas, &back);
            canvas.restore();
            if back.is_whole {
                return;
            }
        } else {
            self.behind(canvas, node);
        }
        self.halt_at(canvas, node, false, |this| {
            let outline = this.outline(node);
            outline.map_or_default(|outline| outline.bounds())
        });
        if self.has_halted() {
            return;
        }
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
        let has_shader = node
            .effects
            .iter()
            .any(|effect| matches!(effect, Fx::Shader { .. }));
        if blur.is_none() && is_plain && !has_shader {
            return self.body(canvas, node, look, Tone::PLAIN);
        }
        if blur.is_none() && !has_shader && draws_once(node) {
            let tone = Tone {
                alpha: node.opacity,
                blend: node.blend,
            };
            return self.body(canvas, node, look, tone);
        }
        let mut paint = Paint::default();
        paint.set_alpha_f(node.opacity.min(1.0));
        blend(&mut paint, node.blend);
        let extent = self.extent(node, true);
        if self.is_on_paper && (has_shader || blur.is_some()) {
            return self.as_picture(canvas, extent, &paint, &mut |this, canvas| {
                this.layer(canvas, node, look);
            });
        }
        if has_shader {
            return self.finished(canvas, node, look, blur, &paint, &extent);
        }
        paint.set_image_filter(blur);
        canvas.save_layer(&SaveLayerRec::default().bounds(&extent).paint(&paint));
        self.body(canvas, node, look, Tone::PLAIN);
        canvas.restore();
    }

    /// Draws a layer with shaders over it.
    fn finished(
        &mut self,
        canvas: &Canvas,
        node: &Node,
        look: &Look<'_>,
        blur: Option<ImageFilter>,
        paint: &Paint,
        extent: &SkRect,
    ) {
        let finish = Finish {
            size: (px(node.rect.w), px(node.rect.h)),
            extent,
            scale: scale_of(canvas),
            pointer: pointer(canvas, look),
        };
        let mut filter = blur;
        for effect in node.effects.iter() {
            let Fx::Shader {
                asset,
                inputs,
                pictures,
            } = effect
            else {
                continue;
            };
            let source = (asset, &**inputs, &**pictures);
            let sees_behind = self
                .mixer
                .program(asset)
                .is_some_and(|program| program.backdrop(inputs).is_some());
            if !sees_behind {
                let before = filter.take();
                filter = self.finish(source, look, &finish, before, &mut |this, canvas| {
                    this.body(canvas, node, look, Tone::PLAIN);
                });
                continue;
            }
            // What is behind the layer can only be had straight away, so the
            // layer as it is so far becomes a picture.
            let mut sheet = Paint::default();
            sheet.set_image_filter(filter.take());
            let object = recorded(*extent, finish.scale, |canvas| {
                canvas.save_layer(&SaveLayerRec::default().paint(&sheet));
                self.body(canvas, node, look, Tone::PLAIN);
                canvas.restore();
            });
            let over = self.over(source, look, &finish, object.as_ref());
            if let Some(over) = over {
                change_behind(canvas, &Path::rect(*extent, None).into(), &over, paint);
            }
            return;
        }
        let mut paint = paint.clone();
        paint.set_image_filter(filter);
        canvas.save_layer(&SaveLayerRec::default().bounds(extent).paint(&paint));
        self.body(canvas, node, look, Tone::PLAIN);
        canvas.restore();
    }

    /// What a layer does to the things behind it, before it is drawn itself.
    fn behind(&mut self, canvas: &Canvas, node: &Node) {
        for effect in node.effects.iter() {
            let is_clear = match effect {
                Fx::BackdropBlur(radius) => *radius <= 0.0,
                Fx::Glass { .. } => false,
                _ => continue,
            };
            let Some(outline) = self.outline(node).filter(|_| !is_clear) else {
                continue;
            };
            let filter = match effect {
                Fx::BackdropBlur(radius) => {
                    image_filters::blur((*radius, *radius), None, self.seen(), None)
                }
                glass => self.glass(&outline, glass),
            };
            if let Some(filter) = filter {
                let mut paint = Paint::default();
                paint.set_alpha_f(node.opacity.min(1.0));
                if node.opacity >= 1.0 {
                    // It takes the place of what was there, which would show
                    // through wherever that can be seen through.
                    paint.set_blend_mode(BlendMode::Src);
                }
                change_behind(canvas, &outline, &filter, &paint);
            }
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
        self.as_picture(canvas, extent, &paint, &mut |this, canvas| {
            canvas.save_layer(&SaveLayerRec::default().bounds(&extent).paint(&paint));
            this.paint(canvas, node, look, Tone::PLAIN, outline, None);
            canvas.restore();
        });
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
        let pointer = pointer(canvas, look);
        if let Shape::Text(words) = &node.shape {
            self.text(canvas, node, words, look, tone);
        } else if let Shape::Icon(icon) = &node.shape {
            self.icon(canvas, node, icon, look, tone);
        } else if let Some(outline) = outline {
            let ground = Ground {
                area,
                scale,
                pointer,
                tone,
                outline: &|| Some(outline.clone()),
                draw: &|canvas, paint| outline.draw(canvas, paint),
            };
            self.coat(canvas, &node.fills, &ground, look);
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
        // Children lie over the border, unless the layer clips them: then it
        // frames them.
        let is_framed = node.clip || !matches!(node.shape, Shape::Frame | Shape::Group { .. });
        if is_framed {
            self.content(canvas, node, look, outline);
        }
        if let Some(shape) = shape.as_ref().filter(|_| !self.has_halted()) {
            for border in node.borders.iter() {
                let ground = Ground {
                    area,
                    scale,
                    pointer,
                    tone: Tone::PLAIN,
                    outline: &|| border::shape(shape, border, pixels).map(Outline::from),
                    draw: &|canvas, paint| {
                        border::draw(canvas, shape, border, std::slice::from_ref(paint), pixels);
                    },
                };
                self.coat(canvas, &border.fills, &ground, look);
            }
        }
        if !is_framed {
            self.content(canvas, node, look, outline);
        }
    }

    fn text(&mut self, canvas: &Canvas, node: &Node, words: &Words, look: &Look<'_>, tone: Tone) {
        let area = SkRect::from_wh(px(node.rect.w), px(node.rect.h));
        let (scale, pointer) = (scale_of(canvas), pointer(canvas, look));
        let text = self.setter.set(words, Some(node.rect.w));
        let frame = TextBox::new(words, node.rect.w, node.rect.h);
        let outline = || Some(Outline::from(text.path(words, frame)));
        let mut behind = Vec::new();
        text.draw(canvas, words, frame, &mut |style| {
            // The same words in one paint, and no others.
            let draw = |canvas: &Canvas, paint: &Paint| {
                text.draw(canvas, words, frame, &mut |own| {
                    let is_own = std::ptr::eq(own, style);
                    is_own.then(|| paint.clone()).into_iter().collect()
                });
            };
            let ground = Ground {
                area,
                scale,
                pointer,
                tone,
                outline: &outline,
                draw: &draw,
            };
            let coats = self.coats(&style.fills, &ground, look).into_iter();
            coats
                .filter_map(|coat| match coat {
                    Coat::Paint(paint) | Coat::Shader(paint) => Some(paint),
                    Coat::Behind { filter, paint } => {
                        behind.push((filter, paint));
                        None
                    }
                })
                .collect()
        });
        for (filter, paint) in behind {
            if let Some(outline) = outline() {
                change_behind(canvas, &outline, &filter, &paint);
            }
        }
        // Only a PDF does anything with these.
        for (place, to) in text.links(words, frame) {
            annotate::rect_with_url(canvas, place, &Data::new_copy(&escaped(to)));
        }
    }

    fn icon(&mut self, canvas: &Canvas, node: &Node, icon: &Icon, look: &Look<'_>, tone: Tone) {
        let (w, h) = (node.rect.w, node.rect.h);
        let area = SkRect::from_wh(px(w), px(h));
        let drawing = match self.icons.sketch(icon, self.setter.fonts()) {
            Sketch::Ready(drawing) => drawing,
            Sketch::Coming => {
                self.stir.coming = true;
                return;
            }
            Sketch::Unknown => {
                let (square, line) = icons::unknown(w, h);
                let mut pen = Paint::default();
                pen.set_anti_alias(true)
                    .set_color4f(sk_color(stand_in::EDGE), None)
                    .set_style(PaintStyle::Stroke)
                    .set_stroke_width(line)
                    .set_path_effect(PathEffect::dash(&[line * 2.0, line * 1.5], 0.0));
                tone.apply(&mut pen);
                canvas.draw_round_rect(square, line * 2.0, line * 2.0, &pen);
                return;
            }
        };
        let place = drawing.place(w, h);
        let outline = || Some(drawing.outline(w, h));
        let ground = Ground {
            area,
            scale: scale_of(canvas),
            pointer: pointer(canvas, look),
            tone,
            outline: &outline,
            draw: &|canvas, paint| {
                // The fill covers the layer's box, not the square the icon is
                // in, so it goes the other way.
                let Some(back) = place.invert() else { return };
                let mut paint = paint.clone();
                if let Some(shader) = paint.shader() {
                    paint.set_shader(shader.with_local_matrix(&back));
                }
                canvas.save();
                canvas.concat(&place);
                if let Some(back) = &drawing.back {
                    let mut faint = paint.clone();
                    faint.set_alpha_f(faint.alpha_f() * icons::FAINT);
                    canvas.draw_path(back, &faint);
                }
                canvas.draw_path(&drawing.front, &paint);
                canvas.restore();
            },
        };
        self.coat(canvas, &node.fills, &ground, look);
    }

    /// What is inside a layer.
    pub(crate) fn content(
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
                    &mut |style| {
                        let fills = style.fills.iter();
                        let mix = |fill| self.mixer.paint(fill, area, 1.0, look);
                        fills.filter_map(mix).collect()
                    },
                );
                canvas.restore();
            }
            Shape::Web { url, .. } => {
                if let Some(outline) = outline {
                    self.web(canvas, node, url, look, outline);
                }
            }
            Shape::Missing(why) => {
                if let Some(outline) = outline {
                    self.absent(canvas, node, why, outline);
                }
            }
            Shape::Group { combine: Some(_) } => {}
            _ if node.children.is_empty() => {}
            _ => {
                canvas.save();
                if let Some(outline) = outline.filter(|_| node.clip) {
                    outline.clip(canvas, ClipOp::Intersect);
                }
                canvas.translate((px(node.origin.0), px(node.origin.1)));
                let room = self.room;
                self.children(canvas, node, look);
                self.room = room;
                canvas.restore();
            }
        }
    }

    /// Draws what is in a layer. A mask hides what is outside it for those
    /// after it.
    fn children(&mut self, canvas: &Canvas, node: &Node, look: &Look<'_>) {
        let start = (px(node.origin.0), px(node.origin.1));
        let around = self.room.map(|room| room.with_offset((-start.0, -start.1)));
        let own = SkRect::from_wh(px(node.rect.w), px(node.rect.h));
        let own = own.with_offset((-start.0, -start.1));
        let own = around.map_or(own, |around| lean::shared(own, around));
        let mut masks = Vec::new();
        for child in &node.children {
            // What is on a screen sees the screen, and not what the screen
            // happens to be next to.
            self.room = if is_ground(node, child) {
                Some(own)
            } else {
                around
            };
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
                // What was drawn before a halt still has its masks.
                let halt = self.halt.take();
                // Not every reader knows a fade in a mask: macOS 15 on Intel shows
                // nothing at all there. A picture in one is fine, and what it
                // masks stays sharp.
                let (reach, _) = stand(mask).map_rect(self.extent(mask, true));
                self.as_picture(canvas, reach, &Paint::default(), &mut |artist, canvas| {
                    artist.draw(canvas, mask, look);
                });
                self.halt = halt;
                canvas.restore();
            }
            canvas.restore();
        }
    }

    /// Whether a mask cuts along its edge. Any other lets as much through as
    /// it is solid, with its borders.
    pub fn cuts(&mut self, mask: &Node, look: &Look<'_>) -> bool {
        let has_borders = mask.borders.iter().any(|border| !border.fills.is_empty());
        let is_whole = mask.opacity >= 1.0 && mask.effects.is_empty() && !has_borders;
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

    /// How well a layer's own paint hides what is behind it.
    pub fn cover(&mut self, node: &Node, look: &Look<'_>) -> Cover {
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
pub enum Cover {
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
    stand_at(node, (px(node.rect.x), px(node.rect.y)))
}

/// The same for a layer that is somewhere else.
fn stand_at(node: &Node, place: (f32, f32)) -> Matrix {
    let mut matrix = Matrix::translate(place);
    let middle = (px(node.rect.w / 2.0), px(node.rect.h / 2.0));
    if node.rotate != 0.0 {
        matrix.pre_rotate(px(node.rotate), skia_safe::Point::from(middle));
    }
    if let Some(flip) = node.flip {
        let by = match flip {
            Flip::X => (-1.0, 1.0),
            Flip::Y => (1.0, -1.0),
            Flip::Both => (-1.0, -1.0),
            Flip::None => (1.0, 1.0),
        };
        matrix.pre_scale(by, skia_safe::Point::from(middle));
    }
    matrix
}

/// How many pixels a unit takes.
pub(crate) fn scale_of(canvas: &Canvas) -> f32 {
    let matrix = canvas.local_to_device_as_3x3();
    matrix.map_radius(1.0).unwrap_or(1.0)
}

/// An address in the letters a PDF allows, ended the way C ends words.
fn escaped(address: &str) -> Vec<u8> {
    let mut all = Vec::with_capacity(address.len() + 1);
    for byte in address.bytes() {
        if byte.is_ascii_graphic() {
            all.push(byte);
        } else {
            all.extend(format!("%{byte:02X}").into_bytes());
        }
    }
    all.push(0);
    all
}

/// Where the pointer is in the space the canvas is in now.
fn pointer(canvas: &Canvas, look: &Look<'_>) -> Option<Point> {
    let (x, y) = look.pointer?;
    let back = canvas.local_to_device_as_3x3().invert()?;
    Some(back.map_point((x, y)))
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
