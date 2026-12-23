//
//  Zoba
//  script.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns what one of Pen's scripts draws into layers.
//!
//! A script gives nodes the way they are in a `.pen` file, so they go through
//! everything a file does.

use std::collections::HashMap;

use serde_json::{Value as Json, json};
use zoba_file::{JsonMap, PageLines, Var};
use zoba_layout::Measure;

use crate::{Fetch, Report, build, read::Pen, world::World};

/// The deepest nodes that are looked through for IDs. Any deeper ones are
/// left out later.
const DEEPEST: usize = 200;

/// What a script drew.
#[derive(Debug)]
pub struct Drawn {
    /// The layers, on a page of their own.
    pub page: PageLines,
    /// Variables the layers follow: the ones that were given, and others made
    /// from them.
    pub vars: Vec<Var>,
    /// What came out different.
    pub report: Report,
}

/// A script can't bring files along.
struct NoFiles;

impl Fetch for NoFiles {
    fn fetch(&self, _: &str) -> Result<Vec<u8>, String> {
        Err("a script can't bring in files of its own".to_owned())
    }
}

/// Turns what one of Pen's scripts returned into layers. `None` when it isn't
/// a node or a list of them.
///
/// Every layer gets an ID that starts from `seed`, so the same script gives
/// the same IDs each time, and different ones from any other. `variables` has
/// the ones the nodes follow, as a `.pen` file writes them.
pub fn drawn(
    nodes: Json,
    seed: &str,
    variables: &JsonMap,
    measure: &mut dyn Measure,
) -> Option<Drawn> {
    let mut nodes = match nodes {
        Json::Array(nodes) => nodes,
        node @ Json::Object(_) => vec![node],
        Json::Null => Vec::new(),
        _ => return None,
    };
    let mut names = Names {
        seed,
        count: 0,
        own: HashMap::new(),
    };
    names.give(&mut nodes, 0);
    names.follow(&mut nodes, 0);
    let page = json!({"type": "page", "id": format!("{seed}/page"), "children": nodes});
    let pen = Pen::from_json(json!({"variables": variables, "children": [page]})).ok()?;
    let mut report = Report::default();
    let mut world = World::open(pen, &NoFiles, &mut report);
    world.is_whole = false;
    let (_, file) = build("", &world, &NoFiles, measure, &mut report)
        .into_iter()
        .next()?;
    Some(Drawn {
        page: file.pages.into_iter().next()?,
        vars: file.vars,
        report,
    })
}

/// Gives nodes IDs that nothing else in a design has.
struct Names<'s> {
    seed: &'s str,
    count: usize,
    /// The new ID of every node that came with one.
    own: HashMap<String, String>,
}

impl Names<'_> {
    fn give(&mut self, nodes: &mut [Json], depth: usize) {
        for node in nodes.iter_mut().filter_map(Json::as_object_mut) {
            self.count += 1;
            let new = format!("{}/{}", self.seed, self.count);
            if let Some(Json::String(old)) = node.insert("id".to_owned(), json!(new)) {
                self.own.insert(old, new);
            }
            if depth < DEEPEST
                && let Some(Json::Array(children)) = node.get_mut("children")
            {
                self.give(children, depth + 1);
            }
        }
    }

    /// Points nodes that show another one at its new ID.
    fn follow(&self, nodes: &mut [Json], depth: usize) {
        for node in nodes.iter_mut().filter_map(Json::as_object_mut) {
            if let Some(Json::String(of)) = node.get_mut("ref")
                && let Some(new) = self.own.get(of)
            {
                of.clone_from(new);
            }
            if depth < DEEPEST
                && let Some(Json::Array(children)) = node.get_mut("children")
            {
                self.follow(children, depth + 1);
            }
        }
    }
}

#[cfg(test)]
#[path = "script_tests.rs"]
mod tests;
