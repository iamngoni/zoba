//
//  Zoba
//  effects.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Reads the filters of an SVG as shadows and blurs.
//!
//! A filter is a row of small steps. Shadows are written as one step, or as
//! the row of steps that Figma writes for each of its effects.

use std::sync::Arc;

use resvg::{
    tiny_skia::Transform,
    usvg::{
        BlendMode, Color, Opacity,
        filter::{
            ColorInterpolation, ColorMatrixKind, CompositeOperator, Filter, Input, Kind,
            MorphologyOperator, Primitive, TransferFunction,
        },
    },
};
use serde_json::{Value as Json, json};

use super::{
    number,
    paint::{blend, hex},
    shape::even,
};

/// A shadow that is still being put together.
#[derive(Default)]
struct Shadow {
    x: f32,
    y: f32,
    blur: f32,
    spread: f32,
    inner: bool,
    color: Option<String>,
}

/// What filters do.
pub(super) enum Look {
    /// Shadows and blurs, the lowest first.
    Effects(Vec<Json>),
    /// A blurred copy behind it.
    Glow(Json),
}

/// None when a filter does something that no layer can.
pub(super) fn look(filters: &[Arc<Filter>], to: Transform) -> Option<Look> {
    let scale = even(to)?;
    if let [filter] = filters
        && let Some(by) = glow(filter.primitives())
    {
        return Some(Look::Glow(blur(by * scale)));
    }
    let mut all = Vec::new();
    for filter in filters {
        read(filter.primitives(), scale, &mut all)?;
    }
    // A shadow falls the way its layer is turned.
    let is_level = to.sx > 0.0 && to.ky.abs() < 0.001 * scale;
    let fits = |effect: &Json| is_level || effect["effect"] == "blur";
    all.iter().all(fits).then_some(Look::Effects(all))
}

fn blur(by: f32) -> Json {
    json!({"effect": "blur", "radius": number(by)})
}

/// How blurred the copy is that something is drawn over.
fn glow(steps: &[Primitive]) -> Option<f32> {
    let [first, second] = steps else {
        return None;
    };
    let (Kind::GaussianBlur(blur), Kind::Merge(merge)) = (first.kind(), second.kind()) else {
        return None;
    };
    let copy = Input::Reference(first.result().to_owned());
    let is_over = merge.inputs() == [copy, Input::SourceGraphic];
    let is_even = blur.std_dev_x() == blur.std_dev_y();
    let is_own = *blur.input() == Input::SourceGraphic;
    (is_over && is_even && is_own).then(|| blur.std_dev_x().get())
}

fn read(steps: &[Primitive], scale: f32, all: &mut Vec<Json>) -> Option<()> {
    let mut own: Option<Shadow> = None;
    for step in steps {
        match step.kind() {
            Kind::DropShadow(drop) if drop.std_dev_x() == drop.std_dev_y() => {
                let shadow = Shadow {
                    x: drop.dx(),
                    y: drop.dy(),
                    blur: 2.0 * drop.std_dev_x().get(),
                    color: Some(hex(drop.color(), drop.opacity())),
                    ..Shadow::default()
                };
                all.push(shadow.json(scale, BlendMode::Normal));
            }
            // Figma starts with an empty ground.
            Kind::Flood(ground) if ground.opacity() == Opacity::ZERO => {}
            Kind::ColorMatrix(matrix) if *matrix.input() == Input::SourceAlpha => {
                own = Some(Shadow::default());
            }
            Kind::ColorMatrix(matrix) => {
                let is_linear = step.color_interpolation() == ColorInterpolation::LinearRGB;
                own.as_mut()?.color = Some(color(matrix.kind(), is_linear)?);
            }
            // Only how solid the shadow is.
            Kind::ComponentTransfer(change) => {
                let others = [change.func_r(), change.func_g(), change.func_b()];
                let TransferFunction::Linear {
                    slope,
                    intercept: 0.0,
                } = change.func_a()
                else {
                    return None;
                };
                let shadow = own.as_mut().filter(|own| own.color.is_none())?;
                let is_kept = |func: &&TransferFunction| matches!(func, TransferFunction::Identity);
                if !others.iter().all(is_kept) {
                    return None;
                }
                shadow.color = Some(hex(Color::black(), Opacity::new_clamped(*slope)));
            }
            Kind::Morphology(edge) if edge.radius_x() == edge.radius_y() => {
                let by = edge.radius_x().get();
                own.as_mut()?.spread = match edge.operator() {
                    MorphologyOperator::Dilate => by,
                    MorphologyOperator::Erode => -by,
                };
            }
            Kind::Offset(offset) => {
                if *offset.input() == Input::SourceAlpha {
                    own = Some(Shadow::default());
                }
                let shadow = own.as_mut()?;
                (shadow.x, shadow.y) = (offset.dx(), offset.dy());
            }
            Kind::GaussianBlur(blur) if blur.std_dev_x() == blur.std_dev_y() => {
                let by = blur.std_dev_x().get();
                if *blur.input() == Input::SourceAlpha {
                    own = Some(Shadow::default());
                }
                if let Some(shadow) = &mut own {
                    shadow.blur = 2.0 * by;
                } else {
                    all.push(self::blur(by * scale));
                }
            }
            Kind::Composite(mix) => match mix.operator() {
                // The shadow isn't drawn under the layer.
                CompositeOperator::Out => _ = own.as_ref()?,
                CompositeOperator::Arithmetic { k1, k2, k3, k4 }
                    if is_near([k1, k2, k3, k4], [0.0, -1.0, 1.0, 0.0]) =>
                {
                    let shadow = own.as_mut()?;
                    shadow.inner = true;
                    shadow.spread = -shadow.spread;
                }
                _ => return None,
            },
            Kind::Blend(mix) => {
                if let Some(shadow) = own.take() {
                    shadow.color.as_ref()?;
                    all.push(shadow.json(scale, mix.mode()));
                } else if mix.mode() != BlendMode::Normal {
                    return None;
                }
            }
            // The layer goes over a shadow of its own.
            Kind::Merge(merge) => {
                let is_over = merge.inputs().len() == 2
                    && merge.inputs().last() == Some(&Input::SourceGraphic);
                let shadow = own.take().filter(|_| is_over)?;
                all.push(shadow.json(scale, BlendMode::Normal));
            }
            _ => return None,
        }
    }
    own.is_none().then_some(())
}

impl Shadow {
    fn json(&self, scale: f32, mode: BlendMode) -> Json {
        let mut shadow = json!({
            "effect": "shadow",
            "x": number(self.x * scale),
            "y": number(self.y * scale),
            "blur": number(self.blur * scale),
            "color": self.color.as_deref().unwrap_or("#000000"),
        });
        if self.spread != 0.0 {
            shadow["spread"] = number(self.spread * scale);
        }
        if self.inner {
            shadow["inner"] = json!(true);
        }
        if mode != BlendMode::Normal {
            shadow["blend"] = json!(blend(mode));
        }
        shadow
    }
}

/// The one colour that a matrix gives to everything.
fn color(kind: &ColorMatrixKind, is_linear: bool) -> Option<String> {
    let ColorMatrixKind::Matrix(values) = kind else {
        return None;
    };
    let (rows, _) = values.as_chunks::<5>();
    let [red, green, blue, solid] = rows else {
        return None;
    };
    let own = |row: &[f32; 5]| (row[..4] == [0.0; 4]).then_some(row[4]);
    let byte = |value: f32| {
        let value = value.clamp(0.0, 1.0);
        let value = match is_linear {
            true if value <= 0.003_130_8 => value * 12.92,
            true => 1.055 * value.powf(1.0 / 2.4) - 0.055,
            false => value,
        };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a part of 255"
        )]
        let byte = (value * 255.0).round() as u8;
        byte
    };
    let color = Color::new_rgb(byte(own(red)?), byte(own(green)?), byte(own(blue)?));
    let is_plain = solid[..3] == [0.0; 3] && solid[4] == 0.0;
    let solid = Opacity::new_clamped(solid[3]);
    is_plain.then(|| hex(color, solid))
}

fn is_near(some: [f32; 4], other: [f32; 4]) -> bool {
    let mut pairs = some.into_iter().zip(other);
    pairs.all(|(some, other)| (some - other).abs() < 0.001)
}
