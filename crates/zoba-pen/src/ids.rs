//
//  Zoba
//  ids.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Gives every node an ID of Zoba's, so that bringing in the same file twice
//! gives the same IDs both times.

use std::collections::HashSet;

use zoba_file::Id;

use crate::read::{At, Pen};

/// What makes a short ID long enough.
const TAIL: &str = "00000pen";

/// The IDs of one file.
#[derive(Debug, Default)]
pub(crate) struct Ids {
    nodes: Vec<Id>,
    pages: Vec<Id>,
}

impl Ids {
    pub fn new(pen: &Pen) -> Self {
        let mut taken = HashSet::new();
        let mut own = |id: &str| {
            let mut found = zoba_id(id);
            let mut tries = 0;
            while !taken.insert(found) {
                tries += 1;
                found = Id::from_hash(&format!("{id}#{tries}"));
            }
            found
        };
        Self {
            nodes: pen.nodes.iter().map(|node| own(&node.id)).collect(),
            pages: pen.pages.iter().map(|page| own(&page.id)).collect(),
        }
    }

    pub fn node(&self, at: At) -> Id {
        self.nodes[at]
    }

    pub fn page(&self, index: usize) -> Id {
        self.pages[index]
    }
}

/// Pen's IDs have five or six letters. A tail makes them eight, so a layer can
/// still be told by the name it had.
pub(crate) fn zoba_id(id: &str) -> Id {
    let is_short = !id.is_empty()
        && id.len() <= TAIL.len()
        && id.bytes().all(|byte| byte.is_ascii_alphanumeric());
    is_short
        .then(|| format!("{id}{}", &TAIL[id.len()..]).parse().ok())
        .flatten()
        .unwrap_or_else(|| Id::from_hash(id))
}

#[cfg(test)]
#[path = "ids_tests.rs"]
mod tests;
