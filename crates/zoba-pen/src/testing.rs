//
//  Zoba
//  testing.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Designs to bring in, written the way Pen writes them.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use serde_json::{Value as Json, json};
use zoba_doc::{Document, Node, Resolver};
use zoba_file::File;
use zoba_layout::testing::Plain;

use crate::{Fetch, Import, ids::zoba_id, import};

/// Files by name, instead of a folder.
#[derive(Debug, Default)]
pub(crate) struct Files(pub Vec<(&'static str, Vec<u8>)>);

impl Fetch for Files {
    fn fetch(&self, from: &str) -> Result<Vec<u8>, String> {
        let found = self.0.iter().find(|(name, _)| *name == from);
        found
            .map(|(_, bytes)| bytes.clone())
            .ok_or_else(|| "it isn't there".to_owned())
    }
}

/// A design with these nodes on its page.
pub(crate) fn design(children: Json) -> Json {
    json!({"version": "2.28", "children": children})
}

pub(crate) fn bring_with(design: &Json, files: &Files) -> Import {
    let bytes = design.to_string().into_bytes();
    import("Test", &bytes, files, &mut Plain::default()).unwrap()
}

/// Brings in a design with these nodes.
pub(crate) fn bring(children: Json) -> Import {
    bring_with(&design(children), &Files::default())
}

/// What a file has for the node with this ID in Pen, without its ID and what
/// it is in.
pub(crate) fn layer(file: &File, id: &str) -> Json {
    let layers = file.pages.iter().flat_map(|page| &page.layers);
    let layer = layers.into_iter().find(|layer| layer.id == zoba_id(id));
    let mut json = Json::Object(layer.unwrap().to_json());
    for key in ["layer", "in", "type"] {
        json.as_object_mut().unwrap().shift_remove(key);
    }
    json
}

/// What becomes of one node, and what the report says about it.
pub(crate) fn one(node: Json) -> (Json, Vec<String>) {
    let mut node = node;
    node["id"] = json!("one");
    let made = bring(json!([node]));
    let mut json = layer(&made.file, "one");
    let map = json.as_object_mut().unwrap();
    for plain in [("w", json!(0)), ("h", json!(0))] {
        // A node without a size is 0 by 0, which would be noise here.
        if map.get(plain.0) == Some(&plain.1) {
            map.shift_remove(plain.0);
        }
    }
    (json, notes(&made))
}

pub(crate) fn notes(made: &Import) -> Vec<String> {
    let notes = made.report.notes.iter();
    notes.map(ToString::to_string).collect()
}

/// Everything on the pages, laid out, once it is known that nothing is broken.
pub(crate) fn drawn(file: &File) -> Vec<Node> {
    let doc = Document::from_file(file.clone());
    doc.check().unwrap();
    let mut resolver = Resolver::new(&doc);
    let tops = doc.pages().iter();
    let tops: Vec<_> = tops
        .flat_map(|page| doc.children(&page.id.into()).to_vec())
        .collect();
    tops.into_iter()
        .filter_map(|top| {
            let mut node = resolver.resolve(top)?;
            zoba_layout::place(&mut node, &mut Plain::default());
            Some(node)
        })
        .collect()
}
