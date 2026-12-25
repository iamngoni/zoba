//
//  Zoba
//  openverse.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Photos from Openverse, which knows many places. Without an account it can
//! only be asked a few times a day, so it comes second.

use super::{Found, Large, Ranked, Words, ask, number, plain, quoted, text};
use crate::net::{CantFetch, Net};

const SEARCH: &str = "https://api.openverse.org/v1/images/?license_type=commercial,modification\
    &category=photograph&page_size=20&q=";

pub(super) fn photos(net: &dyn Net, words: &Words) -> Result<Vec<Ranked>, CantFetch> {
    let answer = ask(
        net,
        &format!("{SEARCH}{}", quoted(&words.short().join(" "))),
    )?;
    let results = answer["results"].as_array().into_iter().flatten();
    let found = results.filter_map(|own| {
        if own["mature"].as_bool() == Some(true) {
            return None;
        }
        let version = own["license_version"].as_str().unwrap_or_default();
        let (licence, needs_credit) = match own["license"].as_str()? {
            "cc0" => ("CC0".to_owned(), false),
            "pdm" => ("Public domain".to_owned(), false),
            kind => (format!("CC {} {version}", kind.to_uppercase()), true),
        };
        let found = Found {
            title: plain(own["title"].as_str().unwrap_or("Untitled")),
            by: plain(own["creator"].as_str().unwrap_or_default()),
            licence: licence.trim_end().to_owned(),
            terms: text(&own["license_url"]),
            needs_credit,
            page: text(&own["foreign_landing_url"]),
            place: "Openverse",
            size: (number(&own["width"]), number(&own["height"])),
            small: text(&own["thumbnail"]),
            large: Large::One(text(&own["url"])),
        };
        let tags = own["tags"].as_array().into_iter().flatten();
        let tags: Vec<_> = tags.filter_map(|tag| tag["name"].as_str()).collect();
        Some(Ranked::new(found, [&tags.join(" "), ""], words, 0.0))
    });
    Ok(found.collect())
}
