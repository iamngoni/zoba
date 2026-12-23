//
//  Zoba
//  refs.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What a design refers to that isn't there or doesn't work.

use std::{collections::HashMap, sync::Arc};

use zoba_doc::{FillKind, Fx, Node, Shape};
use zoba_draw::{Artist, ShaderError, find_icons, icon, shader_inputs};
use zoba_file::{Asset, AssetData, AssetId, Inputs, Name, Path};
use zoba_script::ScriptNoteKind;

use super::{Finding, Problem, Spot};
use crate::Laid;

/// How many other names are offered for one that isn't there.
const OFFERED: usize = 4;

type Takes = Result<Vec<Name>, ShaderError>;

pub(super) fn look(laid: &Laid, artist: &Artist, found: &mut Vec<Finding>) {
    let spot = |path: &Path| Spot {
        path: path.clone(),
        name: laid
            .find(path)
            .map_or_else(|| "".into(), |placed| placed.node.name.clone()),
    };
    for trouble in &laid.troubles {
        found.push(Finding {
            places: vec![spot(&trouble.path)],
            problem: Problem::Reference(trouble.kind.clone()),
        });
    }
    for note in &laid.notes {
        let problem = match &note.kind {
            ScriptNoteKind::Broken(error) => Problem::Script(error.clone()),
            ScriptNoteKind::Odd(what) => Problem::OddScript(what.clone()),
            ScriptNoteKind::Wrote(_) => continue,
        };
        found.push(Finding {
            places: vec![spot(&note.path)],
            problem,
        });
    }
    let fonts = artist.fonts();
    let missing: Vec<&Arc<str>> = laid
        .families
        .iter()
        .filter(|family| !fonts.has(family))
        .collect();
    let mut shaders = HashMap::new();
    laid.node.walk(&mut |node| {
        if let Shape::Icon(own) = &node.shape
            && icon(own.pack, &own.name).is_none()
        {
            let like = find_icons(&own.name, Some(own.pack), OFFERED);
            let problem = Problem::Icon {
                pack: own.pack,
                name: own.name.clone(),
                like: like.into_iter().map(|icon| icon.name).collect(),
            };
            found.push(Finding::new(node, problem));
        }
        if let Shape::Text(words) = &node.shape {
            for font in &missing {
                if words.runs.iter().any(|run| run.style.font == **font) {
                    found.push(Finding::new(node, Problem::Font(Arc::clone(font))));
                }
            }
        }
        for (asset, inputs) in shaders_of(node) {
            let takes = shaders.entry(asset.id.clone()).or_insert_with(|| {
                let AssetData::Text(source) = &asset.data else {
                    return Ok(Vec::new());
                };
                let inputs = shader_inputs(source)?;
                Ok(inputs.into_iter().map(|input| input.name).collect())
            });
            found.extend(
                shader(&asset.id, takes, inputs)
                    .into_iter()
                    .map(|problem| Finding::new(node, problem)),
            );
        }
    });
}

/// The shaders a layer is painted and finished with, and what it gives them.
fn shaders_of(node: &Node) -> Vec<(&Arc<Asset>, &Inputs)> {
    let own = node.fills.iter();
    let borders = node.borders.iter().flat_map(|border| &border.fills);
    let words = match &node.shape {
        Shape::Text(words) => &words.runs[..],
        _ => &[],
    };
    let words = words.iter().flat_map(|run| run.style.fills.iter());
    let fills = own.chain(borders).chain(words);
    let fills = fills.filter_map(|fill| match &fill.kind {
        FillKind::Shader { asset, inputs, .. } => Some((asset, &**inputs)),
        _ => None,
    });
    let effects = node.effects.iter().filter_map(|effect| match effect {
        Fx::Shader { asset, inputs, .. } => Some((asset, &**inputs)),
        _ => None,
    });
    fills.chain(effects).collect()
}

fn shader(asset: &AssetId, takes: &Takes, inputs: &Inputs) -> Vec<Problem> {
    match takes {
        Err(error) => vec![Problem::Shader {
            asset: asset.clone(),
            error: error.clone(),
        }],
        Ok(takes) => inputs
            .keys()
            .filter(|name| !takes.contains(name))
            .map(|name| Problem::ShaderInput {
                asset: asset.clone(),
                name: name.clone(),
                takes: takes.clone(),
            })
            .collect(),
    }
}

#[cfg(test)]
#[path = "refs_tests.rs"]
mod tests;
