//
//  Zoba
//  shelf.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A web for tests, which nothing leaves the computer for.

use std::sync::{Mutex, PoisonError};

use serde_json::json;

use crate::net::{CantFetch, Net};

/// A photo for the web of a test.
#[derive(Clone, Debug)]
pub struct Photo {
    /// What it is called, which is what it is found by.
    pub title: &'static str,
    /// How many pixels wide and high it says it is.
    pub size: (u32, u32),
    /// How it may be used, such as `CC0`.
    pub licence: &'static str,
    /// Its file, which is the same however large somebody wants it.
    pub file: Vec<u8>,
}

/// A web that only has what a test puts there.
#[derive(Debug, Default)]
pub struct Shelf {
    /// What there is at the addresses with some words in them, the first one
    /// that fits. A number is what a site answers instead.
    pub has: Vec<(String, Result<Vec<u8>, u16>)>,
    /// The addresses that were asked for.
    pub asked: Mutex<Vec<String>>,
}

impl Shelf {
    /// Puts something there.
    #[must_use]
    pub fn with(mut self, words: &str, answer: impl Into<Vec<u8>>) -> Self {
        self.has.push((words.to_owned(), Ok(answer.into())));
        self
    }

    /// Puts photos there the way Wikimedia Commons has them. They are what it
    /// finds for any words.
    #[must_use]
    pub fn photos(mut self, all: &[Photo]) -> Self {
        let mut found = Vec::new();
        let mut about = serde_json::Map::new();
        for (at, own) in all.iter().enumerate() {
            let title = format!("File:{}.jpg", own.title);
            found.push(json!({"title": title}));
            let extra = json!({
                "LicenseShortName": {"value": own.licence}, "Artist": {"value": "Ana"},
                "LicenseUrl": {"value": "https://example.org/terms"},
                "AttributionRequired": {"value": (own.licence != "CC0").to_string()},
                "Categories": {"value": "Self-published work"},
                "DateTimeOriginal": {"value": "2018-03-04 10:11:12"},
            });
            let info = json!({
                "width": own.size.0, "height": own.size.1, "extmetadata": extra,
                "url": format!("https://upload.wikimedia.org/photo-{at}.jpg"),
                "thumburl": format!("https://thumb.wikimedia.org/photo-{at}.jpg/500px-{at}.jpg"),
                "descriptionurl": format!("https://commons.wikimedia.org/wiki/{at}"),
            });
            about.insert(at.to_string(), json!({"title": title, "imageinfo": [info]}));
            self = self.with(&format!("/photo-{at}.jpg"), own.file.clone());
        }
        let about = json!({"query": {"pages": about}}).to_string();
        self.with("rest.php", json!({"pages": found}).to_string())
            .with("api.php", about)
            .with("api.openverse.org", "{\"results\": []}")
    }

    /// Has a site answer with a number there.
    #[must_use]
    pub fn without(mut self, words: &str, status: u16) -> Self {
        self.has.push((words.to_owned(), Err(status)));
        self
    }

    /// How often something with these words was asked for.
    #[must_use]
    pub fn count(&self, words: &str) -> usize {
        let asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.iter().filter(|own| own.contains(words)).count()
    }
}

impl Net for Shelf {
    fn get(&self, address: &str, most: u64) -> Result<Vec<u8>, CantFetch> {
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.push(address.to_owned());
        drop(asked);
        let has = self.has.iter().find(|(words, _)| address.contains(words));
        match has {
            Some((_, Ok(own))) if own.len() as u64 <= most => Ok(own.clone()),
            Some((words, Ok(_))) => Err(CantFetch::TooLarge(words.clone(), most >> 20)),
            Some((words, Err(status))) => Err(CantFetch::Refused(words.clone(), *status)),
            None => Err(CantFetch::Refused(address.to_owned(), 404)),
        }
    }
}
