//
//  Zoba
//  pictures.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What snippets do with pictures, SVGs and HTML.

use std::{fs, sync::Arc};

use serde_json::{Value as Json, json};
use zoba_file::{Asset, AssetData, AssetId, JsonMap, Key, Layer, PaintKind, Value};

use super::host::{Given, Hands, read_picture, said};
use crate::{
    args::{Answer, short},
    easel::is_address,
    html::WebPage,
};

/// An SVG, and what to call it when it doesn't say.
struct Source {
    name: String,
    bytes: Vec<u8>,
}

impl Source {
    fn of(asset: &Asset) -> Answer<Self> {
        match &asset.data {
            AssetData::Text(text) if &*asset.mime == "image/svg+xml" => Ok(Self {
                name: named(asset.id.name()),
                bytes: text.as_bytes().to_vec(),
            }),
            _ => Err(format!(
                "`{}` is {}, and only an SVG has layers",
                asset.id, asset.mime
            )),
        }
    }
}

/// A name for people, from that of a file.
fn named(file: &str) -> String {
    let stem = match file.rsplit_once('.') {
        Some((stem, ending)) if ending.len() <= 4 => stem,
        _ => file,
    };
    let words = stem.replace(['-', '_'], " ");
    let words = words.trim();
    let mut letters = words.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    let name: String = first.chain(letters).collect();
    if name.is_empty() {
        "Drawing".to_owned()
    } else {
        name
    }
}

/// The picture a layer is filled with.
pub(crate) fn picture_of(layer: &Layer) -> Option<AssetId> {
    let Some(Value::Paints(paints)) = layer.get(Key::Fill) else {
        return None;
    };
    paints.0.iter().find_map(|paint| match &paint.kind {
        PaintKind::Image { asset, .. } => Some(asset.clone()),
        _ => None,
    })
}

/// The size that was asked for, without the sides nobody said anything about.
fn room(keys: &mut JsonMap, who: &str) -> Answer<(Option<f64>, Option<f64>)> {
    let mut side = |names: [&str; 2]| {
        let own = names.iter().find_map(|own| keys.shift_remove(*own));
        match own.filter(|own| !own.is_null()) {
            None => Ok(None),
            Some(own) => match own.as_f64() {
                Some(own) if own > 0.0 => Ok(Some(own)),
                _ => Err(format!(
                    "{who} takes a size in numbers, such as {{w: 120}}, not {}",
                    short(&own)
                )),
            },
        }
    };
    Ok((side(["w", "width"])?, side(["h", "height"])?))
}

/// A layer for something that has to be fetched first. Nobody knows how large
/// that is.
fn from_the_web(
    wish: &Json,
    (w, h): (Option<f64>, Option<f64>),
    usual: (f64, f64),
    keys: JsonMap,
) -> Json {
    let ratio = usual.0 / usual.1;
    let (w, h) = match (w, h) {
        (Some(w), Some(h)) => (w, h),
        (Some(w), None) => (w, w / ratio),
        (None, Some(h)) => (h * ratio, h),
        (None, None) => usual,
    };
    let mut layer = JsonMap::from_iter([
        ("type".to_owned(), json!("rect")),
        ("name".to_owned(), json!("Picture")),
        ("w".to_owned(), json!(w)),
        ("h".to_owned(), json!(h)),
        ("fill".to_owned(), wish.clone()),
    ]);
    layer.extend(keys);
    Json::Object(layer)
}

impl Hands<'_> {
    /// A picture as a layer that can be put in: a rectangle that shows it.
    pub(super) fn picture(&mut self, mut given: Given) -> Answer<Json> {
        let from = given.text("a picture: a file, or an asset,")?;
        let mut keys = given.map()?;
        let room = room(&mut keys, "picture")?;
        if is_address(&from) {
            return Ok(from_the_web(
                &json!({"of": from}),
                room,
                (400.0, 300.0),
                keys,
            ));
        }
        let known = self.known(&from);
        let asset = match known.and_then(|id| self.draft.doc().asset(&id)) {
            Some(asset) => (**asset).clone(),
            None => read_picture(&self.agent.place(&from))?,
        };
        let (w, h) = asset.size.unwrap_or((300, 150));
        let (w, h) = (f64::from(w.max(1)), f64::from(h.max(1)));
        let size = match room {
            (Some(own), Some(other)) => (own, other),
            (Some(own), None) => (own, own * h / w),
            (None, Some(own)) => (own * w / h, own),
            (None, None) => (w, h),
        };
        let mut layer = json!({
            "type": "rect", "name": named(asset.id.name()),
            "w": size.0.round().max(1.0), "h": size.1.round().max(1.0),
            "fill": {"paint": "image", "asset": asset.id.as_str()},
        });
        self.draft.stock(&mut layer, [asset]);
        if let Json::Object(layer) = &mut layer {
            layer.extend(keys);
        }
        Ok(layer)
    }

    /// An SVG as a layer that can be put in: a frame with everything it draws.
    pub(super) fn svg(&mut self, mut given: Given) -> Answer<Json> {
        let from = given.text("an SVG: its text, a file, an asset or a layer that shows it,")?;
        let mut keys = given.map()?;
        let room = room(&mut keys, "svg")?;
        if is_address(&from) {
            return Ok(from_the_web(
                &json!({"trace": from}),
                room,
                (300.0, 300.0),
                keys,
            ));
        }
        let room = match room {
            (None, None) => None,
            (w, h) => Some((w.unwrap_or(f64::INFINITY), h.unwrap_or(f64::INFINITY))),
        };
        let source = self.source(&from)?;
        let drawing = self.agent.desk().drawing(&source.bytes, room);
        let drawing = drawing.map_err(|error| error.to_string())?;
        let mut layer =
            Json::Object(drawing.framed(drawing.title.as_ref().unwrap_or(&source.name)));
        self.draft.stock(&mut layer, drawing.assets);
        if let Json::Object(layer) = &mut layer {
            layer.extend(keys);
        }
        Ok(layer)
    }

    /// HTML as a layer that can be put in: a frame with everything it shows.
    pub(super) fn html(&mut self, mut given: Given) -> Answer<Json> {
        let from = given.text("HTML: its text, a file or an address,")?;
        let mut keys = given.map()?;
        let page = WebPage::take(from, self.agent.folder(), &mut keys)?;
        self.has_others |= !page.is_html();
        let mut known = self.stash.turned.iter();
        let made = if let Some((_, made)) = known.find(|(own, _)| *own == page) {
            Arc::clone(made)
        } else {
            let made = self.agent.desk().layers(&page);
            let made = Arc::new(made.map_err(|error| error.to_string())?);
            self.stash.turned.push((page, Arc::clone(&made)));
            made
        };
        self.notes.extend(made.notes.iter().cloned());
        Ok(self.landed(made.layer.clone(), &made.assets, keys))
    }

    /// A page that was turned into layers before the snippet began.
    pub(super) fn given(&mut self, mut given: Given) -> Answer<Json> {
        let at = given.any().as_u64().and_then(|at| usize::try_from(at).ok());
        let own = at.and_then(|at| self.stash.given.get(at)).cloned();
        let own = own.ok_or("there is nothing like that")?;
        self.notes.extend(own.notes);
        Ok(self.landed(own.layer, &own.assets, given.map()?))
    }

    /// A layer with its pictures in the design, and with what somebody says
    /// about it.
    fn landed(&mut self, mut layer: Json, assets: &[Asset], keys: JsonMap) -> Json {
        self.draft.stock(&mut layer, assets.iter().cloned());
        if let Json::Object(layer) = &mut layer {
            layer.extend(keys);
        }
        layer
    }

    fn source(&self, from: &str) -> Answer<Source> {
        if from.contains("<svg") {
            return Ok(Source {
                name: named(""),
                bytes: from.as_bytes().to_vec(),
            });
        }
        let doc = self.draft.doc();
        if let Some(asset) = self.known(from).and_then(|id| doc.asset(&id)) {
            return Source::of(asset);
        }
        if !from.contains(['.', '/'])
            && let Ok(path) = self.draft.find(from)
        {
            let part = self.draft.part(&path).map_err(said)?;
            let shown = picture_of(&part.layer).and_then(|id| doc.asset_anywhere(&id));
            let shown =
                shown.ok_or_else(|| format!("{} doesn't show an SVG", self.draft.called(&path)))?;
            return Source::of(shown);
        }
        let path = self.agent.place(from);
        let bytes = fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        Ok(Source {
            name: named(&name),
            bytes,
        })
    }
}

#[cfg(test)]
#[path = "pictures_tests.rs"]
mod tests;
