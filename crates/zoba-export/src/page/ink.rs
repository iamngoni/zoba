//
//  Zoba
//  ink.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Paint as a style sheet has it: colours, gradients and pictures.

use std::sync::Arc;

use zoba_doc::{Fill, FillKind, GradientStop, Node, Rect, Shape};
use zoba_draw::{Format, Shot, bytes_of, css_name, encode};
use zoba_file::{Asset, Bind, Blend, Color, Fit, Id, Key, Paint, PaintKind, Paints, Stop};

use super::{
    Writer,
    pictures::name_for,
    style::{number, percent, px},
    vars::{Said, faded},
};

/// The most pixels a side of a picture made for a page has.
const MOST_SIDE: f64 = 4096.0;

/// One coat of paint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Coat {
    Color(String),
    /// Anything that isn't one colour, with its place and size.
    Image(String),
}

impl Coat {
    /// The coat as something that can lie over another.
    fn over(self) -> String {
        match self {
            Self::Color(color) => format!("linear-gradient({color}, {color})"),
            Self::Image(image) => image,
        }
    }
}

/// Where the paints of a layer are written.
#[derive(Clone, Copy)]
pub(crate) struct Written<'p, 'a> {
    pub part: Said<'p, 'a>,
    pub key: Key,
    pub paints: Option<&'p Paints>,
}

impl<'p> Written<'p, '_> {
    /// What was written for each of these fills. Those that are hidden were
    /// left out of them.
    fn each(&self, count: usize) -> Vec<Option<&'p Paint>> {
        let all = self.paints.map(|paints| paints.0.iter());
        let shown = all.into_iter().flatten().filter(|paint| {
            // A variable may say it is hidden, which nobody knows here.
            paint.hidden != Bind::Is(true)
        });
        let shown: Vec<_> = shown.map(Some).collect();
        if shown.len() == count {
            shown
        } else {
            vec![None; count]
        }
    }
}

/// Whether a fill hides everything under it.
fn hides(fill: &Fill) -> bool {
    fill.opacity >= 1.0
        && fill.blend == Blend::Normal
        && matches!(&fill.kind, FillKind::Solid(color) if color.a == 255)
}

impl<'a> Writer<'a, '_> {
    /// The coats of a layer that can be seen, the topmost first, and how each
    /// of them mixes with those under it.
    pub fn coats(
        &mut self,
        node: &Node,
        fills: &[Fill],
        written: Written<'_, 'a>,
    ) -> Vec<(Coat, Blend)> {
        let paints = written.each(fills.len());
        let first = fills.iter().rposition(hides).unwrap_or(0);
        let mut coats = Vec::new();
        for (fill, paint) in fills.iter().zip(paints).skip(first) {
            if fill.opacity > 0.0
                && let Some(coat) = self.coat(node, fill, paint, written)
            {
                coats.push((coat, fill.blend));
            }
        }
        coats.reverse();
        coats
    }

    /// The background of a layer, and how the coats in it mix. `under` is a
    /// colour that lies below everything else.
    pub fn background(
        &mut self,
        node: &Node,
        fills: &[Fill],
        written: Written<'_, 'a>,
        under: Option<String>,
    ) -> Option<(String, Option<String>)> {
        let mut coats = self.coats(node, fills, written);
        coats.extend(under.map(|color| (Coat::Color(color), Blend::Normal)));
        (!coats.is_empty()).then(|| layered(coats))
    }

    /// The variables that the colours of each of these fills follow.
    pub fn followed(
        &mut self,
        fills: &[Fill],
        written: Written<'_, 'a>,
    ) -> Vec<Vec<Option<String>>> {
        let paints = written.each(fills.len()).into_iter();
        let all = paints.map(|paint| {
            let binds: Vec<&Bind<Color>> = match paint.map(|paint| &paint.kind) {
                Some(PaintKind::Solid(bind)) => vec![bind],
                Some(
                    PaintKind::Linear { stops, .. }
                    | PaintKind::Radial { stops, .. }
                    | PaintKind::Angular { stops, .. },
                ) => stops.iter().map(|stop| &stop.color).collect(),
                _ => Vec::new(),
            };
            let binds = binds.into_iter();
            let names = binds.map(|bind| self.vars.followed(written.part, written.key, Some(bind)));
            names.collect()
        });
        all.collect()
    }

    /// A picture of what a mask lets through.
    pub fn shade(&mut self, mask: &Node, shot: &Shot) -> Option<String> {
        let look = self.look;
        let image = self
            .artist
            .image(shot, &mut |artist, canvas| artist.draw(canvas, mask, &look));
        let data = encode(&image.ok()?, Format::Png).ok()?;
        let name = name_for(&mask.name);
        Some(self.pictures.add(
            format!("mask {} {:?}", mask.path, shot.area),
            &name,
            "png",
            data,
        ))
    }

    /// The colour of something that has only one.
    pub fn plain(&mut self, fills: &[Fill], written: Written<'_, 'a>) -> Option<String> {
        let paint = written.each(fills.len());
        let [fill] = fills else { return None };
        let FillKind::Solid(color) = &fill.kind else {
            return None;
        };
        if fill.blend != Blend::Normal {
            return None;
        }
        Some(self.solid(*color, fill.opacity, paint[0], written))
    }

    fn solid(
        &mut self,
        color: Color,
        opacity: f32,
        paint: Option<&Paint>,
        written: Written<'_, 'a>,
    ) -> String {
        let bind = match paint.map(|paint| &paint.kind) {
            Some(PaintKind::Solid(bind)) => Some(bind),
            _ => None,
        };
        self.vars
            .color(written.part, written.key, bind, color, opacity)
    }

    fn coat(
        &mut self,
        node: &Node,
        fill: &Fill,
        paint: Option<&Paint>,
        written: Written<'_, 'a>,
    ) -> Option<Coat> {
        let (w, h) = (node.rect.w, node.rect.h);
        let stops = |this: &mut Self, stops: &[GradientStop]| {
            this.stops(stops, fill.opacity, paint, written)
        };
        let gradient = match &fill.kind {
            FillKind::Solid(color) => {
                return (color.a > 0)
                    .then(|| Coat::Color(self.solid(*color, fill.opacity, paint, written)));
            }
            FillKind::Linear {
                from,
                to,
                stretch,
                stops: own,
            } => {
                let own = stops(self, own);
                let way = linear([*from, *to], *stretch, (w, h));
                if own.len() < 2 || way.is_none() {
                    return own.last().map(|(color, _)| Coat::Color(color.clone()));
                }
                way.map(|way| way.gradient(own))
            }
            FillKind::Radial {
                at,
                size,
                angle,
                stretch,
                stops: own,
            } => {
                let own = stops(self, own);
                if own.len() < 2 || size.iter().any(|size| *size <= 0.0) {
                    return own.last().map(|(color, _)| Coat::Color(color.clone()));
                }
                let rings = rings(*size, *angle, *stretch, (w, h));
                rings.map(|rings| {
                    let [x, y] = at.map(|at| percent(f64::from(at)));
                    let own = listed(own, percent);
                    format!("radial-gradient({rings} at {x} {y}, {own})")
                })
            }
            FillKind::Angular {
                at,
                size,
                angle,
                stretch,
                stops: own,
            } => {
                let own = stops(self, own);
                if own.len() < 2 {
                    return own.last().map(|(color, _)| Coat::Color(color.clone()));
                }
                let [a, b] = size.unwrap_or([1.0; 2]).map(f64::from);
                let (across, down) = if *stretch || size.is_some() {
                    (a * w, b * h)
                } else {
                    (1.0, 1.0)
                };
                // One that is turned before it is stretched is out of shape.
                let is_straight =
                    !*stretch || (w - h).abs() < 0.01 || f64::from(*angle) % 180.0 == 0.0;
                let is_round = (across - down).abs() < 0.001 * across.max(down);
                (is_round && is_straight).then(|| {
                    let [x, y] = at.map(|at| percent(f64::from(at)));
                    let from = match number(f64::from(*angle)) {
                        zero if zero == "0" => String::new(),
                        angle => format!("from {angle}deg "),
                    };
                    let own = listed(own, percent);
                    format!("conic-gradient({from}at {x} {y}, {own})")
                })
            }
            FillKind::Image { asset, fit, crop } if fill.opacity >= 1.0 => {
                let url = self.photo(asset, *crop);
                Some(url.map_or_else(
                    || squares(1.0),
                    |url| match fit {
                        Fit::Cover => format!("url(\"{url}\") center / cover no-repeat"),
                        Fit::Contain => format!("url(\"{url}\") center / contain no-repeat"),
                        Fit::Stretch => format!("url(\"{url}\") center / 100% 100% no-repeat"),
                        Fit::Tile => format!("url(\"{url}\"){}", tiled(asset, *crop)),
                    },
                ))
            }
            FillKind::Missing(id) => {
                self.note(format!(
                    "The picture `{id}` isn't in the design, so there are only squares in its place"
                ));
                Some(squares(fill.opacity))
            }
            FillKind::Image { .. } | FillKind::Mesh { .. } | FillKind::Shader { .. } => None,
        };
        // What style sheets have no words for becomes a picture.
        let image = gradient.or_else(|| {
            let url = self.drawn(node, fill)?;
            Some(format!("url(\"{url}\") center / 100% 100% no-repeat"))
        });
        image.map(Coat::Image)
    }

    /// The colours of a gradient in the order they come in.
    fn stops(
        &mut self,
        stops: &[GradientStop],
        opacity: f32,
        paint: Option<&Paint>,
        written: Written<'_, 'a>,
    ) -> Vec<(String, f64)> {
        let binds: Option<&Vec<Stop>> = match paint.map(|paint| &paint.kind) {
            Some(
                PaintKind::Linear { stops, .. }
                | PaintKind::Radial { stops, .. }
                | PaintKind::Angular { stops, .. },
            ) => Some(stops),
            _ => None,
        };
        let mut own: Vec<(String, f64)> = Vec::with_capacity(stops.len());
        for (at, stop) in stops.iter().enumerate() {
            let bind = binds
                .and_then(|stops| stops.get(at))
                .map(|stop| &stop.color);
            let color = self
                .vars
                .color(written.part, written.key, bind, stop.color, opacity);
            own.push((color, f64::from(stop.at.clamp(0.0, 1.0))));
        }
        own.sort_by(|a, b| a.1.total_cmp(&b.1));
        own
    }

    /// The file of a picture, or of the part of it that is used.
    pub fn photo(&mut self, asset: &Arc<Asset>, crop: [f32; 4]) -> Option<String> {
        let is_whole = crop[0] <= 0.0 && crop[1] <= 0.0 && crop[2] >= 1.0 && crop[3] >= 1.0;
        let look = self.look;
        // Whatever isn't a picture doesn't belong on a page.
        let url = if !self.artist.can_show(asset, &look) {
            None
        } else if is_whole {
            self.whole(asset)
        } else {
            self.part(asset, crop)
        };
        if url.is_none() {
            self.note(format!(
                "The picture `{}` can't be read, so there are only squares in its place",
                asset.id
            ));
        }
        url
    }

    fn whole(&mut self, asset: &Asset) -> Option<String> {
        let name = asset.id.as_str();
        let key = format!("asset {name}");
        if let Some(url) = self.pictures.get(&key) {
            return Some(url);
        }
        let data = bytes_of(asset, self.look.folder)?.into_owned();
        Some(self.pictures.add(key, name, ending(&asset.mime), data))
    }

    fn part(&mut self, asset: &Arc<Asset>, crop: [f32; 4]) -> Option<String> {
        let name = asset.id.as_str();
        let key = format!("asset {name} {crop:?}");
        if let Some(url) = self.pictures.get(&key) {
            return Some(url);
        }
        let (w, h) = asset.size?;
        let [left, top, right, bottom] = crop.map(f64::from);
        let side = |all: u32, share: f64| (f64::from(all) * share).round().max(1.0);
        let size = (side(w, right - left), side(h, bottom - top));
        let node = sheet(
            size,
            Fill {
                kind: FillKind::Image {
                    asset: Arc::clone(asset),
                    fit: Fit::Stretch,
                    crop,
                },
                opacity: 1.0,
                blend: Blend::Normal,
            },
        );
        let is_photo = &*asset.mime == "image/jpeg";
        let scale = (MOST_SIDE / size.0.max(size.1)).min(1.0);
        let data = self.taken(&node, scale, is_photo)?;
        let ending = if is_photo { "jpg" } else { "png" };
        let name = format!("{name}-part");
        Some(self.pictures.add(key, &name, ending, data))
    }

    /// A picture of one fill of a layer.
    fn drawn(&mut self, node: &Node, fill: &Fill) -> Option<String> {
        let size = (node.rect.w, node.rect.h);
        let mut plain = fill.clone();
        // How it mixes is said by the page.
        plain.blend = Blend::Normal;
        let own = sheet(size, plain);
        let most = MOST_SIDE / size.0.max(size.1).max(1.0);
        let data = self.taken(&own, most.min(2.0), false)?;
        let name = name_for(&node.name);
        Some(
            self.pictures
                .add(format!("fill {}", node.path), &name, "png", data),
        )
    }

    /// Takes a picture of a layer that is only here for that.
    fn taken(&mut self, node: &Node, scale: f64, is_photo: bool) -> Option<Vec<u8>> {
        #[expect(clippy::cast_possible_truncation, reason = "scales are small numbers")]
        let shot = Shot {
            area: Rect::new(0.0, 0.0, node.rect.w, node.rect.h),
            scale: scale as f32,
            background: None,
        };
        let look = self.look;
        let image = self.artist.image(&shot, &mut |artist, canvas| {
            artist.draw(canvas, node, &look);
        });
        let format = if is_photo {
            Format::Jpeg(90)
        } else {
            Format::Png
        };
        encode(&image.ok()?, format).ok()
    }
}

/// What stands in for a picture that isn't there. It looks as it does in Zoba.
pub(crate) fn squares(opacity: f32) -> String {
    let [light, dark] = [Color::rgb(0xF5, 0xF5, 0xF2), Color::rgb(0xDE, 0xDE, 0xD9)]
        .map(|color| faded(color, opacity));
    format!("repeating-conic-gradient({light} 0 25%, {dark} 0 50%) 0 0 / 16px 16px")
}

/// Coats as one background, and how they mix when they do.
pub(crate) fn layered(coats: Vec<(Coat, Blend)>) -> (String, Option<String>) {
    let last = coats.len().saturating_sub(1);
    let modes: Vec<&str> = coats
        .iter()
        .map(|(_, blend)| css_name(*blend).unwrap_or("normal"))
        .collect();
    let is_mixed = modes.iter().take(last).any(|mode| *mode != "normal");
    // One colour can only lie at the bottom.
    let has_color = matches!(coats.last(), Some((Coat::Color(_), _)));
    let modes = is_mixed.then(|| {
        let count = if has_color { last } else { last + 1 };
        modes[..count].join(", ")
    });
    let all = coats.into_iter().enumerate();
    let all = all.map(|(at, (coat, _))| match coat {
        Coat::Color(color) if at == last => color,
        coat => coat.over(),
    });
    (all.collect::<Vec<_>>().join(", "), modes)
}

/// A box with one fill and nothing else.
fn sheet((w, h): (f64, f64), fill: Fill) -> Node {
    let id = Id::from_hash("sheet");
    let mut node = Node::new(id.into(), "Sheet", Shape::Rect);
    node.rect = Rect::new(0.0, 0.0, w, h);
    node.fills = Arc::from([fill]);
    node
}

/// How large an SVG is each time it is repeated. Some don't say so themselves,
/// and browsers would make them as large as the box. They know the size of all
/// other pictures.
fn tiled(asset: &Asset, crop: [f32; 4]) -> String {
    let [left, top, right, bottom] = crop.map(f64::from);
    let own = asset
        .natural()
        .filter(|_| &*asset.mime == "image/svg+xml");
    own.map_or_else(String::new, |(w, h)| {
        let (w, h) = (f64::from(w) * (right - left), f64::from(h) * (bottom - top));
        format!(" 0 0 / {}px {}px", number(w), number(h))
    })
}

/// What the files of a kind of picture end with.
fn ending(mime: &str) -> &str {
    match mime {
        "image/jpeg" => "jpg",
        "image/svg+xml" => "svg",
        "image/x-icon" => "ico",
        mime => {
            // Nobody knows what a design from elsewhere has there.
            let own = mime.strip_prefix("image/");
            let is_word = |own: &&str| own.bytes().all(|letter| letter.is_ascii_alphanumeric());
            let own = own.filter(|own| !own.is_empty() && is_word(own));
            own.unwrap_or("png")
        }
    }
}

/// A gradient along a line, as a style sheet has it.
struct Way {
    /// Clockwise from the top.
    angle: f64,
    /// Where along the line of the style sheet the first and last colour are.
    from: f64,
    to: f64,
}

impl Way {
    fn gradient(&self, mut stops: Vec<(String, f64)>) -> String {
        for (_, at) in &mut stops {
            *at = (self.to - self.from).mul_add(*at, self.from);
        }
        let angle = number(self.angle);
        format!("linear-gradient({angle}deg, {})", listed(stops, percent))
    }
}

/// How a gradient between two points goes. `None` when they are the same.
///
/// How far along it is grows evenly across and down the box, also when it is
/// stretched over it. In a style sheet it runs through the middle, and starts
/// and ends where its first and last colour just reach the corners.
fn linear(ends: [[f32; 2]; 2], stretch: bool, (w, h): (f64, f64)) -> Option<Way> {
    let [[x, y], to] = ends.map(|end| end.map(f64::from));
    let (across, down) = (to[0] - x, to[1] - y);
    let (w, h) = (w.max(1e-3), h.max(1e-3));
    let (gx, gy, middle) = if stretch {
        let all = across.hypot(down).powi(2);
        let middle = (0.5 - x).mul_add(across, (0.5 - y) * down) / all;
        (across / w / all, down / h / all, middle)
    } else {
        let (across, down) = (across * w, down * h);
        let all = across.hypot(down).powi(2);
        let middle = ((0.5 - x) * w).mul_add(across, (0.5 - y) * h * down) / all;
        (across / all, down / all, middle)
    };
    let steep = gx.hypot(gy);
    if !steep.is_finite() || steep <= 0.0 {
        return None;
    }
    let (ux, uy) = (gx / steep, gy / steep);
    let length = (w * ux).abs() + (h * uy).abs();
    let place = |along: f64| 0.5 + (along - middle) / (steep * length);
    Some(Way {
        angle: ux.atan2(-uy).to_degrees().rem_euclid(360.0),
        from: place(0.0),
        to: place(1.0),
    })
}

/// How far the last ring of a gradient reaches, across and down. `None` when
/// the rings are turned, which no style sheet can say.
fn rings(size: [f32; 2], angle: f32, stretch: bool, (w, h): (f64, f64)) -> Option<String> {
    let [across, down] = size.map(|size| f64::from(size) / 2.0);
    let quarter = f64::from(angle).rem_euclid(180.0);
    let is_circle = !stretch && (across * w - down * h).abs() < 0.01;
    if quarter < 0.01 || quarter > 179.99 || is_circle {
        return Some(format!("{} {}", percent(across), percent(down)));
    }
    if (quarter - 90.0).abs() > 0.01 {
        return None;
    }
    Some(if stretch {
        format!("{} {}", percent(down), percent(across))
    } else {
        format!("{} {}", px(down * h), px(across * w))
    })
}

/// Colours with their places, which are left out when they are where they
/// would be anyway.
fn listed(stops: Vec<(String, f64)>, place: impl Fn(f64) -> String) -> String {
    #[expect(clippy::cast_precision_loss, reason = "nobody has that many colours")]
    let last = stops.len().saturating_sub(1).max(1) as f64;
    #[expect(clippy::cast_precision_loss, reason = "nobody has that many colours")]
    let is_even = stops
        .iter()
        .enumerate()
        .all(|(at, (_, own))| (own - at as f64 / last).abs() < 0.0005);
    let all = stops.into_iter().map(|(color, at)| {
        if is_even {
            color
        } else {
            format!("{color} {}", zero_with_unit(&place(at)))
        }
    });
    all.collect::<Vec<_>>().join(", ")
}

fn zero_with_unit(place: &str) -> String {
    if place == "0" {
        "0%".to_owned()
    } else {
        place.to_owned()
    }
}

#[cfg(test)]
#[path = "ink_tests.rs"]
mod tests;
