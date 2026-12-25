//
//  Zoba
//  ink.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Fills as an SVG says them.
//!
//! Colours, gradients along a line or outwards, and pictures stay what they
//! are. An SVG knows nothing of gradients that go round, meshes and shaders,
//! so those become pictures behind the same sharp edge.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use skia_safe::{Canvas, Image, Matrix, Rect as SkRect};
use zoba_doc::{Fill, FillKind, GradientStop};
use zoba_file::{Asset, Blend, Color, Fit};

use super::{
    Pen,
    tag::{Tag, factor, matrix, number, url},
};
use crate::{
    coat::{Coat, Ground, Tone},
    export::{Format, Shot, encode},
    num::from_sk,
    paint::{around, natural, over, placed},
    picture::{Picture, bytes_of, looks_like_svg},
    png::{Hides, hides},
    scene::{Artist, scale_of},
    shape::Outline,
};

/// How many pixels a unit takes in the pictures in an SVG.
const DENSITY: f32 = 2.0;

/// How many colours are written between two of a gradient that fade
/// differently.
const STEPS: u8 = 6;

/// What a shape is filled with, or a line is drawn in.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Ink {
    /// A colour, or where to find something else.
    pub paint: String,
    pub opacity: f32,
    pub blend: Blend,
}

impl Ink {
    /// Fills a shape with it.
    pub fn fill(&self, mut tag: Tag) -> Tag {
        tag.put("fill", self.paint.clone());
        tag = tag.unless(1.0, "fill-opacity", self.opacity);
        mixed(tag, self.blend)
    }

    /// Draws a line in it.
    pub fn stroke(&self, mut tag: Tag) -> Tag {
        tag.put("stroke", self.paint.clone());
        tag = tag.unless(1.0, "stroke-opacity", self.opacity);
        mixed(tag, self.blend)
    }
}

impl From<Color> for Ink {
    fn from(color: Color) -> Self {
        Self {
            paint: hex(color),
            opacity: color.alpha(),
            blend: Blend::Normal,
        }
    }
}

/// A colour without how solid it is.
pub(super) fn hex(color: Color) -> String {
    let short = |part: u8| part >> 4 == part & 15;
    let Color { r, g, b, .. } = color;
    if short(r) && short(g) && short(b) {
        return format!("#{:X}{:X}{:X}", r & 15, g & 15, b & 15);
    }
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Makes an element mix with what is under it.
pub(super) fn mixed(tag: Tag, blend: Blend) -> Tag {
    let Some(name) = css_name(blend) else {
        return tag;
    };
    tag.with("style", format!("mix-blend-mode:{name}"))
}

/// What CSS calls a way to mix. It has no name for the usual one, nor for the
/// two that only pictures can show.
#[must_use]
pub const fn css_name(blend: Blend) -> Option<&'static str> {
    Some(match blend {
        Blend::Normal | Blend::LinearBurn | Blend::LinearDodge => return None,
        Blend::Darken => "darken",
        Blend::Multiply => "multiply",
        Blend::ColorBurn => "color-burn",
        Blend::Lighten => "lighten",
        Blend::Screen => "screen",
        Blend::ColorDodge => "color-dodge",
        Blend::Overlay => "overlay",
        Blend::SoftLight => "soft-light",
        Blend::HardLight => "hard-light",
        Blend::Difference => "difference",
        Blend::Exclusion => "exclusion",
        Blend::Hue => "hue",
        Blend::Saturation => "saturation",
        Blend::Color => "color",
        Blend::Luminosity => "luminosity",
    })
}

impl Pen<'_, '_> {
    /// What one of the fills of a shape is in an SVG. `area` is the box of the
    /// layer it belongs to, and `outline` is what gets filled.
    pub fn ink(
        &mut self,
        fills: &[Fill],
        at: usize,
        area: SkRect,
        outline: &Outline,
    ) -> Option<Ink> {
        let fill = fills.get(at)?;
        if fill.opacity <= 0.0 {
            return None;
        }
        let one = |color: Color| (color.a > 0).then(|| Ink::from(color));
        let reach = outline.bounds().with_outset((1.0, 1.0));
        let mut ink = match &fill.kind {
            FillKind::Solid(color) => one(*color)?,
            FillKind::Linear { stops, .. } | FillKind::Radial { stops, .. } => {
                match gradient(&fill.kind, area) {
                    Some(tag) => Ink {
                        paint: url(&self.defs.add("fill", tag.holding(shades(stops)))),
                        opacity: 1.0,
                        blend: Blend::Normal,
                    },
                    None => one(last(stops)?)?,
                }
            }
            FillKind::Image { asset, fit, crop } => match self.photo(asset) {
                Some(photo) => self.pattern(&photo, *fit, *crop, area, reach)?,
                None => self.as_picture(fills, at, area, outline, reach)?,
            },
            FillKind::Angular { .. }
            | FillKind::Mesh { .. }
            | FillKind::Shader { .. }
            | FillKind::Missing(_) => self.as_picture(fills, at, area, outline, reach)?,
        };
        ink.opacity *= fill.opacity.min(1.0);
        ink.blend = fill.blend;
        Some(ink)
    }

    /// A picture placed in a box, for a shape that reaches this far.
    fn pattern(
        &mut self,
        photo: &Photo,
        fit: Fit,
        crop: [f32; 4],
        area: SkRect,
        reach: SkRect,
    ) -> Option<Ink> {
        let placed = placed(photo.size, photo.own, fit, crop, area)?;
        let link = Tag::new("use").with("href", format!("#{}", photo.id));
        let tag = if fit == Fit::Tile {
            let link = link.with("transform", matrix(&placed.way()));
            let size = placed.size();
            tile(
                SkRect::from_xywh(area.left, area.top, size.0, size.1),
                vec![link],
            )
        } else {
            let link = link.with("transform", matrix(&placed.way()));
            let is_part = placed.part.width() < photo.size.0 || placed.part.height() < photo.size.1;
            // Only the part is left when what is around it could show.
            let inside = if fit == Fit::Contain && is_part {
                let (cut, _) = placed.way().map_rect(placed.part);
                let edge = boxed(Tag::new("rect"), cut);
                let cut = self.defs.add("clip", clip(edge));
                Tag::new("g")
                    .with("clip-path", url(&cut))
                    .holding(vec![link])
            } else {
                link
            };
            tile(reach, vec![inside])
        };
        Some(Ink {
            paint: url(&self.defs.add("fill", tag)),
            opacity: 1.0,
            blend: Blend::Normal,
        })
    }

    /// A fill as a picture that reaches past every edge of the shape.
    fn as_picture(
        &mut self,
        fills: &[Fill],
        at: usize,
        area: SkRect,
        outline: &Outline,
        reach: SkRect,
    ) -> Option<Ink> {
        let mut fills = fills.get(..=at)?.to_vec();
        let own = fills.last_mut()?;
        // How solid it is and how it mixes is said where it is used.
        own.opacity = 1.0;
        own.blend = Blend::Normal;
        let look = self.look;
        let image = self.picture(reach, &mut |artist, canvas| {
            let ground = Ground {
                area,
                scale: scale_of(canvas),
                pointer: None,
                tone: Tone::PLAIN,
                outline: &|| Some(outline.clone()),
                draw: &|canvas, paint| outline.draw(canvas, paint),
            };
            let mut coats = artist.coats(&fills, &ground, &look);
            if let Some(Coat::Paint(paint) | Coat::Shader(paint)) = coats.pop() {
                canvas.draw_rect(reach, &paint);
            }
        })?;
        let tag = tile(reach, vec![image]);
        Some(Ink {
            paint: url(&self.defs.add("fill", tag)),
            opacity: 1.0,
            blend: Blend::Normal,
        })
    }

    /// Whatever `draw` draws in an area, as a picture there. `None` when that
    /// is nothing.
    pub fn picture(
        &mut self,
        area: SkRect,
        draw: &mut dyn FnMut(&mut Artist, &Canvas),
    ) -> Option<Tag> {
        let shot = Shot {
            area: from_sk(&area),
            scale: 1.0,
            background: None,
        }
        .within(DENSITY);
        let image = self.artist.image(&shot, draw).ok()?;
        if hides(&image) == Hides::Nothing {
            return None;
        }
        // Give or take the last pixel.
        #[expect(clippy::cast_precision_loss, reason = "pictures are far smaller")]
        let side = |pixels: i32| pixels as f32 / shot.scale;
        let size = (side(image.width()), side(image.height()));
        let place = SkRect::from_xywh(area.left, area.top, size.0, size.1);
        image_tag(&image, place)
    }

    /// A picture as it is in the design, which is only in the SVG once.
    /// `None` when it can't be read.
    fn photo(&mut self, asset: &Asset) -> Option<Photo> {
        let Picture::Ready(image) = self.artist.mixer.picture(asset, &self.look) else {
            return None;
        };
        #[expect(clippy::cast_precision_loss, reason = "pictures are far smaller")]
        let size = (image.width() as f32, image.height() as f32);
        let key = format!("picture {}", asset.id);
        if !self.defs.has(&key) {
            let link = link(asset, self.look.folder, &image)?;
            self.defs.keyed("picture", &key, || {
                Tag::new("image")
                    .at("width", size.0)
                    .at("height", size.1)
                    .with("preserveAspectRatio", "none")
                    .with("href", link)
            });
        }
        let id = self.defs.keyed("picture", &key, || Tag::new("image"));
        let own = natural(asset);
        Some(Photo { id, size, own })
    }
}

/// A picture that is in the SVG.
struct Photo {
    id: String,
    /// In pixels.
    size: (f32, f32),
    /// By itself, in units, when it says so.
    own: Option<(f32, f32)>,
}

/// A gradient without its colours. `None` when there is no room for one, or
/// it has only one colour.
fn gradient(kind: &FillKind, area: SkRect) -> Option<Tag> {
    let user = |name| Tag::new(name).with("gradientUnits", "userSpaceOnUse");
    match kind {
        FillKind::Linear {
            from,
            to,
            stretch,
            stops,
        } => {
            let at = |[x, y]: [f32; 2]| {
                if *stretch {
                    (x, y)
                } else {
                    (area.left + x * area.width(), area.top + y * area.height())
                }
            };
            let (from, to) = (at(*from), at(*to));
            if stops.len() < 2 || from == to {
                return None;
            }
            let digits = if *stretch { factor } else { number };
            let tag = user("linearGradient")
                .with("x1", digits(from.0))
                .with("y1", digits(from.1))
                .with("x2", digits(to.0))
                .with("y2", digits(to.1));
            Some(if *stretch {
                tag.with("gradientTransform", matrix(&over(area)))
            } else {
                tag
            })
        }
        FillKind::Radial {
            at,
            size,
            angle,
            stretch,
            stops,
        } => {
            let (mut way, w, h) = around(*at, *stretch, area);
            let (x, y) = (size[0] * w / 2.0, size[1] * h / 2.0);
            if stops.len() < 2 || x <= 0.0 || y <= 0.0 {
                return None;
            }
            way.pre_rotate(*angle, None).pre_scale((x, y), None);
            let tag = user("radialGradient");
            let is_round = !stretch && (x - y).abs() < 0.001;
            Some(if is_round {
                tag.at("cx", way.translate_x())
                    .at("cy", way.translate_y())
                    .at("r", x)
            } else {
                tag.with("cx", "0")
                    .with("cy", "0")
                    .with("r", "1")
                    .with("gradientTransform", matrix(&way))
            })
        }
        _ => None,
    }
}

/// The colour that is left of a gradient without room.
fn last(stops: &[GradientStop]) -> Option<Color> {
    sorted(stops).last().map(|stop| stop.color)
}

fn sorted(stops: &[GradientStop]) -> Vec<GradientStop> {
    let mut stops = stops.to_vec();
    stops.sort_by(|a, b| a.at.total_cmp(&b.at));
    stops
}

/// The colours of a gradient.
///
/// As in CSS, a colour that fades to nothing doesn't go grey on the way. An
/// SVG would let it, so where two colours aren't as solid as each other, the
/// ones between them are written down too.
fn shades(stops: &[GradientStop]) -> Vec<Tag> {
    let stops = sorted(stops);
    let mut all: Vec<GradientStop> = Vec::with_capacity(stops.len());
    let mut add = |stop: GradientStop| {
        if all.last() != Some(&stop) {
            all.push(stop);
        }
    };
    if let [only] = stops[..] {
        add(only);
    }
    for pair in stops.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let faded = |color: Color| color.with_alpha(0);
        match (from.color.a, to.color.a) {
            (0, 0) => {
                add(from);
                add(to);
            }
            // The colour stays, and only gets lighter.
            (0, _) => {
                add(GradientStop {
                    color: faded(to.color),
                    ..from
                });
                add(to);
            }
            (_, 0) => {
                add(from);
                add(GradientStop {
                    color: faded(from.color),
                    ..to
                });
            }
            (a, b) if a == b || from.color.with_alpha(0) == to.color.with_alpha(0) => {
                add(from);
                add(to);
            }
            _ => {
                add(from);
                for step in 1..STEPS {
                    let along = f32::from(step) / f32::from(STEPS);
                    add(GradientStop {
                        color: between(from.color, to.color, along),
                        at: from.at + (to.at - from.at) * along,
                    });
                }
                add(to);
            }
        }
    }
    let tag = |stop: GradientStop| {
        Tag::new("stop")
            .with("offset", factor(stop.at.clamp(0.0, 1.0)))
            .with("stop-color", hex(stop.color))
            .unless(1.0, "stop-opacity", stop.color.alpha())
    };
    all.into_iter().map(tag).collect()
}

/// The colour part of the way between two, as light through both would mix.
fn between(from: Color, to: Color, along: f32) -> Color {
    let (a, b) = (from.alpha() * (1.0 - along), to.alpha() * along);
    let whole = a + b;
    let part = |from: u8, to: u8| eighth((f32::from(from) * a + f32::from(to) * b) / whole);
    let (r, g) = (part(from.r, to.r), part(from.g, to.g));
    Color::rgb(r, g, part(from.b, to.b)).with_alpha(eighth(whole * 255.0))
}

/// A part of a colour in the eight bits it has.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "from 0 to 255"
)]
fn eighth(part: f32) -> u8 {
    part.round().clamp(0.0, 255.0) as u8
}

/// Where an element is and how big it is.
pub(super) fn boxed(tag: Tag, area: SkRect) -> Tag {
    tag.at("x", area.left)
        .at("y", area.top)
        .at("width", area.width())
        .at("height", area.height())
}

/// What fills a shape with elements that cover an area, again and again.
///
/// Programs don't agree on where the elements in a pattern start when the
/// pattern itself doesn't start at 0, 0. So it does, and is moved as a whole.
fn tile(area: SkRect, mut inside: Vec<Tag>) -> Tag {
    let mut tag = Tag::new("pattern")
        .at("width", area.width())
        .at("height", area.height())
        .with("patternUnits", "userSpaceOnUse");
    if area.left != 0.0 || area.top != 0.0 {
        let there = Matrix::translate((area.left, area.top));
        tag.put("patternTransform", matrix(&there));
        let back = Matrix::translate((-area.left, -area.top));
        inside = vec![
            Tag::new("g")
                .with("transform", matrix(&back))
                .holding(inside),
        ];
    }
    tag.holding(inside)
}

/// What cuts along the edge of a shape.
pub(super) fn clip(edge: Tag) -> Tag {
    let mut edge = edge;
    if let Some((name, _)) = edge.attrs.iter_mut().find(|(name, _)| *name == "fill-rule") {
        *name = "clip-rule";
    }
    Tag::new("clipPath").holding(vec![edge])
}

/// A picture that covers an area.
pub(super) fn image_tag(image: &Image, area: SkRect) -> Option<Tag> {
    let png = encode(image, Format::Png).ok()?;
    let tag = boxed(Tag::new("image"), area);
    Some(
        tag.with("preserveAspectRatio", "none")
            .with("href", inline("image/png", &png)),
    )
}

/// The bytes of a picture as a link that has all of them in it.
fn inline(mime: &str, bytes: &[u8]) -> String {
    format!("data:{mime};base64,{}", STANDARD.encode(bytes))
}

/// A picture as it was added, when every program that opens SVGs can read it.
/// Otherwise the same as a PNG.
fn link(asset: &Asset, folder: Option<&std::path::Path>, image: &Image) -> Option<String> {
    let bytes = bytes_of(asset, folder)?;
    let mime = if bytes.starts_with(b"\x89PNG") {
        "image/png"
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        "image/jpeg"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else if looks_like_svg(&bytes) {
        "image/svg+xml"
    } else {
        let png = encode(image, Format::Png).ok()?;
        return Some(inline("image/png", &png));
    };
    Some(inline(mime, &bytes))
}

#[cfg(test)]
#[path = "ink_tests.rs"]
mod tests;
