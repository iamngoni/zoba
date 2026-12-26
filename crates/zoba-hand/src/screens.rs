//
//  Zoba
//  screens.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Screens that come from elsewhere, such as web pages, beside those that a
//! page has already.

use serde_json::Value as Json;
use zoba_doc::{At, Document, Draft, EditError};
use zoba_file::{Asset, Id, JsonMap};
use zoba_view::{Room, Side, Studio, Views};

use crate::{acts::space_between, drag::neat};

/// A screen from elsewhere.
#[derive(Clone, Debug, Default)]
pub struct Screen {
    /// The layer, as designs have it.
    pub layer: JsonMap,
    /// The pictures it shows.
    pub assets: Vec<Asset>,
}

/// A design with some screens on one of its pages, and which layers they are.
/// They stand beside each other, in the first place that has room for all of
/// them. Without that page they are on the first one.
///
/// This lays the page out, so it takes a moment where that has much on it.
///
/// # Errors
///
/// Says what a layer has in it that no design can have.
pub fn with_screens(
    doc: &Document,
    studio: &Studio,
    page: Option<Id>,
    all: &[Screen],
) -> Result<(Document, Vec<Id>), EditError> {
    let page = page.and_then(|page| doc.page(page));
    let Some(page) = page.or(doc.pages().first()).map(|page| page.id) else {
        return Ok((doc.clone(), Vec::new()));
    };
    let views = Views::new(studio);
    let gap = space_between(&views.of(doc), page);
    let mut draft = Draft::new(doc);
    let mut made = Vec::new();
    for screen in all {
        let mut layer = Json::Object(screen.layer.clone());
        draft.stock(&mut layer, screen.assets.iter().cloned());
        made.push(draft.insert_json(&page.into(), At::End, &layer)?);
    }
    // Only now is it known how large they are.
    let view = views.of(draft.doc());
    let size = |id: &Id| {
        let own = view.top(*id);
        own.map_or((0.0, 0.0), |own| (own.node.rect.w, own.node.rect.h))
    };
    let sizes: Vec<(f64, f64)> = made.iter().map(size).collect();
    let wide: f64 = sizes.iter().map(|own| own.0 + gap).sum();
    let room = Room {
        w: (wide - gap).max(0.0),
        h: sizes.iter().map(|own| own.1).fold(0.0, f64::max),
        gap,
        side: Side::Right,
        near: None,
        moving: made.clone(),
    };
    let (mut x, y) = view.room(page, &room);
    for (id, (w, _)) in made.iter().zip(sizes) {
        let place = [("x".to_owned(), neat(x)), ("y".to_owned(), neat(y))];
        draft.update(&(*id).into(), &JsonMap::from_iter(place))?;
        x = (x + w + gap).round();
    }
    Ok((draft.finish().0, made))
}

#[cfg(test)]
#[path = "screens_tests.rs"]
mod tests;
