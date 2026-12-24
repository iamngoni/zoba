//
//  Zoba
//  shadow.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Draws shadows.

use skia_safe::{
    BlurStyle, Canvas, ClipOp, MaskFilter, Paint, PaintJoin, PaintStyle, Path, PathBuilder,
    PathFillType, PathOp, RRect, Rect as SkRect, image_filters,
};
use zoba_doc::{Fx, Sides};

use crate::{
    num::sk_color,
    paint::blend,
    shape::{Outline, grown, stroked},
};

/// How far a blur can be seen, for each unit of how soft it is.
const FADE: f32 = 3.0;

/// CSS counts a shadow's softness across the whole fade. Skia wants half.
pub(crate) fn sigma(blur: f32) -> f32 {
    blur.max(0.0) / 2.0
}

/// How far an effect draws around something that covers `area`.
pub(crate) fn spread(area: SkRect, effect: &Fx) -> SkRect {
    match effect {
        Fx::Shadow {
            x,
            y,
            blur,
            spread,
            inner: false,
            ..
        } => {
            let by = sigma(*blur) * FADE + spread;
            area.with_outset((by, by)).with_offset((*x, *y))
        }
        Fx::Blur(radius) => area.with_outset((radius * FADE, radius * FADE)),
        _ => area,
    }
}

/// Draws the shadow of an outline. With `cut_out`, none of it is left under the
/// outline itself.
pub(crate) fn outer(canvas: &Canvas, outline: &Outline, effect: &Fx, cut_out: bool) {
    let Fx::Shadow { x, y, spread, .. } = effect else {
        return;
    };
    let Some(paint) = soft(effect) else { return };
    canvas.save();
    if cut_out {
        outline.clip(canvas, ClipOp::Difference);
    }
    canvas.translate((*x, *y));
    resized(outline, *spread).draw(canvas, &paint);
    canvas.restore();
}

/// Draws a shadow inside an outline, as if it were a hole.
pub(crate) fn inner(canvas: &Canvas, outline: &Outline, effect: &Fx) {
    let Fx::Shadow {
        x, y, blur, spread, ..
    } = effect
    else {
        return;
    };
    let Some(paint) = soft(effect) else { return };
    canvas.save();
    outline.clip(canvas, ClipOp::Intersect);
    canvas.draw_path(&around_hole(outline, (*x, *y), *blur, *spread), &paint);
    canvas.restore();
}

/// Everything around an outline, which casts the shadow inside it. It reaches
/// far enough that its own outer edge never shows.
pub(crate) fn around_hole(outline: &Outline, shift: (f32, f32), blur: f32, spread: f32) -> Path {
    let away = sigma(blur) * FADE + shift.0.abs() + shift.1.abs() + spread.abs() + 1.0;
    let mut around = PathBuilder::new();
    around.add_rect(
        outline.bounds().with_outset((away * 2.0, away * 2.0)),
        None,
        None,
    );
    let hole = resized(outline, -spread).path();
    let hole = hole.with_fill_type(PathFillType::Winding);
    around.add_path_with_offset(&hole, shift, None);
    around.set_fill_type(PathFillType::EvenOdd);
    around.detach()
}

/// The paint for a sheet that leaves only the shadow of what is drawn on it.
/// It suits anything, whatever its shape, but is slower.
pub(crate) fn of_a_sheet(effect: &Fx) -> Option<Paint> {
    let Fx::Shadow {
        x,
        y,
        blur,
        spread,
        color,
        blend: mode,
        ..
    } = effect
    else {
        return None;
    };
    let size = (spread.abs(), spread.abs());
    let grown = if *spread > 0.0 {
        image_filters::dilate(size, None, None)
    } else if *spread < 0.0 {
        image_filters::erode(size, None, None)
    } else {
        None
    };
    let soft = sigma(*blur);
    let filter = image_filters::drop_shadow_only(
        (*x, *y),
        (soft, soft),
        sk_color(*color),
        None,
        grown,
        None,
    )?;
    let mut paint = Paint::default();
    paint.set_image_filter(filter);
    blend(&mut paint, *mode);
    Some(paint)
}

/// A paint with the colour and softness of a shadow.
fn soft(effect: &Fx) -> Option<Paint> {
    let Fx::Shadow {
        blur,
        color,
        blend: mode,
        ..
    } = effect
    else {
        return None;
    };
    if color.a == 0 {
        return None;
    }
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color4f(sk_color(*color), None);
    if *blur > 0.0 {
        paint.set_mask_filter(MaskFilter::blur(BlurStyle::Normal, sigma(*blur), true));
    }
    blend(&mut paint, *mode);
    Some(paint)
}

/// An outline made bigger or smaller all round.
pub(crate) fn resized(outline: &Outline, by: f32) -> Outline {
    if by == 0.0 {
        return outline.clone();
    }
    match outline {
        Outline::Box(shape) if shape.is_oval() => {
            Outline::Box(RRect::new_oval(shape.rect().with_outset((by, by))))
        }
        Outline::Box(shape) => Outline::Box(grown(shape, Sides::all(f64::from(by)))),
        Outline::Path { path, open } => {
            let mut edge = Paint::default();
            edge.set_style(PaintStyle::Stroke)
                .set_stroke_width(by.abs() * 2.0)
                .set_stroke_join(PaintJoin::Round);
            let edge = stroked(path, &edge);
            let op = if by > 0.0 {
                PathOp::Union
            } else {
                PathOp::Difference
            };
            Outline::Path {
                path: path.op(&edge, op).unwrap_or_else(|| path.clone()),
                open: *open,
            }
        }
    }
}

#[cfg(test)]
#[path = "shadow_tests.rs"]
mod tests;
