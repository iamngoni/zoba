//
//  Zoba
//  paint.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns fills into Skia paints.

use std::{collections::HashMap, rc::Rc, sync::Arc};

use skia_safe::{
    BlendMode, Blender, Color4f, ColorSpace, CubicResampler, FilterMode, IRect, Image, Matrix,
    MipmapMode, Paint, PictureRecorder, Point, Rect as SkRect, RoundOut, RuntimeEffect,
    SamplingOptions, Shader, TileMode,
    gradient::{Colors, Gradient, Interpolation, interpolation, shaders},
    image::RequiredProperties,
};
use zoba_doc::{Fill, FillKind, GradientStop};
use zoba_file::{Asset, AssetData, AssetId, Blend, Fit};

use crate::{
    look::Look,
    mesh::Meshes,
    num::sk_color,
    picture::{Picture, Pictures},
    shader::{Program, Sheet},
};

/// Mixes fills, and keeps what took long to make.
pub(crate) struct Mixer {
    pictures: Pictures,
    meshes: Meshes,
    /// Shaders that have been read. One that can't run is `None`.
    programs: HashMap<AssetId, Option<Rc<Program>>>,
    /// Whether it had to do without a picture that is still being read.
    pub coming: bool,
}

impl Mixer {
    pub fn new(pictures: Pictures) -> Self {
        Self {
            pictures,
            meshes: Meshes::default(),
            programs: HashMap::new(),
            coming: false,
        }
    }

    /// A picture, when it has been read.
    pub fn picture(&mut self, asset: &Asset, look: &Look<'_>) -> Picture {
        let picture = self.pictures.get(asset, look.folder, look.wait);
        self.coming |= matches!(picture, Picture::Coming);
        picture
    }

    /// A shader that is ready to run, or `None` when something is wrong with
    /// it.
    pub fn program(&mut self, source: &Asset) -> Option<Rc<Program>> {
        if let Some(program) = self.programs.get(&source.id) {
            return program.clone();
        }
        let program = match &source.data {
            AssetData::Text(text) => Program::new(text).ok().map(Rc::new),
            AssetData::Bytes(_) | AssetData::File(_) | AssetData::Stored(_) => None,
        };
        self.programs.insert(source.id.clone(), program.clone());
        program
    }

    /// A picture for a shader to read, in its own pixels.
    pub fn sheet(&mut self, pictures: &[Arc<Asset>], id: &str, look: &Look<'_>) -> Option<Sheet> {
        let asset = pictures.iter().find(|asset| asset.id.as_str() == id)?;
        let Picture::Ready(image) = self.picture(asset, look) else {
            return None;
        };
        let shader = image.to_shader(
            (TileMode::Clamp, TileMode::Clamp),
            SamplingOptions::new(FilterMode::Linear, MipmapMode::Linear),
            None,
        )?;
        #[expect(clippy::cast_precision_loss, reason = "pictures are far smaller")]
        let size = (image.width() as f32, image.height() as f32);
        Some(Sheet { shader, size })
    }

    /// The paint for a fill that covers `area`. `scale` is how many pixels a
    /// unit takes. `None` when there is nothing to see.
    pub fn paint(
        &mut self,
        fill: &Fill,
        area: SkRect,
        scale: f32,
        look: &Look<'_>,
    ) -> Option<Paint> {
        if fill.opacity <= 0.0 {
            return None;
        }
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        match self.kind(&fill.kind, area, scale, look)? {
            Mix::Color(color) => {
                paint.set_color4f(color, None);
            }
            Mix::Shader(shader) => {
                paint.set_shader(shader).set_dither(true);
            }
        }
        paint.set_alpha_f(paint.alpha_f() * fill.opacity.min(1.0));
        blend(&mut paint, fill.blend);
        Some(paint)
    }

    /// Whether a picture reaches every corner of its box and has no holes.
    pub fn fills_its_box(&self, kind: &FillKind, look: &Look<'_>) -> bool {
        let FillKind::Image { asset, fit, .. } = kind else {
            return false;
        };
        *fit != Fit::Contain
            && match self.pictures.get(asset, look.folder, look.wait) {
                Picture::Ready(image) => image.is_opaque(),
                Picture::Coming | Picture::Broken => true,
            }
    }

    fn kind(&mut self, kind: &FillKind, area: SkRect, scale: f32, look: &Look<'_>) -> Option<Mix> {
        let at = |[x, y]: [f32; 2]| {
            Point::new(area.left + x * area.width(), area.top + y * area.height())
        };
        match kind {
            FillKind::Solid(color) => (color.a > 0).then(|| Mix::Color(sk_color(*color))),
            FillKind::Linear {
                from,
                to,
                stretch,
                stops,
            } => {
                let (ends, matrix) = if *stretch {
                    let ends = [*from, *to].map(|[x, y]| Point::new(x, y));
                    (ends, Some(over(area)))
                } else {
                    ([at(*from), at(*to)], None)
                };
                // As in CSS, a line without length shows its last colour.
                blended(stops, ends[0] != ends[1], |stops| {
                    shaders::linear_gradient((ends[0], ends[1]), stops, matrix.as_ref())
                })
            }
            FillKind::Radial {
                at: middle,
                size,
                angle,
                stretch,
                stops,
            } => {
                let (mut matrix, w, h) = around(*middle, *stretch, area);
                let (x, y) = (size[0] * w / 2.0, size[1] * h / 2.0);
                matrix.pre_rotate(*angle, None).pre_scale((x, y), None);
                blended(stops, x > 0.0 && y > 0.0, |stops| {
                    shaders::radial_gradient(((0.0, 0.0), 1.0), stops, &matrix)
                })
            }
            FillKind::Angular {
                at: middle,
                size,
                angle,
                stretch,
                stops,
            } => {
                let (mut matrix, w, h) = around(*middle, *stretch, area);
                let (x, y) = size.map_or((1.0, 1.0), |[x, y]| (x * w, y * h));
                matrix.pre_rotate(*angle, None).pre_scale((x, y), None);
                // Skia starts at the right. Designers start at the top.
                matrix.pre_rotate(-90.0, None);
                blended(stops, x > 0.0 && y > 0.0, |stops| {
                    shaders::sweep_gradient((0.0, 0.0), (0.0, 360.0), stops, &matrix)
                })
            }
            FillKind::Mesh {
                columns,
                rows,
                colors,
                points,
            } => {
                let image = self.meshes.image(*columns, *rows, colors, points, area)?;
                let to = Matrix::rect_2_rect(SkRect::from(image.bounds()), area, None)?;
                image
                    .to_shader(
                        (TileMode::Clamp, TileMode::Clamp),
                        SamplingOptions::from(CubicResampler::mitchell()),
                        &to,
                    )
                    .map(Mix::Shader)
            }
            FillKind::Image { asset, fit, crop } => {
                let own = natural(asset);
                if *fit == Fit::Tile
                    && let Some(image) = self.pictures.tile(asset, look.folder, scale)
                {
                    return fitted(&image, own, *fit, *crop, area, scale).map(Mix::Shader);
                }
                match self.picture(asset, look) {
                    Picture::Ready(image) => {
                        fitted(&image, own, *fit, *crop, area, scale).map(Mix::Shader)
                    }
                    Picture::Coming => None,
                    Picture::Broken => Some(Mix::Shader(missing(area))),
                }
            }
            FillKind::Shader { .. } | FillKind::Missing(_) => Some(Mix::Shader(missing(area))),
        }
    }
}

enum Mix {
    Color(Color4f),
    Shader(Shader),
}

/// A gradient through some stops. When there is no room for one, only its last
/// colour is left.
fn blended(
    stops: &[GradientStop],
    has_room: bool,
    make: impl FnOnce(&Gradient<'_>) -> Option<Shader>,
) -> Option<Mix> {
    let mut stops = stops.to_vec();
    stops.sort_by(|a, b| a.at.total_cmp(&b.at));
    let last = stops.last()?;
    if stops.len() == 1 || !has_room {
        return Some(Mix::Color(sk_color(last.color)));
    }
    let colors: Vec<_> = stops.iter().map(|stop| sk_color(stop.color)).collect();
    let places: Vec<_> = stops.iter().map(|stop| stop.at.clamp(0.0, 1.0)).collect();
    // As in CSS, a colour that fades to nothing doesn't go grey on the way.
    let smooth = Interpolation {
        in_premul: interpolation::InPremul::Yes,
        ..Interpolation::default()
    };
    let colors = Colors::new(
        &colors,
        Some(&places),
        TileMode::Clamp,
        ColorSpace::new_srgb(),
    );
    make(&Gradient::new(colors, smooth)).map(Mix::Shader)
}

/// Where a picture goes in a box.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Placed {
    /// The part of the picture that is used, in its own pixels.
    pub part: SkRect,
    /// How many units a pixel takes, across and down.
    scale: (f32, f32),
    area: SkRect,
    /// Whether it starts at the top left and is repeated.
    is_tile: bool,
}

impl Placed {
    /// From the pixels of the picture to the box.
    pub fn way(&self) -> Matrix {
        let (part, area, (x, y)) = (self.part, self.area, self.scale);
        let (left, top) = if self.is_tile {
            (area.left, area.top)
        } else {
            (
                area.left + (area.width() - part.width() * x) / 2.0,
                area.top + (area.height() - part.height() * y) / 2.0,
            )
        };
        Matrix::scale_translate((x, y), (left - part.left * x, top - part.top * y))
    }

    /// How large the part is in the box.
    pub fn size(&self) -> (f32, f32) {
        let (part, (x, y)) = (self.part, self.scale);
        (part.width() * x, part.height() * y)
    }
}

/// How large a picture is by itself, in units, when it says so. One that is
/// drawn from an SVG has far more pixels than that.
pub(crate) fn natural(asset: &Asset) -> Option<(f32, f32)> {
    #[expect(clippy::cast_precision_loss, reason = "pictures are far smaller")]
    let units = |(w, h): (u32, u32)| (w as f32, h as f32);
    asset.natural().filter(|(w, h)| *w > 0 && *h > 0).map(units)
}

/// Where a picture of some pixels goes in a box. `own` is how large it is by
/// itself, when that is something else.
pub(crate) fn placed(
    (w, h): (f32, f32),
    own: Option<(f32, f32)>,
    fit: Fit,
    crop: [f32; 4],
    area: SkRect,
) -> Option<Placed> {
    let part = SkRect::new(crop[0] * w, crop[1] * h, crop[2] * w, crop[3] * h);
    if part.is_empty() || area.is_empty() {
        return None;
    }
    let (across, down) = (area.width() / part.width(), area.height() / part.height());
    let scale = match fit {
        Fit::Cover => (across.max(down), across.max(down)),
        Fit::Contain => (across.min(down), across.min(down)),
        Fit::Stretch => (across, down),
        Fit::Tile => own.map_or((1.0, 1.0), |own| (own.0 / w, own.1 / h)),
    };
    Some(Placed {
        part,
        scale,
        area,
        is_tile: fit == Fit::Tile,
    })
}

/// A picture placed in a box.
fn fitted(
    image: &Image,
    own: Option<(f32, f32)>,
    fit: Fit,
    crop: [f32; 4],
    area: SkRect,
    scale: f32,
) -> Option<Shader> {
    #[expect(clippy::cast_precision_loss, reason = "pictures are far smaller")]
    let (w, h) = (image.width() as f32, image.height() as f32);
    let mut placed = placed((w, h), own, fit, crop, area)?;
    // Only the part is left when what is around it could show.
    let is_part = placed.part.width() < w || placed.part.height() < h;
    let image = match fit {
        Fit::Contain | Fit::Tile if is_part => {
            let part: IRect = placed.part.round_out();
            placed.part = SkRect::from_isize(part.size());
            image.make_subset(None, part, RequiredProperties::default())?
        }
        _ => image.clone(),
    };
    let tile = match fit {
        Fit::Cover | Fit::Stretch => TileMode::Clamp,
        Fit::Contain => TileMode::Decal,
        Fit::Tile => TileMode::Repeat,
    };
    let to = placed.way();
    // The same choices browsers make: smooth when it grows, and from a smaller
    // copy when it shrinks a lot.
    let sampling = if placed.scale.0.max(placed.scale.1) * scale > 1.0 {
        SamplingOptions::from(CubicResampler::mitchell())
    } else {
        SamplingOptions::new(FilterMode::Linear, MipmapMode::Nearest)
    };
    image.to_shader((tile, tile), sampling, &to)
}

/// From a square to the layer. A line has no height to stretch over.
pub(crate) fn over(area: SkRect) -> Matrix {
    let mut matrix = Matrix::translate((area.left, area.top));
    matrix.pre_scale((area.width().max(1e-3), area.height().max(1e-3)), None);
    matrix
}

/// Where a gradient that goes round `middle` is worked out, and how wide and
/// tall the layer is there.
pub(crate) fn around([x, y]: [f32; 2], stretch: bool, area: SkRect) -> (Matrix, f32, f32) {
    let mut matrix = over(area);
    matrix.pre_translate((x, y));
    if stretch {
        return (matrix, 1.0, 1.0);
    }
    let middle = matrix.map_origin();
    (Matrix::translate(middle), area.width(), area.height())
}

/// What stands in for something that isn't there: a quiet checkerboard.
pub(crate) fn missing(area: SkRect) -> Shader {
    const SIDE: f32 = 8.0;
    let tile = SkRect::from_wh(SIDE * 2.0, SIDE * 2.0);
    let mut recorder = PictureRecorder::new();
    let canvas = recorder.begin_recording(tile, false);
    canvas.clear(Color4f::new(0.96, 0.96, 0.95, 1.0));
    let mut dark = Paint::default();
    dark.set_color4f(Color4f::new(0.87, 0.87, 0.85, 1.0), None);
    canvas.draw_rect(SkRect::from_wh(SIDE, SIDE), &dark);
    canvas.draw_rect(SkRect::from_xywh(SIDE, SIDE, SIDE, SIDE), &dark);
    let at = Matrix::translate((area.left, area.top));
    recorder.finish_recording_as_picture(None).map_or_else(
        || skia_safe::shaders::color(skia_safe::Color::LIGHT_GRAY),
        |picture| {
            picture.to_shader(
                (TileMode::Repeat, TileMode::Repeat),
                FilterMode::Nearest,
                &at,
                &tile,
            )
        },
    )
}

/// Makes a paint mix with what is under it.
pub(crate) fn blend(paint: &mut Paint, blend: Blend) {
    let mode = match blend {
        Blend::Normal => BlendMode::SrcOver,
        Blend::Darken => BlendMode::Darken,
        Blend::Multiply => BlendMode::Multiply,
        Blend::LinearBurn => {
            paint.set_blender(linear_burn());
            return;
        }
        Blend::ColorBurn => BlendMode::ColorBurn,
        Blend::Lighten => BlendMode::Lighten,
        Blend::Screen => BlendMode::Screen,
        Blend::LinearDodge => BlendMode::Plus,
        Blend::ColorDodge => BlendMode::ColorDodge,
        Blend::Overlay => BlendMode::Overlay,
        Blend::SoftLight => BlendMode::SoftLight,
        Blend::HardLight => BlendMode::HardLight,
        Blend::Difference => BlendMode::Difference,
        Blend::Exclusion => BlendMode::Exclusion,
        Blend::Hue => BlendMode::Hue,
        Blend::Saturation => BlendMode::Saturation,
        Blend::Color => BlendMode::Color,
        Blend::Luminosity => BlendMode::Luminosity,
    };
    paint.set_blend_mode(mode);
}

/// The one blend mode Skia lacks: both colours added, less one.
fn linear_burn() -> Option<Blender> {
    const BURN: &str = "
        half4 main(half4 top, half4 under) {
            half3 both = top.rgb * under.a + under.rgb * top.a - top.a * under.a;
            half3 alone = top.rgb * (1 - under.a) + under.rgb * (1 - top.a);
            return half4(alone + max(both, half3(0)), top.a + under.a * (1 - top.a));
        }";
    RuntimeEffect::make_for_blender(BURN, None)
        .ok()?
        .make_blender(skia_safe::Data::new_empty(), None)
}

#[cfg(test)]
#[path = "paint_tests.rs"]
mod tests;
