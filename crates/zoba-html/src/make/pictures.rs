//
//  Zoba
//  pictures.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The pictures of a page: files it shows, drawings that stand in it, and
//! pictures of what no layer can be.

use std::{
    collections::{BTreeSet, HashMap},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value as Json, json};
use zoba_doc::{Rect, css};
use zoba_file::{Asset, AssetData, Color, JsonMap};
use zoba_image::{Drawing, Pixels, data_in, layers_of, lighten, take_in};

use super::{Lens, Maker, icons, is_gone, paint, tone::recolor};
use crate::{
    piece::{Piece, What, same},
    read::Reading,
    tree::{Element, Source},
};

/// The most pixels a side of a picture needs. It may be shown larger than it
/// is on the page.
const SIDE: usize = 2_400;

/// The most pictures that are taken of things no layer can be. Each takes the
/// browser a moment.
const SHOTS: usize = 60;

/// How many files are read at once. Some take a while to be turned into a kind
/// that Zoba keeps.
const AT_ONCE: usize = 8;

/// How long the files that the browser doesn't have may take, all in all.
const COMING: Duration = Duration::from_secs(8);

/// The most layers of a drawing. One with more stays a picture.
const DRAWN: usize = 300;

/// How long to wait for the fonts of a drawing's words.
const PATIENCE: Duration = Duration::from_secs(10);

/// What a picture is called, from its address.
fn called(address: &str) -> String {
    if !address.starts_with("http") && !address.starts_with("file") {
        return "picture".to_owned();
    }
    // Some addresses only pass on another one: `/_next/image?url=%2Fcat.png`.
    let inner = address.split(['?', '&']).find_map(|part| {
        part.strip_prefix("url=")
            .or_else(|| part.strip_prefix("src="))
    });
    let own = decoded(inner.unwrap_or(address));
    let path = own.split(['?', '#']).next().unwrap_or_default();
    let file = path.trim_end_matches('/').rsplit('/').next();
    let file = file.unwrap_or_default();
    let name = file.rsplit_once('.').map_or(file, |(name, _)| name);
    // What builds add to a name says nothing: `hero-3f2a9c1b`, `hero.3f2a9c1b`.
    let name = name.split(['.', '@']).next().unwrap_or_default();
    let is_code = |own: &str| own.len() >= 8 && own.chars().all(|own| own.is_ascii_alphanumeric());
    let name = match name.rsplit_once(['-', '_']) {
        Some((name, end)) if is_code(end) && end.contains(|own: char| own.is_ascii_digit()) => name,
        _ => name,
    };
    if name.is_empty() {
        "picture".to_owned()
    } else {
        name.to_owned()
    }
}

/// An address without the signs that stand for others.
fn decoded(text: &str) -> String {
    let mut bytes = Vec::with_capacity(text.len());
    let own = text.as_bytes();
    let mut at = 0;
    while at < own.len() {
        let code = own.get(at + 1..at + 3).filter(|_| own[at] == b'%');
        let code = code.and_then(|code| std::str::from_utf8(code).ok());
        if let Some(byte) = code.and_then(|code| u8::from_str_radix(code, 16).ok()) {
            bytes.push(byte);
            at += 3;
        } else {
            bytes.push(own[at]);
            at += 1;
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Whether others could get a picture from this address as well.
fn is_public(address: &str) -> bool {
    let host = address
        .strip_prefix("https://")
        .or_else(|| address.strip_prefix("http://"))
        .and_then(|own| own.split(['/', ':', '?']).next());
    host.is_some_and(|host| {
        host.contains('.')
            && !host.ends_with(".local")
            && !host.starts_with(|own: char| own.is_ascii_digit())
    })
}

/// A colour as solid as another one was in a drawing.
fn as_solid(own: Color, before: Color) -> Color {
    let alpha = f64::from(own.a) * f64::from(before.a) / 255.0;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "from 0 to 255"
    )]
    own.with_alpha(alpha.round() as u8)
}

/// The picture behind an address, made ready to be kept.
fn ready(reading: &Reading<'_>, address: &str, most: Duration) -> Option<Asset> {
    // The rules of a page can keep it from reading what stands in an address,
    // though it may show it.
    let file = data_in(address).or_else(|| reading.file(address, most))?;
    let file = lighten(take_in(file).ok()?, SIDE);
    let mut asset = Asset::from_picture(&called(address), file).ok()?;
    if is_public(address) {
        let credit = json!({"credit": {"page": address}});
        asset.extra = credit.as_object().cloned().map(Arc::new);
    }
    Some(asset)
}

/// The addresses of the pictures that can be seen in an element.
fn addresses<'a>(own: &'a Element, to: &mut BTreeSet<&'a str>) {
    if is_gone(own) {
        return;
    }
    if own.style.is_seen() {
        to.extend(own.extra.picture.as_ref().map(|own| own.address.as_str()));
        for name in ["background-image", "mask-image", "list-style-image"] {
            let all = css::split(own.style.get(name), ',');
            to.extend(all.into_iter().filter_map(paint::address));
        }
    }
    for kid in own.elements() {
        addresses(kid, to);
    }
}

/// All pictures of a page by their addresses.
pub(super) fn gathered(reading: &Reading<'_>) -> HashMap<String, Option<Asset>> {
    let mut wanted = BTreeSet::new();
    addresses(&reading.root, &mut wanted);
    let wanted: Vec<&str> = wanted.into_iter().collect();
    let until = Instant::now() + COMING;
    let next = AtomicUsize::new(0);
    let found = Mutex::new(HashMap::new());
    let read = || {
        while let Some(address) = wanted.get(next.fetch_add(1, Ordering::Relaxed)) {
            let left = until.saturating_duration_since(Instant::now());
            let own = ready(reading, address, left);
            let mut found = found.lock().unwrap_or_else(PoisonError::into_inner);
            found.insert((*address).to_owned(), own);
        }
    };
    thread::scope(|scope| {
        for _ in 0..AT_ONCE.min(wanted.len()) {
            scope.spawn(read);
        }
    });
    found.into_inner().unwrap_or_else(PoisonError::into_inner)
}

impl Maker<'_> {
    /// Keeps something layers show, and gives its ID. What is there already is
    /// kept once.
    pub(super) fn keep(&mut self, asset: Asset) -> String {
        let known = |id: &zoba_file::AssetId| self.assets.iter().find(|own| own.id == *id);
        let asset = asset.among(known);
        let id = asset.id.to_string();
        if !self.assets.iter().any(|own| own.id == asset.id) {
            self.assets.push(asset);
        }
        id
    }

    /// The text of an SVG that is kept.
    pub(super) fn text_of(&self, asset: &str) -> Option<Arc<str>> {
        let own = self.assets.iter().find(|own| own.id.as_str() == asset)?;
        match &own.data {
            AssetData::Text(text) => Some(Arc::from(&**text)),
            _ => None,
        }
    }

    /// The picture behind an address, and its size. None when there is none.
    pub(super) fn asset(&mut self, address: &str) -> Option<(String, (f64, f64))> {
        if let Some(known) = self.pictures.get(address) {
            return known.clone();
        }
        let found = self.fetched(address);
        if found.is_none() {
            let short: String = address.chars().take(80).collect();
            self.note(&format!("the picture {short}, which didn't come"));
        }
        self.pictures.insert(address.to_owned(), found.clone());
        found
    }

    fn fetched(&mut self, address: &str) -> Option<(String, (f64, f64))> {
        let own = self.ready.remove(address);
        let asset = own.unwrap_or_else(|| ready(self.reading, address, COMING))?;
        let size = asset.size.map(|(w, h)| (f64::from(w), f64::from(h)));
        Some((self.keep(asset), size?))
    }

    /// A paint with a picture of an element as the browser draws it, and the
    /// part of its box that this is for. A bare one is without what is in it.
    pub(super) fn shot(&mut self, own: &Element, is_bare: bool) -> Option<(Json, Rect)> {
        let number = own.number?;
        if self.shots >= SHOTS {
            self.note("more pictures of moving or drawn parts than were taken");
            return None;
        }
        self.shots += 1;
        let (file, part) = self.reading.picture(number, is_bare)?;
        // Nothing to be seen needs no picture.
        let pixels = Pixels::read(&file).ok()?;
        if pixels.is_clear() {
            return None;
        }
        let asset = Asset::from_picture(&own.tag, lighten(file, SIDE * 2)).ok()?;
        let paint = json!({"paint": "image", "asset": self.keep(asset), "fit": "stretch"});
        let part = part.moved(own.rect.x, own.rect.y);
        Some((
            paint,
            if same(&part, &own.rect) {
                own.rect
            } else {
                part
            },
        ))
    }

    /// Something that only a picture shows as it is.
    pub(super) fn pictured(&mut self, own: &Element, lens: Lens, piece: &mut Piece) -> bool {
        let Some((fill, part)) = self.shot(own, false) else {
            return false;
        };
        piece.rect = lens.rect(&part);
        // How it blends with what is behind it is all that the picture hasn't.
        piece.keys.retain(|key, _| key == "blend");
        piece.set("type", "rect");
        piece.set("fill", fill);
        piece.what = What::Layer;
        piece.clips = false;
        true
    }

    /// An image of the page.
    pub(super) fn image(&mut self, own: &Element, source: &Source, piece: &mut Piece) -> bool {
        let Some((asset, natural)) = self.asset(&source.address) else {
            // What an image that isn't there leaves is only its frame.
            return !piece.keys.is_empty();
        };
        let style = &own.style;
        let room = own.room();
        let room = (room.w, room.h);
        // Of an SVG the browser knows how large it wants to be.
        let natural = if source.size[0] > 0.0 && source.size[1] > 0.0 {
            (source.size[0], source.size[1])
        } else {
            natural
        };
        let scaled = |by: f64| (natural.0 * by, natural.1 * by);
        let (across, down) = (room.0 / natural.0.max(1e-6), room.1 / natural.1.max(1e-6));
        let is_even = (across / down.max(1e-6) - 1.0).abs() < 0.02;
        let size = match style.get("object-fit") {
            "cover" => scaled(across.max(down)),
            "contain" => scaled(across.min(down)),
            "none" => natural,
            "scale-down" => scaled(across.min(down).min(1.0)),
            _ => room,
        };
        let at = paint::placed(style.get("object-position"), size, room);
        let covers = size.0 >= room.0 - 1.0 && size.1 >= room.1 - 1.0;
        let paint = if size == room && !is_even {
            json!({"paint": "image", "asset": asset, "fit": "stretch"})
        } else if covers {
            paint::shown(&asset, at, size, room)
        } else {
            json!({"paint": "image", "asset": asset, "fit": "contain"})
        };
        let fill = match piece.keys.shift_remove("fill") {
            None => paint,
            Some(Json::Array(mut all)) => {
                all.push(paint);
                Json::Array(all)
            }
            Some(one) => json!([one, paint]),
        };
        piece.set("type", "rect");
        piece.set("fill", fill);
        piece.what = What::Layer;
        piece.clips = false;
        true
    }

    /// An SVG that stands in the page, as layers.
    pub(super) fn svg(&mut self, own: &Element, svg: &str, lens: Lens, piece: &mut Piece) -> bool {
        let room = own.room();
        if room.w < 0.5 || room.h < 0.5 {
            return false;
        }
        let place = lens.rect(&room);
        let is_plain = piece.keys.is_empty();
        let is_square = (place.w - place.h).abs() < 0.5;
        if let Some(keys) = icons::known(own, svg).filter(|_| is_plain && is_square) {
            piece.keys = keys;
            piece.what = What::Layer;
            piece.rect = place;
            piece.clips = false;
            return true;
        }
        let Some(drawing) = self.drawing(svg, (place.w, place.h)) else {
            return self.pictured(own, lens, piece);
        };
        if drawing.count() == 0 {
            return false;
        }
        let mut inner = if drawing.count() > DRAWN {
            let Ok(asset) = Asset::from_picture("drawing.svg", svg.as_bytes().to_vec()) else {
                return false;
            };
            let asset = self.keep(asset);
            let mut inner = Piece::default();
            inner.set("type", "rect");
            inner.set(
                "fill",
                json!({"paint": "image", "asset": asset, "fit": "contain"}),
            );
            inner
        } else {
            let mut inner = Piece::default();
            let assets: Vec<Asset> = drawing.assets.clone();
            for asset in assets {
                self.keep(asset);
            }
            inner.keys = drawing.framed("");
            for key in ["name", "w", "h"] {
                inner.keys.shift_remove(key);
            }
            inner
        };
        inner.what = What::Layer;
        inner.rect = place;
        inner.paint = own.paint;
        if is_plain {
            piece.keys = inner.keys;
            piece.what = What::Layer;
            piece.rect = place;
            piece.clips = false;
        } else {
            piece.what = What::Holds(vec![inner]);
        }
        true
    }

    /// An SVG that a colour is seen through, which is how many icons are made.
    /// Says whether the element is one.
    pub(super) fn stencil(&mut self, own: &Element, lens: Lens, piece: &mut Piece) -> bool {
        self.stenciled(own, lens)
            .map(|(keys, place)| {
                piece
                    .keys
                    .retain(|key, _| matches!(key.as_str(), "opacity" | "blend"));
                piece.keys.extend(keys);
                piece.what = What::Layer;
                piece.rect = place;
                piece.clips = false;
            })
            .is_some()
    }

    fn stenciled(&mut self, own: &Element, lens: Lens) -> Option<(JsonMap, Rect)> {
        let style = &own.style;
        let is_empty = own.kids.is_empty()
            && own.extra.svg.is_none()
            && own.extra.picture.is_none()
            && !own.extra.shot
            && matches!(style.get("background-image"), "" | "none")
            && style.borders().iter().all(|own| *own <= 0.0);
        let color = style
            .color("background-color")
            .filter(|own| own.a > 0 && is_empty)?;
        let address = paint::address(style.get("mask-image"))?.to_owned();
        let (asset, natural) = self.asset(&address)?;
        let svg = self.text_of(&asset)?;
        let box_ = own.rect;
        let room = (box_.w, box_.h);
        let size = paint::drawn(style.get("mask-size"), Some(natural), room);
        let at = paint::placed(style.get("mask-position"), size, room);
        // One that is cut off or repeated isn't one drawing.
        let is_in = at.0 >= -1.0
            && at.1 >= -1.0
            && at.0 + size.0 <= room.0 + 1.0
            && at.1 + size.1 <= room.1 + 1.0;
        let is_once = size.0 * 2.0 > room.0 && size.1 * 2.0 > room.1;
        if !is_in || !(is_once || style.is("mask-repeat", "no-repeat")) {
            return None;
        }
        let place = lens.rect(&Rect::new(box_.x + at.0, box_.y + at.1, size.0, size.1));
        let is_square = (place.w - place.h).abs() < 0.5;
        if let Some(mut keys) = icons::known(own, &svg).filter(|_| is_square) {
            keys.insert("fill".to_owned(), json!(color.to_string()));
            return Some((keys, place));
        }
        let drawing = self.drawing(&svg, (place.w, place.h))?;
        if drawing.count() == 0 || drawing.count() > DRAWN || !drawing.assets.is_empty() {
            return None;
        }
        let mut keys = drawing.framed("");
        for key in ["name", "w", "h"] {
            keys.shift_remove(key);
        }
        recolor(
            &mut keys,
            &mut |before| as_solid(color, before),
            &mut |_| None,
        );
        Some((keys, place))
    }

    /// Reads an SVG into layers, once the fonts of its words are there.
    fn drawing(&self, svg: &str, room: (f64, f64)) -> Option<Drawing> {
        let fonts = &self.studio.stock().fonts;
        let until = Instant::now() + PATIENCE;
        loop {
            let before = fonts.version();
            let read =
                |artist: &mut zoba_draw::Artist| layers_of(svg.as_bytes(), Some(room), artist);
            let drawing = self.studio.draw(read).ok()?;
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() || !fonts.is_coming(drawing.families()) {
                return Some(drawing);
            }
            fonts.wait_past(before, left);
        }
    }

    /// The sign at the end of a list to choose from.
    pub(super) fn arrow(&self, own: &Element, lens: Lens) -> Piece {
        let room = own.rect;
        let side = 16.0_f64.min(room.h);
        let border = own.style.borders()[1];
        let place = Rect::new(
            room.right() - border - side - 6.0,
            room.y + (room.h - side) / 2.0,
            side,
            side,
        );
        let mut piece = Piece {
            what: What::Layer,
            rect: lens.rect(&place),
            paint: own.paint,
            ..Piece::default()
        };
        let color = own.style.color("color").unwrap_or_default();
        piece.set("type", "icon");
        piece.set("pack", "lucide");
        piece.set("icon", "chevron-down");
        piece.set("fill", color.to_string());
        piece
    }
}

#[cfg(test)]
#[path = "pictures_tests.rs"]
mod tests;
