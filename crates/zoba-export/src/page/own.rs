//
//  Zoba
//  own.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What layers say about themselves, for somebody who writes the page.
//!
//! The screen a layer is on is written as a whole, so that its styles are
//! right for the place it is in. Only its own are kept. A border is a border
//! here: whoever writes a page expects one, and not a shadow that looks the
//! same.

use std::fmt::Write as _;

use zoba_doc::{Node, expand};
use zoba_draw::Look;
use zoba_file::Path;
use zoba_view::{NoPicture, View};

use super::{
    Writer,
    element::{Element, Sheet},
    style::Style,
    vars::Vars,
    whole::Faces,
};
use crate::{
    CantMake,
    files::title,
    vars::{
        Tokens,
        css::{Flavour, Sheet as Variables},
    },
};

/// Layers whose own styles somebody asked for.
#[derive(Debug, Default)]
pub(super) struct Asked {
    /// Which.
    pub layers: Vec<Path>,
    /// What they say, as far as they were found.
    found: Vec<(Path, Style, Vec<Sheet>)>,
}

impl Asked {
    /// Whether somebody asked for this layer.
    pub fn has(&self, node: &Node) -> bool {
        self.layers.contains(&node.path)
    }

    /// Keeps what a layer says, when somebody asked for it.
    pub fn hear(&mut self, node: &Node, element: &Element) {
        if self.has(node) {
            let own = (
                node.path.clone(),
                element.style.clone(),
                element.sheets.clone(),
            );
            self.found.push(own);
        }
    }

    fn find(&self, layer: &Path) -> Option<&(Path, Style, Vec<Sheet>)> {
        self.found.iter().find(|(path, ..)| path == layer)
    }
}

/// The declarations of some layers, and what isn't quite as it is in the
/// design.
///
/// # Errors
///
/// When a layer isn't there or is hidden, or none of them says anything.
pub fn styles(
    view: &View,
    layers: &[Path],
    look: &Look<'_>,
) -> Result<(String, Vec<String>), CantMake> {
    if layers.is_empty() {
        return Err(CantMake::Nothing);
    }
    let missing = |layer: &Path| CantMake::Layer {
        called: view.doc().called(layer),
        why: NoPicture::NotThere(layer.clone()),
    };
    view.studio().draw(|artist| {
        let sheet = Variables::new(Tokens::new(view.doc()), Flavour::Plain);
        let mut writer = Writer::new(artist, *look, Vars::new(sheet));
        writer.asked.layers = layers.to_vec();
        for layer in layers {
            let laid = view.holder(layer).ok_or_else(|| missing(layer))?;
            if writer.asked.find(layer).is_none() {
                writer.faces = Faces::in_layer(&laid.node, writer.artist.fonts());
                let whole = expand(view.doc(), laid.node.path.first());
                writer.top(&laid.node, whole.as_ref());
            }
            if writer.asked.find(layer).is_none() {
                // It is a part of a drawing, and says something only when it
                // is by itself.
                let node = laid.find(layer).ok_or_else(|| missing(layer))?.node;
                let whole = expand(view.doc(), layer.first());
                let part = whole.as_ref().and_then(|whole| whole.find(layer));
                writer.top(node, part);
            }
        }
        let own = layers.iter().filter_map(|layer| {
            let (_, style, sheets) = writer.asked.find(layer)?;
            let text = declared(style, sheets);
            if layers.len() == 1 {
                return Some(text);
            }
            let name = title(view, layer).replace("*/", "* /");
            Some(format!("/* {name} */\n{text}"))
        });
        let text = own.collect::<Vec<_>>().join("\n");
        if text.is_empty() {
            return Err(CantMake::Nothing);
        }
        Ok((text, writer.notes))
    })
}

/// Declarations as they stand in a rule, with those of what lies over the
/// layer in rules inside it.
fn declared(style: &Style, sheets: &[Sheet]) -> String {
    let mut out = String::new();
    let mut put = |style: &Style, before: &str| {
        for (property, value) in style.iter() {
            if property == "backdrop-filter" {
                let _ = writeln!(out, "{before}-webkit-{property}: {value};");
            }
            let _ = writeln!(out, "{before}{property}: {value};");
        }
    };
    put(style, "");
    for sheet in sheets {
        let mut inner = String::new();
        for (property, value) in sheet.style.iter() {
            let _ = writeln!(inner, "  {property}: {value};");
        }
        let place = sheet.place.name();
        let _ = write!(out, "\n&::{place} {{\n{inner}}}\n");
    }
    out
}

#[cfg(test)]
#[path = "own_tests.rs"]
mod tests;
