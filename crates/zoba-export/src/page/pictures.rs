//
//  Zoba
//  pictures.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The pictures that pages need, which are files beside them.

use std::collections::{HashMap, HashSet};

use super::names::{class_for, own_name};

/// The folder they are in, next to the pages.
pub(crate) const FOLDER: &str = "assets";

/// A picture for a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Picture {
    /// Its file, in the folder of the pictures.
    pub file: String,
    pub data: Vec<u8>,
}

/// The pictures of some pages, each of them once.
#[derive(Clone, Debug, Default)]
pub(crate) struct Pictures {
    pub all: Vec<Picture>,
    /// Which one shows something, by what it shows.
    known: HashMap<String, usize>,
    taken: HashSet<String>,
}

impl Pictures {
    /// The way from a page to the picture of something.
    pub fn get(&self, key: &str) -> Option<String> {
        let at = self.known.get(key)?;
        Some(way(&self.all[*at].file))
    }

    /// Adds a picture, and gives the way to it from a page. One that is there
    /// already is used again.
    pub fn add(&mut self, key: String, name: &str, ending: &str, data: Vec<u8>) -> String {
        if let Some(at) = self.all.iter().position(|own| own.data == data) {
            self.known.insert(key, at);
            return way(&self.all[at].file);
        }
        let mut file = format!("{name}.{ending}");
        let mut number = 2;
        while !self.taken.insert(file.to_lowercase()) {
            file = format!("{name}-{number}.{ending}");
            number += 1;
        }
        self.known.insert(key, self.all.len());
        let way = way(&file);
        self.all.push(Picture { file, data });
        way
    }
}

/// What to call the picture of a layer.
pub(crate) fn name_for(layer: &str) -> String {
    own_name(layer).map_or_else(|| "picture".to_owned(), class_for)
}

fn way(file: &str) -> String {
    format!("{FOLDER}/{file}")
}

#[cfg(test)]
#[path = "pictures_tests.rs"]
mod tests;
