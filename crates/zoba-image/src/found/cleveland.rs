//
//  Zoba
//  cleveland.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Works of art from the Cleveland Museum of Art, which gives away pictures of
//! everything in it that is old enough.

use std::thread;

use serde_json::Value as Json;

use super::{Found, Large, Ranked, Words, ask, number, plain, quoted, text};
use crate::net::{CantFetch, Net};

const SEARCH: &str = "https://openaccess-api.clevelandart.org/api/artworks/?has_image=1&cc0=1\
    &limit=40&fields=title,creators,creation_date,images,url,type,tombstone,description&q=";

/// How many things it is asked for at once.
const AT_ONCE: usize = 3;

/// How many works are enough to choose from.
const ENOUGH: usize = 24;

/// It only finds what has every word, so it is asked in several ways, until
/// there is enough.
pub(super) fn art(net: &dyn Net, words: &Words) -> Result<Vec<Ranked>, CantFetch> {
    let mut all: Vec<Ranked> = Vec::new();
    let mut wrong = None;
    for ways in words.ways().chunks(AT_ONCE) {
        let answers = thread::scope(|scope| {
            let asked: Vec<_> = ways
                .iter()
                .map(|way| scope.spawn(move || search(net, &way.join(" "), words)))
                .collect();
            let answers = asked.into_iter().filter_map(|asked| asked.join().ok());
            answers.collect::<Vec<_>>()
        });
        for answer in answers {
            match answer {
                Ok(more) => all.extend(more),
                Err(error) => wrong = Some(error),
            }
        }
        // Without a network there is no use in asking again and again.
        if all.len() >= ENOUGH || wrong.is_some() {
            break;
        }
    }
    match wrong {
        Some(error) if all.is_empty() => Err(error),
        _ => Ok(all),
    }
}

fn search(net: &dyn Net, some: &str, words: &Words) -> Result<Vec<Ranked>, CantFetch> {
    let answer = ask(net, &format!("{SEARCH}{}", quoted(some)))?;
    let works = answer["data"].as_array().into_iter().flatten();
    Ok(works.filter_map(|work| read(work, words)).collect())
}

fn read(work: &Json, words: &Words) -> Option<Ranked> {
    let images = &work["images"];
    let print = Some(&images["print"]).filter(|own| own.is_object());
    let large = print.unwrap_or(&images["web"]);
    let small = text(images["web"].get("url")?);
    let address = text(large.get("url")?);
    // Pots and rings are works of art too, but seldom what is meant.
    let bonus = match work["type"].as_str().unwrap_or_default() {
        "Painting" | "Print" | "Drawing" | "Photograph" | "Portrait Miniature" => 12.0,
        "Textile" | "Manuscript" | "Tapestry" => 6.0,
        _ => 0.0,
    };
    let by = plain(
        work["creators"][0]["description"]
            .as_str()
            .unwrap_or_default(),
    );
    let title = plain(work["title"].as_str()?);
    let made = plain(work["creation_date"].as_str().unwrap_or_default());
    // Of many old things nobody knows who made them.
    let (title, by) = match (made.as_str(), by.as_str()) {
        ("", _) => (title, by),
        (_, "") => (format!("{title}, {made}"), by),
        _ => (title, format!("{by}, {made}")),
    };
    let found = Found {
        title,
        by,
        licence: "CC0".to_owned(),
        terms: "https://creativecommons.org/publicdomain/zero/1.0/".to_owned(),
        needs_credit: false,
        page: text(&work["url"]),
        place: "The Cleveland Museum of Art",
        size: (number(&large["width"]), number(&large["height"])),
        small,
        large: Large::One(address),
    };
    let more = ["tombstone", "description"].map(|name| text(&work[name]));
    let kind = text(&work["type"]);
    Some(Ranked::new(found, [&kind, &more.join(" ")], words, bonus))
}
