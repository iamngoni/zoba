//
//  Zoba
//  commons.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Photos from Wikimedia Commons, where people give away what they made.

use std::collections::{HashMap, HashSet};

use serde_json::Value as Json;

use super::{
    Found, Large, Ranked, Wanted, Words, ask, is_decent, plain, quoted, text, words::split,
};
use crate::net::{CantFetch, Net};

/// Finds pictures. There is a way to find them and hear everything about them
/// at once, but that is always too busy for somebody it doesn't know.
const SEARCH: &str = "https://commons.wikimedia.org/w/rest.php/v1/search/page?limit=50&q=";

/// Tells about pictures.
const ABOUT: &str = "https://commons.wikimedia.org/w/api.php?action=query&format=json\
    &prop=imageinfo&iiprop=url%7Csize%7Cmime%7Cextmetadata&iiurlwidth=500\
    &iiextmetadatafilter=LicenseShortName%7CLicenseUrl%7CArtist%7CAttributionRequired\
    %7CAssessments%7CCategories%7CImageDescription%7CDateTimeOriginal&titles=";

/// How many pictures it tells about at once.
const AT_ONCE: usize = 50;

/// How many pictures are enough to choose from.
const ENOUGH: usize = 16;

/// How many photos that were made for designs and are called what is looked
/// for are enough.
const ENOUGH_STOCK: usize = 6;

/// How many ways of asking are worth it.
const WAYS: usize = 3;

/// Puts photos first that were made to be used in designs. Many of them were
/// on Unsplash once, and are free of any conditions.
const STOCK_FIRST: &str = "boost-templates:\"Template:Unsplash|5000% Template:Pexels|3000% \
    Template:Pixabay|1200% Template:Assessments|250% Template:Quality image|200%\"";

pub(super) fn photos(net: &dyn Net, words: &Words) -> Result<Vec<Ranked>, CantFetch> {
    search(net, words, STOCK_FIRST, Wanted::Photo)
}

pub(super) fn art(net: &dyn Net, words: &Words) -> Result<Vec<Ranked>, CantFetch> {
    search(net, words, "painting", Wanted::Art)
}

/// Whether a photo was made to be used in designs.
fn is_stock(title: &str) -> bool {
    ["(Unsplash", "(Pexels", "pexels-", "Unsplash)"]
        .iter()
        .any(|mark| title.contains(mark))
}

/// It only finds what has every word, so it is asked in several ways, until
/// there is enough.
fn search(
    net: &dyn Net,
    words: &Words,
    more: &str,
    wanted: Wanted,
) -> Result<Vec<Ranked>, CantFetch> {
    let titles = |words: &[&str]| -> Result<Vec<String>, CantFetch> {
        let asked = words.join(" ");
        let asked = format!("{asked} {more} filemime:image/jpeg filew:>1000");
        let answer = ask(net, &format!("{SEARCH}{}", quoted(&asked)))?;
        let pages = answer["pages"].as_array().into_iter().flatten();
        let titles = pages.filter_map(|page| page["title"].as_str());
        let titles = titles.filter(|title| !is_from_a_book(title));
        Ok(titles.map(ToOwned::to_owned).collect())
    };
    let mut all: Vec<String> = Vec::new();
    for way in words.ways().iter().take(WAYS) {
        let others = match titles(way) {
            Ok(others) => others,
            Err(error) if all.is_empty() => return Err(error),
            // What is there already may do.
            Err(_) => break,
        };
        all.extend(others.into_iter().take(AT_ONCE / 5 * 3));
        let stock = all
            .iter()
            .filter(|title| is_stock(title) && words.are_about(title));
        let is_enough = wanted == Wanted::Art || stock.count() >= ENOUGH_STOCK;
        if all.len() >= ENOUGH && is_enough {
            break;
        }
    }
    let mut known = HashSet::new();
    all.retain(|title| known.insert(title.clone()));
    all.sort_by_key(|title| !is_stock(title));
    all.truncate(AT_ONCE);
    if all.is_empty() {
        return Ok(Vec::new());
    }
    let answer = ask(net, &format!("{ABOUT}{}", quoted(&all.join("|"))))?;
    let pages = answer["query"]["pages"].as_object().into_iter().flatten();
    let pages: HashMap<&str, &Json> = pages
        .filter_map(|(_, page)| Some((page["title"].as_str()?, page)))
        .collect();
    let found = all.iter().filter_map(|title| pages.get(title.as_str()));
    Ok(found.filter_map(|page| read(page, words, wanted)).collect())
}

/// Words for those who want to see the past.
const OLD: [&str; 12] = [
    "old",
    "vintage",
    "historic",
    "historical",
    "history",
    "retro",
    "antique",
    "archive",
    "century",
    "past",
    "victorian",
    "nostalgic",
];

/// Words in the titles of photos from the news, and of those who made them.
/// Nobody wants a politician in a design who hasn't asked for one.
const NEWS: [&str; 75] = [
    "president",
    "minister",
    "senator",
    "secretary",
    "governor",
    "congress",
    "congressman",
    "embassy",
    "ambassador",
    "navy",
    "army",
    "marines",
    "marine",
    "military",
    "soldier",
    "soldiers",
    "troops",
    "airmen",
    "sgt",
    "defense",
    "police",
    "election",
    "protest",
    "protesters",
    "war",
    "parliament",
    "mayor",
    "nato",
    "fema",
    "biden",
    "trump",
    "obama",
    "putin",
    "pope",
    "airman",
    "ambassadors",
    "bilateral",
    "briefing",
    "chancellor",
    "clinton",
    "congressional",
    "corps",
    "cpl",
    "delegation",
    "deputy",
    "diplomat",
    "dvids",
    "government",
    "hegseth",
    "inspector",
    "kamala",
    "kremlin",
    "lammy",
    "lawmakers",
    "lt",
    "macron",
    "merkel",
    "merz",
    "ministry",
    "modi",
    "mou",
    "netanyahu",
    "nhq",
    "oval",
    "parliamentary",
    "politician",
    "secwar",
    "senate",
    "starmer",
    "summit",
    "taskforce",
    "unveils",
    "vance",
    "zelensky",
    "zelenskyy",
];

/// Marks in the titles of photos that were made to record what is where, and
/// not to look good.
const RECORDS: [&str; 5] = ["geograph.org", "(OpenBenches", "(HABS", "(HAER", "NRHP"];

/// The first year a text names.
fn year(text: &str) -> Option<u32> {
    let mut numbers = text.split(|own: char| !own.is_ascii_digit());
    numbers.find_map(|own| {
        let year = own.parse().ok().filter(|_| own.len() == 4)?;
        (1_500..2_100).contains(&year).then_some(year)
    })
}

/// Whether the names of its categories say that a picture shows a painting, a
/// drawing or something else that lies flat, and not the world.
fn is_artwork(kinds: &str) -> bool {
    const FLAT: [&str; 21] = [
        "advertisements",
        "cartoons",
        "comics",
        "drawings",
        "engravings",
        "etchings",
        "frescos",
        "illustrations",
        "lithographs",
        "manuscripts",
        "maps",
        "miniatures",
        "mosaics",
        "newspapers",
        "paintings",
        "postcards",
        "posters",
        "screenshots",
        "watercolors",
        "watercolours",
        "woodcuts",
    ];
    kinds.split('|').any(|kind| {
        let kind = kind.to_lowercase();
        let mut words = kind.split(|own: char| !own.is_alphanumeric());
        kind.starts_with("artworks ")
            || kind.starts_with("pd-art")
            || kind.ends_with(" in art")
            || words.any(|word| FLAT.contains(&word))
    })
}

/// Pages of old books are there as well, each as a picture of its own.
fn is_from_a_book(title: &str) -> bool {
    let is_number = |part: &str| part.len() >= 10 && part.bytes().all(|own| own.is_ascii_digit());
    let mut parts = title.split(['(', ')']);
    title.contains("(IA ") || parts.any(is_number)
}

/// Who made something, without what they have to say about it.
fn maker(by: &str) -> String {
    let by = by.strip_prefix("The original uploader was ").unwrap_or(by);
    let ends = [
        " (",
        " at ",
        ", attribution",
        " I'd ",
        " Please ",
        " http",
        " - ",
        " / ",
        " ;",
    ];
    let end = ends.iter().filter_map(|end| by.find(end));
    // Where somebody is from isn't their name.
    let home = by.match_indices(" from ").find(|(at, own)| {
        let next = by[at + own.len()..].chars().next();
        next.is_some_and(char::is_uppercase)
    });
    let end = end.chain(home.map(|(at, _)| at)).filter(|at| *at > 0);
    let own = by[..end.min().unwrap_or(by.len())].trim();
    let mut words = own.split(' ').filter(|word| !word.contains('@'));
    let own = words.by_ref().collect::<Vec<_>>().join(" ");
    own.trim_end_matches([',', '.', ':', ' ']).to_owned()
}

fn read(page: &Json, words: &Words, wanted: Wanted) -> Option<Ranked> {
    let (title, about) = (page["title"].as_str()?, &page["imageinfo"][0]);
    let more = |name: &str| text(&about["extmetadata"][name]["value"]);
    let kinds = more("Categories");
    let is_wanted = is_decent(&kinds) && is_artwork(&kinds) == (wanted == Wanted::Art);
    if !is_wanted {
        return None;
    }
    // What follows only says that this asked.
    let bare = |address: &Json| {
        let address = address.as_str()?;
        Some(address.split('?').next().unwrap_or(address).to_owned())
    };
    let (small, whole) = (bare(&about["thumburl"])?, bare(&about["url"])?);
    let large = match small.rsplit_once("/500px-") {
        Some((before, after)) => Large::Steps {
            before: format!("{before}/"),
            after: format!("px-{after}"),
            whole,
        },
        None => Large::One(whole),
    };
    let side = |name: &str| about[name].as_u64().and_then(|own| own.try_into().ok());
    let name = title.strip_prefix("File:").unwrap_or(title);
    let name = name.rsplit_once('.').map_or(name, |(name, _)| name);
    let (name, mut by) = (plain(name), maker(&plain(&more("Artist"))));
    let mut bonus = match more("Assessments").as_str() {
        own if own.contains("featured") || own.contains("poty") => 6.0,
        own if own.contains("quality") => 4.0,
        own if own.contains("valued") => 2.0,
        _ => 0.0,
    };
    if is_stock(title) {
        bonus += if words.are_about(title) { 12.0 } else { 6.0 };
        // A name is followed by what its owner is called on that site.
        if let Some((name, own)) = by.rsplit_once(' ')
            && own.to_lowercase() == own
        {
            by.truncate(name.len());
        }
    }
    let made = more("DateTimeOriginal");
    let is_old = year(&made)
        .or_else(|| year(&name))
        .is_some_and(|year| year < 2_000);
    if wanted == Wanted::Photo && is_old && !words.has(&OLD) {
        bonus -= 12.0;
    }
    if RECORDS.iter().any(|mark| title.contains(mark)) {
        bonus -= 8.0;
    }
    let said = split(&format!("{name} {by}"));
    let is_news = NEWS.iter().any(|word| said.iter().any(|own| own == word));
    if is_news && !words.has(&NEWS) {
        bonus -= 30.0;
    }
    let found = Found {
        title: name.replace(" (Unsplash)", ""),
        by,
        licence: more("LicenseShortName"),
        terms: more("LicenseUrl"),
        needs_credit: more("AttributionRequired") != "false",
        page: bare(&about["descriptionurl"])?,
        place: "Wikimedia Commons",
        size: (side("width")?, side("height")?),
        small,
        large,
    };
    let about = plain(&more("ImageDescription"));
    Some(Ranked::new(found, [&kinds, &about], words, bonus))
}
