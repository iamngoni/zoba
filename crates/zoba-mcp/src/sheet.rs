//
//  Zoba
//  sheet.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Shows several pictures at once, with numbers to choose one by.

use serde_json::{Value as Json, json};
use zoba_doc::{At, Document, Draft};
use zoba_draw::{Format, Look, encode};
use zoba_file::{Asset, Id};
use zoba_view::{Studio, Subject, Views, Wish};

use crate::args::Answer;

/// How many there are next to each other.
const ACROSS: usize = 6;

/// How wide and high the place for each is.
const PLACE: (f64, f64) = (240.0, 170.0);

const GAP: f64 = 10.0;

/// How good it looks as a JPEG.
const QUALITY: u8 = 86;

/// Pictures in rows, as one picture. Each is as large as it fits into its
/// place, so that its shape can be seen too.
pub(crate) fn sheet(studio: &Studio, files: &[&[u8]]) -> Answer<(Vec<u8>, (u32, u32))> {
    let page = Id::from_hash("page");
    let mut draft = Draft::new(&Document::new("Sheet", Id::from_hash("sheet"), page));
    let mut assets = Vec::new();
    let mut places: Vec<Json> = Vec::new();
    for (at, file) in files.iter().enumerate() {
        let number = at + 1;
        let asset = Asset::from_picture(&number.to_string(), file.to_vec());
        let asset = asset.map_err(|error| error.to_string())?;
        places.push(json!({
            "type": "frame", "w": PLACE.0, "h": PLACE.1, "layout": "free",
            "fill": {"paint": "image", "asset": asset.id.as_str(), "fit": "contain"},
            "children": [{
                "type": "frame", "x": 6, "y": 6, "layout": "row", "padding": [3, 8],
                "radius": 6, "fill": "#15181D", "children": [{
                    "type": "text", "text": number.to_string(), "size": 15, "weight": 700,
                    "fill": "#FFFFFF",
                }],
            }],
        }));
        assets.push(asset);
    }
    let mut layer = json!({
        "type": "frame", "x": 0, "y": 0, "layout": "grid", "gap": GAP, "padding": GAP,
        "columns": files.len().clamp(1, ACROSS), "fill": "#DCE0E6", "children": places,
    });
    draft.stock(&mut layer, assets);
    let id = draft.insert_json(&page.into(), At::End, &layer);
    let id = id.map_err(|error| error.what)?;
    let doc = draft.finish().0;
    let wish = Wish {
        scale: Some(1.0),
        most: 4_000,
        ..Wish::default()
    };
    let view = Views::new(studio).of(&doc);
    let taken = view.picture(&Subject::Alone(vec![id.into()]), &wish, &Look::default());
    let image = taken.map_err(|error| error.to_string())?.image;
    let file = encode(&image, Format::Jpeg(QUALITY)).map_err(|error| error.to_string())?;
    let side = |side: i32| u32::try_from(side).unwrap_or_default();
    Ok((file, (side(image.width()), side(image.height()))))
}

#[cfg(test)]
#[path = "sheet_tests.rs"]
mod tests;
