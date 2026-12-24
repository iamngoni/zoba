//
//  Zoba
//  paint.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns the colours and borders of an SVG into Zoba's.

use resvg::{
    tiny_skia::{Path, Rect, Transform},
    usvg::{
        BaseGradient, BlendMode, Color, LineCap, LineJoin, LinearGradient, Opacity, Paint,
        RadialGradient, SpreadMethod, Stop, Stroke,
    },
};
use serde_json::{Value as Json, json};

use super::{
    Reader, number,
    shape::{MANY, Shape, drawn, even, is_closed, length},
    tidy,
};

/// Into how many parts a stretch of a gradient is cut where its colours fade.
const PARTS: u8 = 5;

/// The border of a shape.
pub(super) enum Border {
    /// A border as layers have them.
    Own(Json),
    /// A layer of its own that looks like one.
    Shape(Json),
}

impl Reader<'_> {
    /// A paint for a layer with some box. None when Zoba has no equal.
    pub(super) fn paint(
        &mut self,
        paint: &Paint,
        opacity: Opacity,
        to: Transform,
        bounds: Rect,
    ) -> Option<Json> {
        let is_light = self.is_light;
        let mut made = match paint {
            Paint::Color(color) => return Some(json!(lit(*color, opacity, is_light))),
            Paint::LinearGradient(blend) => linear(blend, to, bounds, is_light)?,
            Paint::RadialGradient(blend) => radial(blend, to, bounds, is_light)?,
            Paint::Pattern(pattern) => self.tile(pattern, to, bounds)?,
        };
        if opacity.get() < 1.0 {
            made["opacity"] = number(opacity.get());
        }
        Some(made)
    }

    /// The border of an outline that has become some shape.
    pub(super) fn border(
        &mut self,
        outline: &Path,
        stroke: &Stroke,
        shape: &Shape,
    ) -> Option<Border> {
        let to = self.at;
        // Zoba moves dashes that go round a shape a few times.
        let is_moved = |dashes: &[f32]| {
            let times = length(outline) / dashes.iter().sum::<f32>();
            is_closed(outline) && (1.5..MANY).contains(&times)
        };
        if let Some(scale) = even(to)
            && stroke.dashoffset().abs() < 0.001
            && !stroke.dasharray().is_some_and(is_moved)
            && let Some(paint) =
                self.paint(stroke.paint(), stroke.opacity(), shape.to, shape.bounds)
        {
            return Some(Border::Own(own(stroke, &paint, scale)));
        }
        // Its width isn't the same everywhere, or its dashes start late.
        let pen = stroke.to_tiny_skia();
        let fine = to.sx.hypot(to.ky).max(to.kx.hypot(to.sy)).max(1.0);
        let dashed = match &pen.dash {
            Some(dash) => Some(outline.dash(dash, fine)?),
            None => None,
        };
        let edge = dashed.as_ref().unwrap_or(outline).stroke(&pen, fine)?;
        let edge = edge.transform(to)?;
        let bounds = edge.compute_tight_bounds()?;
        let paint = self.paint(stroke.paint(), stroke.opacity(), to, bounds)?;
        let mut layer = drawn(&edge, bounds);
        layer["fill"] = paint;
        Some(Border::Shape(layer))
    }
}

fn own(stroke: &Stroke, paint: &Json, scale: f32) -> Json {
    let mut border = json!({
        "paint": paint,
        "width": number(stroke.width().get() * scale),
        "align": "center",
    });
    match stroke.linecap() {
        LineCap::Butt => {}
        LineCap::Round => border["cap"] = json!("round"),
        LineCap::Square => border["cap"] = json!("square"),
    }
    match stroke.linejoin() {
        LineJoin::Miter | LineJoin::MiterClip => {}
        LineJoin::Round => border["join"] = json!("round"),
        LineJoin::Bevel => border["join"] = json!("bevel"),
    }
    if let Some(dashes) = stroke.dasharray() {
        border["dash"] = dashes.iter().map(|dash| number(dash * scale)).collect();
    }
    border
}

/// How light a colour is, from 0 to 1.
pub(super) fn light([red, green, blue]: [u8; 3]) -> f32 {
    let parts = [(red, 0.2126), (green, 0.7152), (blue, 0.0722)];
    parts
        .map(|(part, share)| f32::from(part) / 255.0 * share)
        .iter()
        .sum()
}

/// A colour, or for masks white that is as solid as the colour is light.
fn lit(color: Color, opacity: Opacity, is_light: bool) -> String {
    if !is_light {
        return hex(color, opacity);
    }
    let light = light([color.red, color.green, color.blue]);
    hex(Color::white(), Opacity::new_clamped(light * opacity.get()))
}

pub(super) fn hex(color: Color, opacity: Opacity) -> String {
    let (red, green, blue) = (color.red, color.green, color.blue);
    match opacity.to_u8() {
        255 => format!("#{red:02X}{green:02X}{blue:02X}"),
        solid => format!("#{red:02X}{green:02X}{blue:02X}{solid:02X}"),
    }
}

/// The word Zoba has for a way to mix.
pub(super) fn blend(mode: BlendMode) -> &'static str {
    match mode {
        BlendMode::Normal => "normal",
        BlendMode::Multiply => "multiply",
        BlendMode::Screen => "screen",
        BlendMode::Overlay => "overlay",
        BlendMode::Darken => "darken",
        BlendMode::Lighten => "lighten",
        BlendMode::ColorDodge => "color-dodge",
        BlendMode::ColorBurn => "color-burn",
        BlendMode::HardLight => "hard-light",
        BlendMode::SoftLight => "soft-light",
        BlendMode::Difference => "difference",
        BlendMode::Exclusion => "exclusion",
        BlendMode::Hue => "hue",
        BlendMode::Saturation => "saturation",
        BlendMode::Color => "color",
        BlendMode::Luminosity => "luminosity",
        BlendMode::PlusLighter => "linear-dodge",
    }
}

/// The colours along a gradient. None when they come back after the last.
fn stops(blend: &BaseGradient, is_light: bool) -> Option<Json> {
    if blend.spread_method() != SpreadMethod::Pad {
        return None;
    }
    let mut stops = Vec::new();
    let mut put = |color: Color, opacity: Opacity, at: f32| {
        stops.push(json!([lit(color, opacity, is_light), number(at)]));
    };
    let mut before: Option<&Stop> = None;
    for stop in blend.stops() {
        let changes =
            |last: &&Stop| last.color() != stop.color() && last.opacity() != stop.opacity();
        // In an SVG a colour fades out as strong as it is, and in Zoba as
        // weak as it looks, as on web pages. With more stops both are alike.
        if let Some(last) = before.filter(changes) {
            for step in 1..PARTS {
                let part = f32::from(step) / f32::from(PARTS);
                let mix = |from: f32, to: f32| from + (to - from) * part;
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "between two bytes"
                )]
                let byte = |from: u8, to: u8| mix(f32::from(from), f32::from(to)).round() as u8;
                let (a, b) = (last.color(), stop.color());
                put(
                    Color::new_rgb(
                        byte(a.red, b.red),
                        byte(a.green, b.green),
                        byte(a.blue, b.blue),
                    ),
                    Opacity::new_clamped(mix(last.opacity().get(), stop.opacity().get())),
                    mix(last.offset().get(), stop.offset().get()),
                );
            }
        }
        put(stop.color(), stop.opacity(), stop.offset().get());
        before = Some(stop);
    }
    Some(json!(stops))
}

/// A share of something, to five decimals.
pub(super) fn share(value: f64) -> f64 {
    (value * 100_000.0).round() / 100_000.0 + 0.0
}

/// How wide and high a box is that shares can be of.
fn sides(bounds: Rect) -> Option<(f64, f64)> {
    let (width, height) = (f64::from(bounds.width()), f64::from(bounds.height()));
    (width > 1e-6 && height > 1e-6).then_some((width, height))
}

/// A point as shares of a box.
fn within(bounds: Rect, (x, y): (f64, f64)) -> Option<Json> {
    let (width, height) = sides(bounds)?;
    let (left, top) = (f64::from(bounds.left()), f64::from(bounds.top()));
    Some(json!([
        share((x - left) / width),
        share((y - top) / height)
    ]))
}

/// Where a step to the right goes, where a step down goes, and where nothing
/// goes.
fn steps(to: Transform) -> [f64; 6] {
    [to.sx, to.ky, to.kx, to.sy, to.tx, to.ty].map(f64::from)
}

fn linear(blend: &LinearGradient, to: Transform, bounds: Rect, is_light: bool) -> Option<Json> {
    let [a, b, c, d, e, f] = steps(to.pre_concat(blend.transform()));
    let [x1, y1, x2, y2] = [blend.x1(), blend.y1(), blend.x2(), blend.y2()].map(f64::from);
    let (dx, dy) = (x2 - x1, y2 - y1);
    let long = dx * dx + dy * dy;
    let whole = a * d - b * c;
    if whole.abs() < 1e-12 || long < 1e-12 {
        return None;
    }
    // Before it is moved, the bands of a gradient are square to its line. The
    // line that is square to where they end up shows the same.
    let across = (d * dx - b * dy) / whole / long;
    let down = (a * dy - c * dx) / whole / long;
    let steep = across * across + down * down;
    let from = (a * x1 + c * y1 + e, b * x1 + d * y1 + f);
    let end = (from.0 + across / steep, from.1 + down / steep);
    Some(json!({
        "paint": "linear",
        "from": within(bounds, from)?,
        "to": within(bounds, end)?,
        "stops": stops(blend, is_light)?,
    }))
}

fn radial(blend: &RadialGradient, to: Transform, bounds: Rect, is_light: bool) -> Option<Json> {
    let [x, y, fx, fy] = [blend.cx(), blend.cy(), blend.fx(), blend.fy()].map(f64::from);
    let radius = f64::from(blend.r().get());
    if (x - fx).hypot(y - fy) > 0.01 * radius || blend.fr().get() > 0.0 {
        return None;
    }
    let [a, b, c, d, e, f] = steps(to.pre_concat(blend.transform()));
    // Its circles become ellipses with some turn.
    let first = f64::midpoint(a, d).hypot((b - c) / 2.0);
    let second = ((a - d) / 2.0).hypot(f64::midpoint(b, c));
    let (long, short) = (first + second, (first - second).abs());
    let turn = f64::midpoint((b + c).atan2(a - d), (b - c).atan2(a + d));
    let (width, height) = sides(bounds)?;
    let mut made = json!({
        "paint": "radial",
        "at": within(bounds, (a * x + c * y + e, b * x + d * y + f))?,
        "size": [
            share(2.0 * long * radius / width),
            share(2.0 * short * radius / height),
        ],
        "stops": stops(blend, is_light)?,
    });
    if long - short > 0.001 * long && turn.abs() > 0.001 {
        made["angle"] = json!(tidy(turn.to_degrees()));
    }
    Some(made)
}
