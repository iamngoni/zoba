//
//  Zoba
//  coat.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Puts fills on shapes, one over the other, shaders and glass included.

use std::sync::Arc;

use skia_safe::{
    Canvas, ClipOp, ColorSpace, FilterMode, ImageFilter, Matrix, Paint, PictureRecorder, Point,
    Rect as SkRect, SamplingOptions, TileMode, canvas::SaveLayerRec, image::BitDepth,
    image_filters, images, runtime_effect::RuntimeShaderBuilder,
};
use zoba_doc::{Fill, FillKind, Fx};
use zoba_file::{Asset, Blend, Inputs};

use crate::{
    behind::fades,
    look::Look,
    num::sk_color,
    paint::{blend, missing},
    scene::Artist,
    shader::{Moment, Sheet, Wanted, measured},
    shape::Outline,
};

/// The longest side of a picture a shader is given of the layer it is on.
const LONGEST: f32 = 4096.0;

/// How a layer bends, blurs and lights what is behind it. Every side of the
/// rim is like a quarter of a tube: flat where it meets the middle, steep at
/// the edge.
const GLASS: &str = "
    uniform shader behind;
    uniform shader field;
    uniform float bend;
    uniform float rim;
    uniform float4 tint;
    float4 main(float2 at) {
        float4 edge = field.eval(at);
        float2 inward = float2(edge.g, -edge.b);
        float near = rim > 0.0 ? clamp(1.0 - edge.r / rim, 0.0, 1.0) : 0.0;
        float steep = 1.0 - sqrt(max(1.0 - near * near, 0.0));
        float2 shift = inward * steep * bend;
        float4 color = behind.eval(at + shift);
        // Glass bends blue a little more than red.
        color.r = behind.eval(at + shift * 0.94).r;
        color.b = behind.eval(at + shift * 1.06).b;
        color.rgb = mix(color.rgb, tint.rgb * color.a, tint.a);
        float side = dot(inward, normalize(float2(0.6, 0.8)));
        float glint = pow(abs(side), 3.0) * smoothstep(2.2, 0.4, edge.r) * step(0.01, rim);
        color.rgb += glint * 0.55 * color.a;
        return clamp(color, 0.0, 1.0);
    }";

/// Opacity and mixing that a layer passes on to the only thing it draws, which
/// saves drawing it on a sheet of its own first.
#[derive(Clone, Copy)]
pub(crate) struct Tone {
    pub alpha: f32,
    pub blend: Blend,
}

impl Tone {
    pub const PLAIN: Self = Self {
        alpha: 1.0,
        blend: Blend::Normal,
    };

    pub fn apply(self, paint: &mut Paint) {
        paint.set_alpha_f(paint.alpha_f() * self.alpha);
        if self.blend != Blend::Normal {
            blend(paint, self.blend);
        }
    }
}

/// What a design does that needs it drawn again without having changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stir {
    /// A shader moves with time.
    pub time: bool,
    /// A shader follows the pointer.
    pub pointer: bool,
    /// A picture or an icon was still being read, so it was left out.
    pub coming: bool,
}

/// One fill, ready to go on.
pub(crate) enum Coat {
    Paint(Paint),
    /// A shader or a fade, which paper can only show as a picture.
    Shader(Paint),
    /// It changes what is behind the shape.
    Behind {
        filter: ImageFilter,
        paint: Paint,
    },
}

/// The shape fills go on.
pub(crate) struct Ground<'a> {
    /// The box the fills are placed in. It starts at 0, 0 unless none of them
    /// is a shader.
    pub area: SkRect,
    /// How many pixels a unit takes.
    pub scale: f32,
    /// Where the pointer is.
    pub pointer: Option<Point>,
    pub tone: Tone,
    /// Its edge, for those who need to know.
    pub outline: &'a dyn Fn() -> Option<Outline>,
    /// Draws it in a paint.
    pub draw: &'a dyn Fn(&Canvas, &Paint),
}

impl Artist {
    /// Puts fills on a shape, the first at the bottom.
    pub(crate) fn coat(
        &mut self,
        canvas: &Canvas,
        fills: &[Fill],
        ground: &Ground<'_>,
        look: &Look<'_>,
    ) {
        for coat in self.coats(fills, ground, look) {
            match coat {
                Coat::Shader(paint) if self.is_on_paper => {
                    let area = (ground.outline)().map_or(ground.area, |shape| shape.bounds());
                    self.as_picture(canvas, area, &paint, &mut |_, canvas| {
                        (ground.draw)(canvas, &paint);
                    });
                }
                Coat::Paint(paint) | Coat::Shader(paint) => (ground.draw)(canvas, &paint),
                Coat::Behind { filter, paint } => {
                    if let Some(outline) = (ground.outline)() {
                        change_behind(canvas, &outline, &filter, &paint);
                    }
                }
            }
        }
    }

    /// Mixes fills without putting them on.
    pub(crate) fn coats(
        &mut self,
        fills: &[Fill],
        ground: &Ground<'_>,
        look: &Look<'_>,
    ) -> Vec<Coat> {
        let mut coats: Vec<Coat> = Vec::with_capacity(fills.len());
        for fill in fills {
            let mixed = match &fill.kind {
                FillKind::Shader {
                    asset,
                    inputs,
                    pictures,
                } if fill.opacity > 0.0 => {
                    self.shaded((asset, inputs, pictures), ground, look, &coats)
                }
                _ => self
                    .mixer
                    .paint(fill, ground.area, ground.scale, look)
                    .map(if fades(fill) {
                        Coat::Shader
                    } else {
                        Coat::Paint
                    }),
            };
            let Some(mut coat) = mixed else { continue };
            let (Coat::Paint(paint) | Coat::Shader(paint) | Coat::Behind { paint, .. }) = &mut coat;
            if matches!(fill.kind, FillKind::Shader { .. }) {
                paint.set_alpha_f(fill.opacity.min(1.0));
                blend(paint, fill.blend);
            }
            ground.tone.apply(paint);
            coats.push(coat);
        }
        coats
    }

    fn shaded(
        &mut self,
        (source, inputs, pictures): Source<'_>,
        ground: &Ground<'_>,
        look: &Look<'_>,
        under: &[Coat],
    ) -> Option<Coat> {
        let area = ground.area;
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        let Some(program) = self.mixer.program(source) else {
            paint.set_shader(missing(area));
            return Some(Coat::Paint(paint));
        };
        let moment = Moment {
            inputs,
            size: (area.width(), area.height()),
            pixel: 1.0 / ground.scale.max(0.001),
            time: look.time,
            pointer: ground.pointer.map(|at| (at.x - area.left, at.y - area.top)),
        };
        self.stir.time |= program.moves();
        self.stir.pointer |= program.follows();
        let builder = program.ready(&moment, |wanted| match wanted {
            Wanted::Object => recorded(area, ground.scale, |canvas| {
                for coat in under {
                    if let Coat::Paint(paint) | Coat::Shader(paint) = coat {
                        (ground.draw)(canvas, paint);
                    }
                }
            }),
            Wanted::Field => {
                let outline = (ground.outline)()?;
                let shader = self.fields.around(&outline, area)?;
                Some(sheet(shader, area))
            }
            Wanted::Asset(id) => self.mixer.sheet(pictures, id, look),
            Wanted::Backdrop | Wanted::Nothing => None,
        });
        if let Some(name) = program.backdrop(inputs) {
            let filter = image_filters::runtime_shader(&builder, name, self.seen())?;
            return Some(Coat::Behind { filter, paint });
        }
        paint.set_shader(builder.make_shader(&Matrix::translate((area.left, area.top)))?);
        paint.set_dither(true);
        Some(Coat::Shader(paint))
    }

    /// Adds a shader to what is done to a finished layer. `draw` draws the
    /// layer as it is without it, and `size` is the size of its box.
    pub(crate) fn finish(
        &mut self,
        (source, inputs, pictures): Source<'_>,
        look: &Look<'_>,
        finish: &Finish<'_>,
        before: Option<ImageFilter>,
        draw: &mut dyn FnMut(&mut Self, &Canvas),
    ) -> Option<ImageFilter> {
        let Some(program) = self.mixer.program(source) else {
            return before;
        };
        let extent = finish.extent;
        let moment = Moment {
            inputs,
            size: finish.size,
            pixel: 1.0 / finish.scale.max(0.001),
            time: look.time,
            pointer: finish.pointer.map(|at| (at.x, at.y)),
        };
        self.stir.time |= program.moves();
        self.stir.pointer |= program.follows();
        let builder = program.ready(&moment, |wanted| match wanted {
            Wanted::Field => {
                let shader = measured(extent, |canvas| draw(self, canvas))?;
                Some(Sheet {
                    shader,
                    size: finish.size,
                })
            }
            Wanted::Asset(id) => self.mixer.sheet(pictures, id, look),
            Wanted::Object | Wanted::Backdrop | Wanted::Nothing => None,
        });
        let filter = match program.object(inputs) {
            Some(name) => image_filters::runtime_shader(&builder, name, before)?,
            None => image_filters::shader(builder.make_shader(&Matrix::default())?, None)?,
        };
        image_filters::crop(extent, None, filter)
    }

    /// The change a shader makes to what is behind a layer, given a picture of
    /// the layer.
    pub(crate) fn over(
        &mut self,
        (source, inputs, pictures): Source<'_>,
        look: &Look<'_>,
        finish: &Finish<'_>,
        object: Option<&Sheet>,
    ) -> Option<ImageFilter> {
        let program = self.mixer.program(source)?;
        let moment = Moment {
            inputs,
            size: finish.size,
            pixel: 1.0 / finish.scale.max(0.001),
            time: look.time,
            pointer: finish.pointer.map(|at| (at.x, at.y)),
        };
        self.stir.time |= program.moves();
        self.stir.pointer |= program.follows();
        let builder = program.ready(&moment, |wanted| match wanted {
            Wanted::Object => object.map(|sheet| Sheet {
                shader: sheet.shader.clone(),
                size: finish.size,
            }),
            Wanted::Field => {
                let mut paint = Paint::default();
                paint.set_shader(object?.shader.clone());
                let shader = measured(finish.extent, |canvas| {
                    canvas.draw_rect(finish.extent, &paint);
                })?;
                Some(Sheet {
                    shader,
                    size: finish.size,
                })
            }
            Wanted::Asset(id) => self.mixer.sheet(pictures, id, look),
            Wanted::Backdrop | Wanted::Nothing => None,
        });
        image_filters::runtime_shader(&builder, program.backdrop(inputs)?, self.seen())
    }

    /// What is behind a layer, as far as it can see. Past the edge it sees the
    /// same again, mirrored.
    pub(crate) fn seen(&self) -> Option<ImageFilter> {
        image_filters::crop(self.room?, TileMode::Mirror, None)
    }

    /// The change glass makes to what is behind it.
    pub(crate) fn glass(&mut self, outline: &Outline, glass: &Fx) -> Option<ImageFilter> {
        let Fx::Glass {
            refraction,
            depth,
            blur,
            tint,
        } = glass
        else {
            return None;
        };
        let field = self.fields.around(outline, outline.bounds())?;
        let effect = match &self.glass {
            Some(effect) => effect.clone(),
            None => self
                .glass
                .insert(skia_safe::RuntimeEffect::make_for_shader(GLASS, None).ok()?)
                .clone(),
        };
        let mut builder = RuntimeShaderBuilder::new(effect);
        let tint = sk_color(*tint);
        builder.set_child("field", Some(field.into())).ok()?;
        builder.set_uniform_float("bend", &[*refraction]).ok()?;
        builder.set_uniform_float("rim", &[*depth]).ok()?;
        builder
            .set_uniform_float("tint", &[tint.r, tint.g, tint.b, tint.a])
            .ok()?;
        let mut seen = self.seen();
        if *blur > 0.0 {
            seen = image_filters::blur((*blur, *blur), None, seen, None);
        }
        image_filters::runtime_shader(&builder, "behind", seen)
    }
}

/// A shader, the values it is given, and the pictures those name.
pub(crate) type Source<'a> = (&'a Arc<Asset>, &'a Inputs, &'a [Arc<Asset>]);

/// The finished layer a shader goes over.
pub(crate) struct Finish<'a> {
    /// The size of its box.
    pub size: (f32, f32),
    /// How far it reaches, with its shadows.
    pub extent: &'a SkRect,
    pub scale: f32,
    pub pointer: Option<Point>,
}

fn sheet(shader: skia_safe::Shader, area: SkRect) -> Sheet {
    Sheet {
        shader,
        size: (area.width(), area.height()),
    }
}

/// Changes what has been drawn so far inside an outline.
pub(crate) fn change_behind(
    canvas: &Canvas,
    outline: &Outline,
    filter: &ImageFilter,
    paint: &Paint,
) {
    let bounds = outline.bounds();
    canvas.save();
    outline.clip(canvas, ClipOp::Intersect);
    let sheet = SaveLayerRec::default()
        .bounds(&bounds)
        .paint(paint)
        .backdrop(filter);
    canvas.save_layer(&sheet);
    canvas.restore();
    canvas.restore();
}

/// A picture of whatever is drawn, for a shader to read.
pub(crate) fn recorded(area: SkRect, scale: f32, draw: impl FnOnce(&Canvas)) -> Option<Sheet> {
    let scale = scale.min(LONGEST / area.width().max(area.height()).max(1.0));
    #[expect(clippy::cast_possible_truncation, reason = "from 1 to LONGEST")]
    let side = |length: f32| (length * scale).ceil().max(1.0) as i32;
    let size = (side(area.width()), side(area.height()));
    let mut recorder = PictureRecorder::new();
    let canvas = recorder.begin_recording(SkRect::from_iwh(size.0, size.1), false);
    canvas.scale((scale, scale));
    canvas.translate((-area.left, -area.top));
    draw(canvas);
    let picture = recorder.finish_recording_as_picture(None)?;
    let image = images::deferred_from_picture(
        picture,
        size,
        None,
        None,
        BitDepth::U8,
        ColorSpace::new_srgb(),
        None,
    )?;
    let mut place = Matrix::translate((area.left, area.top));
    place.pre_scale((1.0 / scale, 1.0 / scale), None);
    let shader = image.to_shader(
        (TileMode::Decal, TileMode::Decal),
        SamplingOptions::from(FilterMode::Linear),
        &place,
    )?;
    Some(sheet(shader, area))
}

#[cfg(test)]
#[path = "coat_tests.rs"]
mod tests;
