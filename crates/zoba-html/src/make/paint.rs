//
//  Zoba
//  paint.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What lies under the content of an element: colours, gradients and pictures.

use std::{borrow::Cow, fmt::Write as _};

use serde_json::{Value as Json, json};
use zoba_doc::{
    Rect,
    css::{self, Along},
};
use zoba_file::{Asset, Color, sized_svg};

use super::{
    Lens, Maker,
    corners::Corners,
    look::layer,
    pictures::{Kept, Natural},
};
use crate::{
    order::ROOM,
    piece::{Piece, number, paints},
    read::Part,
    style::SIDES,
    tree::Element,
};

/// The longest SVG that is written into another one to be repeated.
const TILED: usize = 40_000;

/// What an element's background comes to.
#[derive(Debug, Default)]
pub(crate) struct Ground {
    /// The paints of its box, the lowest first.
    pub fills: Vec<Json>,
    /// Pictures that only cover a part of it.
    pub parts: Vec<Piece>,
    /// The paints that only its letters show.
    pub letters: Vec<Json>,
    /// What its border shows, where that isn't a colour.
    pub border: Option<Json>,
    /// Its corners, where they aren't round.
    pub oval: Option<Corners>,
    /// What lies over its content.
    pub over: Option<Piece>,
}

impl Ground {
    /// Adds a picture that only covers a part of the box.
    pub(super) fn put(&mut self, own: &Element, paint: Json, rect: Rect) {
        let mut part = layer(own, "rect", "Background", rect);
        // Later ones lie on top, and borders over all of them.
        let count = i64::try_from(self.parts.len()).unwrap_or(0);
        part.paint += (count + 1).min(ROOM / 2 - 1);
        part.set("fill", paint);
        self.parts.push(part);
    }

    /// Makes the paints of a box a layer of their own, where they end before
    /// its edge and one can see that: under a border that lets them through,
    /// or where the padding begins.
    fn inset(&mut self, own: &Element, clip: &str, lens: Lens) {
        let style = &own.style;
        let (borders, padding) = (style.borders(), style.padding());
        let is_open = SIDES.iter().zip(borders).any(|(side, width)| {
            let color = style.color(&format!("border-{side}-color"));
            let is_whole = style.is(&format!("border-{side}-style"), "solid");
            width > 0.0 && !(is_whole && color.is_some_and(|own| own.a == u8::MAX))
        });
        let by: [f64; 4] = match clip {
            "padding-box" if is_open => borders,
            "content-box" => std::array::from_fn(|at| borders[at] + padding[at]),
            _ => return,
        };
        let is_plain = |own: &Json| own.is_string() || own.get("stops").is_some();
        let is_all = by.iter().all(|own| *own <= 0.0);
        if is_all || self.fills.is_empty() || !self.fills.iter().all(is_plain) {
            return;
        }
        let rect = Rect::new(
            own.rect.x + by[3],
            own.rect.y + by[0],
            (own.rect.w - by[1] - by[3]).max(0.0),
            (own.rect.h - by[0] - by[2]).max(0.0),
        );
        let place = shares(&own.rect, &rect);
        let fills = std::mem::take(&mut self.fills);
        let refitted = |own: Json| {
            if own.is_object() {
                refit(own, &place)
            } else {
                own
            }
        };
        let fills: Vec<Json> = fills.into_iter().map(refitted).collect();
        let mut part = layer(own, "rect", "Background", lens.rect(&rect));
        part.set("fill", paints(fills));
        let least = by.into_iter().fold(f64::MAX, f64::min);
        let corners = Corners::of(style, &own.rect).grown(-least);
        let radius = corners.json(&rect, lens.scale);
        part.keys
            .extend(radius.map(|own| ("radius".to_owned(), own)));
        self.parts.insert(0, part);
    }
}

/// One of the pictures or gradients of a background.
struct Sheet<'a> {
    image: &'a str,
    size: &'a str,
    position: &'a str,
    repeat: &'a str,
    origin: &'a str,
    clip: &'a str,
}

/// The value for one of several backgrounds. When there are too few, they
/// start again.
fn nth<'a>(all: &[&'a str], at: usize) -> &'a str {
    let count = all.len().max(1);
    all.get(at % count).copied().unwrap_or("")
}

/// The address in `url("…")`, if there is nothing beside it.
pub(crate) fn address(text: &str) -> Option<Cow<'_, str>> {
    let own = text.trim().strip_prefix("url(")?.strip_suffix(')')?;
    let own = match own.chars().next() {
        Some(mark @ ('"' | '\'')) => own.strip_prefix(mark)?.strip_suffix(mark)?,
        _ => own,
    };
    Some(if own.contains('\\') {
        Cow::Owned(unescaped(own))
    } else {
        Cow::Borrowed(own)
    })
}

/// The words of a string in CSS, where a quote is `\"` and any other letter
/// may be its number, such as `\2014`.
fn unescaped(text: &str) -> String {
    let mut own = String::with_capacity(text.len());
    let mut rest = text.chars().peekable();
    while let Some(letter) = rest.next() {
        if letter != '\\' {
            own.push(letter);
            continue;
        }
        let mut number = String::new();
        while number.len() < 6
            && let Some(digit) = rest.next_if(char::is_ascii_hexdigit)
        {
            number.push(digit);
        }
        if number.is_empty() {
            // A line may go on in the next one.
            own.extend(rest.next().filter(|own| *own != '\n'));
            continue;
        }
        rest.next_if(char::is_ascii_whitespace);
        let found = u32::from_str_radix(&number, 16);
        let found = found.ok().and_then(char::from_u32);
        own.push(found.unwrap_or(char::REPLACEMENT_CHARACTER));
    }
    own
}

/// The same paint for a box that holds the one it was made for: `inner` is
/// where that is in it, in shares of the box.
pub(crate) fn refit(mut paint: Json, inner: &Rect) -> Json {
    let place = |own: &Json| {
        let at = |axis: usize| own[axis].as_f64().unwrap_or(0.0);
        json!([inner.x + at(0) * inner.w, inner.y + at(1) * inner.h])
    };
    for key in ["from", "to", "at"] {
        if let Some(own) = paint.get_mut(key) {
            *own = place(own);
        }
    }
    if let Some(own) = paint.get_mut("size") {
        let side = |at: usize| own[at].as_f64().unwrap_or(0.0);
        *own = json!([side(0) * inner.w, side(1) * inner.h]);
    }
    paint
}

/// Where a box is in another, in shares of that.
pub(crate) fn shares(inner: &Rect, outer: &Rect) -> Rect {
    let (w, h) = (outer.w.max(1e-6), outer.h.max(1e-6));
    Rect::new(
        (inner.x - outer.x) / w,
        (inner.y - outer.y) / h,
        inner.w / w,
        inner.h / h,
    )
}

/// How large a picture is drawn in some room.
pub(super) fn drawn(size: &str, natural: Option<&Natural>, room: (f64, f64)) -> (f64, f64) {
    let (nw, nh) = natural.map_or(room, |own| own.size);
    let fitted = |by: f64| (nw * by, nh * by);
    let (across, down) = (room.0 / nw.max(1e-6), room.1 / nh.max(1e-6));
    match size.trim() {
        "cover" => fitted(across.max(down)),
        "contain" => fitted(across.min(down)),
        "auto" | "auto auto" | "" if natural.is_some_and(|own| own.is_loose) => {
            fitted(across.min(down))
        }
        "auto" | "auto auto" | "" => (nw, nh),
        size => {
            let mut sides = css::split(size, ' ').into_iter();
            let side = |own: Option<&str>, whole: f64| {
                let own = own.filter(|own| *own != "auto");
                own.and_then(Along::read).map(|own| own.pixels(whole))
            };
            let w = side(sides.next(), room.0);
            let h = side(sides.next(), room.1);
            match (w, h) {
                (Some(w), Some(h)) => (w, h),
                (Some(w), None) if natural.is_some() => (w, w * nh / nw.max(1e-6)),
                (None, Some(h)) if natural.is_some() => (h * nw / nh.max(1e-6), h),
                (w, h) => (w.unwrap_or(room.0), h.unwrap_or(room.1)),
            }
        }
    }
}

/// Where something this large goes in some room.
pub(crate) fn placed(position: &str, size: (f64, f64), room: (f64, f64)) -> (f64, f64) {
    let mut sides = css::split(position, ' ').into_iter();
    let mut side = |size: f64, room: f64| {
        let own = sides.next().and_then(Along::read);
        own.map_or((room - size) / 2.0, |own| own.pixels(room - size))
    };
    (side(size.0, room.0), side(size.1, room.1))
}

/// Whether something this large fills all of some room.
pub(super) fn covers(at: (f64, f64), size: (f64, f64), room: (f64, f64)) -> bool {
    at.0 <= 1.0 && at.1 <= 1.0 && at.0 + size.0 >= room.0 - 1.0 && at.1 + size.1 >= room.1 - 1.0
}

/// Which part of a picture some room shows, when the picture covers it: left,
/// top, right and bottom, in shares of the picture.
pub(crate) fn crop(at: (f64, f64), size: (f64, f64), room: (f64, f64)) -> [f64; 4] {
    let share = |from: f64, whole: f64| (from / whole.max(1e-6)).clamp(0.0, 1.0);
    [
        share(-at.0, size.0),
        share(-at.1, size.1),
        share(room.0 - at.0, size.0),
        share(room.1 - at.1, size.1),
    ]
}

/// How a picture of some size that is drawn in a place shows in a box, as the
/// keys of its paint.
pub(crate) fn shown(asset: &str, at: (f64, f64), size: (f64, f64), room: (f64, f64)) -> Json {
    let part = crop(at, size, room);
    let is_whole = part
        .iter()
        .zip([0.0, 0.0, 1.0, 1.0])
        .all(|(own, all)| (own - all).abs() < 0.004);
    let is_middle = (part[0] - (1.0 - part[2])).abs() < 0.006
        && (part[1] - (1.0 - part[3])).abs() < 0.006
        && (part[0] < 0.004 || part[1] < 0.004);
    if is_whole || is_middle {
        return json!({"paint": "image", "asset": asset, "fit": "cover"});
    }
    let part = part.map(|own| (own * 1e4).round() / 1e4);
    json!({"paint": "image", "asset": asset, "fit": "cover", "crop": part})
}

/// How something repeats: across, and down.
fn repeats(own: &str) -> (bool, bool) {
    match own {
        "repeat-x" => (true, false),
        "repeat-y" => (false, true),
        "no-repeat" => (false, false),
        own => {
            let mut words = own.split(' ').map(|own| own != "no-repeat");
            let across = words.next().unwrap_or(true);
            (across, words.next().unwrap_or(across))
        }
    }
}

/// An SVG that shows the same in a tile as large as `size`, which starts
/// `offset` further on. What reaches over one side comes in at the other.
fn shifted(inside: &str, size: (f64, f64), offset: (f64, f64)) -> String {
    let (w, h) = size;
    let mut copies = String::new();
    let places = |offset: f64, size: f64| {
        if offset > 0.0 {
            vec![offset, offset - size]
        } else {
            vec![0.0]
        }
    };
    for y in places(offset.1, h) {
        for x in places(offset.0, w) {
            let _ = write!(copies, "<g transform=\"translate({x} {y})\">{inside}</g>");
        }
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" \
         width=\"{w}\" height=\"{h}\">{copies}</svg>"
    )
}

/// How far a tile that starts at `at` reaches into the first one of a box.
fn over(at: f64, size: f64) -> f64 {
    let own = at.rem_euclid(size);
    if own < 0.02 || size - own < 0.02 {
        0.0
    } else {
        own
    }
}

/// A gradient as the inside of an SVG as large as one of its tiles. None for
/// those that go around a point, which SVGs don't have.
fn tile(paint: &Json, (w, h): (f64, f64)) -> Option<String> {
    let at = |key: &str, axis: usize| paint[key][axis].as_f64().unwrap_or(0.0);
    let mut stops = String::new();
    for stop in paint["stops"].as_array()? {
        let color: Color = stop[0].as_str()?.parse().ok()?;
        let place = stop[1].as_f64()?.clamp(0.0, 1.0);
        let solid = color.with_alpha(255);
        let _ = write!(
            stops,
            "<stop offset=\"{place}\" stop-color=\"{solid}\" stop-opacity=\"{}\"/>",
            color.alpha()
        );
    }
    let gradient = match paint["paint"].as_str()? {
        "linear" => format!(
            "<linearGradient id=\"a\" gradientUnits=\"userSpaceOnUse\" x1=\"{}\" y1=\"{}\" \
             x2=\"{}\" y2=\"{}\">{stops}</linearGradient>",
            at("from", 0) * w,
            at("from", 1) * h,
            at("to", 0) * w,
            at("to", 1) * h
        ),
        "radial" => format!(
            "<radialGradient id=\"a\" gradientUnits=\"userSpaceOnUse\" cx=\"0\" cy=\"0\" r=\"1\" \
             gradientTransform=\"translate({} {}) scale({} {})\">{stops}</radialGradient>",
            at("at", 0) * w,
            at("at", 1) * h,
            at("size", 0) * w / 2.0,
            at("size", 1) * h / 2.0
        ),
        _ => return None,
    };
    Some(format!(
        "<defs>{gradient}</defs><rect width=\"{w}\" height=\"{h}\" fill=\"url(#a)\"/>"
    ))
}

impl Maker<'_> {
    /// What is under the content of an element that is `rect` large on the
    /// page.
    pub(super) fn ground(&mut self, own: &Element, lens: Lens) -> Ground {
        let style = &own.style;
        let mut ground = Ground::default();
        let color = style.color("background-color").filter(|own| own.a > 0);
        let list = |name: &str| css::split(style.get(name), ',');
        let images = list("background-image");
        let (sizes, places) = (list("background-size"), list("background-position"));
        let (repeats, origins) = (list("background-repeat"), list("background-origin"));
        let clips = list("background-clip");
        let blends = list("background-blend-mode");
        // The colour is cut off with the lowest picture.
        let last = nth(&clips, images.len().max(1) - 1);
        if let Some(color) = color {
            let color = json!(color.to_string());
            if last == "text" {
                ground.letters.push(color);
            } else {
                ground.fills.push(color);
            }
        }
        // A border can show a gradient only as a second background, under a
        // first one that ends where the border begins.
        let count = images.len();
        let is_clear = |side: &str| {
            let color = style.color(&format!("border-{side}-color"));
            color.is_some_and(|own| own.a == 0)
        };
        let is_ring = count > 1
            && nth(&clips, count - 1) == "border-box"
            && nth(&clips, count - 2) == "padding-box"
            && style.borders().iter().any(|own| *own > 0.0)
            && SIDES.iter().all(|side| is_clear(side));
        for at in (0..count).rev() {
            if is_ring && at == count - 1 {
                ground.border = css::gradient(images[at], (own.rect.w, own.rect.h));
                if ground.border.is_some() {
                    continue;
                }
            }
            let sheet = Sheet {
                image: images[at],
                size: nth(&sizes, at),
                position: nth(&places, at),
                repeat: nth(&repeats, at),
                origin: nth(&origins, at),
                clip: nth(&clips, at),
            };
            if sheet.image != "none" {
                let before = ground.fills.len();
                self.sheet(own, &sheet, lens, &mut ground);
                let blend = nth(&blends, at);
                if !matches!(blend, "" | "normal") {
                    for own in ground.fills.iter_mut().skip(before) {
                        own["blend"] = json!(blend);
                    }
                }
            }
        }
        if ground.border.is_none() {
            ground.inset(own, last, lens);
        }
        ground
    }

    /// One of several masks, as if it was a background: its picture, size,
    /// place, how it repeats and what it starts from are lists.
    pub(super) fn layer_of(
        &mut self,
        own: &Element,
        lists: &[String; 5],
        at: usize,
        lens: Lens,
        ground: &mut Ground,
    ) {
        let [image, size, position, repeat, origin] =
            lists.each_ref().map(|own| nth(&css::split(own, ','), at));
        let sheet = Sheet {
            image,
            size,
            position,
            repeat,
            origin,
            clip: "",
        };
        if sheet.image != "none" {
            self.sheet(own, &sheet, lens, ground);
        }
    }

    fn sheet(&mut self, own: &Element, sheet: &Sheet<'_>, lens: Lens, ground: &mut Ground) {
        let border = own.style.borders();
        let area = match sheet.origin {
            "border-box" => own.rect,
            "content-box" => own.room(),
            _ => Rect::new(
                own.rect.x + border[3],
                own.rect.y + border[0],
                own.rect.w - border[1] - border[3],
                own.rect.h - border[0] - border[2],
            ),
        };
        let room = (area.w, area.h);
        if room.0 < 0.5 || room.1 < 0.5 {
            return;
        }
        let picture = address(sheet.image).map(|own| self.asset(&own));
        if let Some(None) = picture {
            return;
        }
        let picture = picture.flatten();
        let natural = picture.as_ref().map(|own| &own.natural);
        let whole = drawn(sheet.size, natural, room);
        if whole.0 < 0.1 || whole.1 < 0.1 {
            return;
        }
        let first = placed(sheet.position, whole, room);
        let (at, size) = natural.map_or((first, whole), |own| own.seen(first, whole));
        let covers = covers(at, size, room);
        let paint = match &picture {
            Some(own) => Some(shown(&own.id, at, size, room)),
            None => css::gradient(sheet.image, size),
        };
        let Some(paint) = paint else {
            self.note("a background that no layer has a paint for");
            return;
        };
        if covers {
            // One larger than the box only shows a part of itself there. A thin
            // border makes no difference one can see, but to stripes.
            let place = Rect::new(area.x + at.0, area.y + at.1, size.0, size.1);
            let is_plain = paint["stops"].as_array().is_none_or(|own| own.len() < 6);
            let near = if is_plain { 4.0 } else { 0.01 };
            let sides = |own: &Rect| [own.x, own.y, own.right(), own.bottom()];
            let mut both = sides(&place).into_iter().zip(sides(&own.rect));
            let is_same = picture.is_some() || both.all(|(a, b)| (a - b).abs() < near);
            let paint = if is_same {
                paint
            } else {
                refit(paint, &shares(&place, &own.rect))
            };
            if sheet.clip == "text" {
                ground.letters.push(paint);
            } else {
                ground.fills.push(paint);
            }
            return;
        }
        // One that has the whole box to itself isn't seen again.
        let is_once = self::covers(first, whole, room);
        let (across, down) = if is_once {
            (false, false)
        } else {
            repeats(sheet.repeat)
        };
        if !across && !down {
            let place = Rect::new(area.x + at.0, area.y + at.1, size.0, size.1);
            let seen = Rect::new(
                place.x.max(own.rect.x),
                place.y.max(own.rect.y),
                place.right().min(own.rect.right()) - place.x.max(own.rect.x),
                place.bottom().min(own.rect.bottom()) - place.y.max(own.rect.y),
            );
            if seen.w < 0.5 || seen.h < 0.5 {
                return;
            }
            let inside = shares(&place, &seen);
            let paint = match &picture {
                Some(own) => {
                    let at = (place.x - seen.x, place.y - seen.y);
                    shown(&own.id, at, size, (seen.w, seen.h))
                }
                None => refit(paint, &inside),
            };
            ground.put(own, paint, lens.rect(&seen));
            return;
        }
        // One that repeats only one way is a strip across the box.
        let place = Rect::new(area.x + first.0, area.y + first.1, whole.0, whole.1);
        let mut strip = own.rect;
        if !across {
            strip.x = place.x.max(own.rect.x);
            strip.w = (place.right().min(own.rect.right()) - strip.x).max(0.0);
        }
        if !down {
            strip.y = place.y.max(own.rect.y);
            strip.h = (place.bottom().min(own.rect.bottom()) - strip.y).max(0.0);
        }
        let offset = (
            over(place.x - strip.x, whole.0),
            over(place.y - strip.y, whole.1),
        );
        let Some(paint) = self.repeated(picture.as_ref(), &paint, whole, offset) else {
            // What nothing else can be becomes a picture of the whole box.
            match self.shot(own, Part::Box) {
                Some((paint, part)) if part == own.rect => ground.fills.push(paint),
                Some((paint, part)) => ground.put(own, paint, lens.rect(&part)),
                None => {}
            }
            return;
        };
        if across && down {
            ground.fills.push(paint);
        } else if strip.w >= 0.5 && strip.h >= 0.5 {
            ground.put(own, paint, lens.rect(&strip));
        }
    }

    /// A paint that shows the same small picture again and again. The first one
    /// that is whole starts `offset` into the box.
    fn repeated(
        &mut self,
        picture: Option<&Kept>,
        paint: &Json,
        size: (f64, f64),
        offset: (f64, f64),
    ) -> Option<Json> {
        let tiled = |asset: &str| json!({"paint": "image", "asset": asset, "fit": "tile"});
        let inside = if let Some(Kept { id, natural }) = picture {
            let own = natural.size;
            let is_natural = (own.0 - size.0).abs() < 1.0 && (own.1 - size.1).abs() < 1.0;
            if is_natural && offset == (0.0, 0.0) {
                return Some(tiled(id));
            }
            let svg = self.text_of(id).filter(|own| own.len() < TILED)?;
            sized_svg(&svg, own, size)?
        } else {
            tile(paint, size)?
        };
        let svg = shifted(&inside, size, offset);
        let mut tile = Asset::text("pattern.svg", "image/svg+xml", &svg);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a small size above zero"
        )]
        let side = |own: f64| own.round().max(1.0) as u32;
        tile.size = Some((side(size.0), side(size.1)));
        Some(tiled(&self.keep(tile)))
    }
}

/// The widths of a border, as one number where they are the same.
pub(super) fn wide(widths: [f64; 4]) -> Json {
    if widths.iter().all(|own| (own - widths[0]).abs() < 0.01) {
        number(widths[0])
    } else {
        json!(widths.map(number))
    }
}

#[cfg(test)]
#[path = "paint_tests.rs"]
mod tests;
