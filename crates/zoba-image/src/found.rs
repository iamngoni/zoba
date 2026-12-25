//
//  Zoba
//  found.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Finds photos and works of art that anybody may use.
//!
//! None of the places it looks needs an account or a key. Who made a picture
//! and how it may be used comes with it, and goes into the design with it.

mod cleveland;
mod commons;
mod openverse;
mod words;

use std::{
    collections::{HashMap, HashSet},
    sync::{Mutex, PoisonError},
    thread,
};

use serde_json::{Value as Json, json};
use thiserror::Error;

use self::words::{Said, Words};
use crate::{
    Pixels,
    look::look,
    net::{CantFetch, Net},
    take::take_in,
};

/// How large what a search answers can be.
const ANSWER: u64 = 8 << 20;

/// How large a picture to choose from can be.
const SMALL: u64 = 6 << 20;

/// How large a picture for a design can be.
const LARGE: u64 = 48 << 20;

/// How many pictures of a series are worth seeing.
const ALIKE: usize = 2;

/// How many pictures that fit are enough to choose from.
const ENOUGH: usize = 8;

/// How many small pictures are fetched at once.
const SMALL_AT_ONCE: usize = 8;

/// How many pictures are looked at, to show the best of them.
const LOOKED_AT: usize = 40;

/// How many places the most beautiful picture there can be moves up.
const BEAUTY: f64 = 16.0;

/// How many places a picture moves up in which everything that was looked for
/// can be seen.
const SHOWN: f64 = 24.0;

/// How many places it goes down when there is no trace of what matters most.
const MISSING: f64 = 12.0;

/// The same when it is called that. The Mac doesn't know every loaf.
const OVERLOOKED: f64 = 3.0;

/// How many places a photo goes down that is only there to show something.
const PLAIN: f64 = 8.0;

/// How many places something goes down that has nothing to do with what is
/// looked for.
const APART: f64 = 30.0;

/// How many places a picture goes down for each better one by the same person,
/// and at most.
const SAME_HAND: f64 = 3.0;
const SAME_HANDS: f64 = 12.0;

/// What is looked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Wanted {
    /// Photos.
    Photo,
    /// Paintings, prints and drawings from a museum.
    Art,
}

/// Why nothing is found.
#[derive(Debug, Error)]
pub enum CantFind {
    /// There is nothing like it.
    #[error("nothing was found for \"{0}\". Try fewer or plainer words, such as \"bread table\"")]
    Nothing(String),
    /// There is something, but none of it can be looked at.
    #[error("what was found for \"{0}\" can't be fetched just now")]
    Unseen(String),
    /// Nobody could be asked.
    #[error(transparent)]
    Fetch(#[from] CantFetch),
}

/// A picture that somebody else made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// What it is called.
    pub title: String,
    /// Who made it.
    pub by: String,
    /// How it may be used, such as `CC BY-SA 4.0`.
    pub licence: String,
    /// Where that is written down.
    pub terms: String,
    /// Whether whoever uses it has to say who made it.
    pub needs_credit: bool,
    /// The page it is on.
    pub page: String,
    /// The place it was found in.
    pub place: &'static str,
    /// How many pixels wide and high it is.
    pub size: (u32, u32),
    /// Where a small version is.
    small: String,
    large: Large,
}

/// Where large versions of a picture are.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Large {
    One(String),
    /// One for each of a few widths, which goes between these two.
    Steps {
        before: String,
        after: String,
        whole: String,
    },
}

/// The widths there are of pictures that come in steps.
const STEPS: [u32; 4] = [960, 1_280, 1_920, 3_840];

/// The widest picture a design needs.
const WIDEST: u32 = 4_096;

impl Found {
    /// A small version, to see what it is like.
    ///
    /// # Errors
    ///
    /// Says why it can't be fetched.
    pub fn small(&self, net: &dyn Net) -> Result<Vec<u8>, CantFetch> {
        net.get(&self.small, SMALL)
    }

    /// The picture for a place that is so many pixels wide.
    ///
    /// # Errors
    ///
    /// Says why it can't be fetched.
    pub fn picture(&self, net: &dyn Net, width: u32) -> Result<Vec<u8>, CantFetch> {
        net.get(&self.address(width), LARGE)
    }

    fn address(&self, width: u32) -> String {
        match &self.large {
            Large::One(address) => address.clone(),
            Large::Steps {
                before,
                after,
                whole,
            } => {
                // A little too small can't be seen, and saves a lot.
                let enough = STEPS.into_iter().find(|step| *step >= width / 20 * 17);
                let step = enough.unwrap_or(STEPS[STEPS.len() - 1]);
                if step < self.size.0 {
                    format!("{before}{step}{after}")
                } else if self.size.0 <= WIDEST {
                    whole.clone()
                } else {
                    format!("{before}{}{after}", STEPS[STEPS.len() - 1])
                }
            }
        }
    }

    /// How badly it fills something of this shape, from 0 to 1.
    #[must_use]
    pub fn misfit(&self, (w, h): (f64, f64)) -> f64 {
        let (own_w, own_h) = self.size;
        let ratio = (w / h) / (f64::from(own_w.max(1)) / f64::from(own_h.max(1)));
        if ratio.is_finite() && ratio > 0.0 {
            ratio.ln().abs().min(2.0) / 2.0
        } else {
            0.0
        }
    }

    /// Who is to be named beside it, as people write that.
    #[must_use]
    pub fn credit(&self) -> String {
        let by = if self.by.is_empty() {
            String::new()
        } else {
            format!(" by {}", self.by)
        };
        format!("\"{}\"{by}, {}, {}", self.title, self.licence, self.place)
    }

    /// The same for a design to keep.
    #[must_use]
    pub fn json(&self) -> Json {
        json!({
            "title": self.title, "by": self.by, "licence": self.licence, "terms": self.terms,
            "page": self.page, "place": self.place, "needed": self.needs_credit,
        })
    }
}

/// A picture that was found, and what it looks like.
#[derive(Clone, Debug)]
pub struct Seen {
    /// Where it is, and whose.
    pub found: Found,
    /// A small version of it, as a file.
    pub small: Vec<u8>,
    /// How beautiful the Mac finds it, from -1 to 1. Only for photos, and
    /// from macOS 15 on.
    pub score: Option<f32>,
}

/// Looks at small versions of pictures that were found. Those that can't be
/// seen and those that are there twice are left out. What shows most of what is
/// looked for moves up, and so do beautiful photos.
fn see(net: &dyn Net, found: Vec<(f64, Found)>, wanted: Wanted, words: &Words) -> Vec<Seen> {
    let signs = words.signs();
    let waiting = Mutex::new(found.into_iter());
    let next = || {
        let mut waiting = waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.next()
    };
    let see = || {
        let mut seen = Vec::new();
        while let Some((mut place, found)) = next() {
            let small = found.small(net).ok().and_then(|own| take_in(own).ok());
            let Some(small) = small else { continue };
            let Some(glance) = glance(&small) else {
                continue;
            };
            let look = look(&small);
            // A painting isn't more beautiful for looking like a good photo.
            let score = look.score.filter(|_| wanted == Wanted::Photo);
            place -= signs.seen(&look.things) * SHOWN;
            place -= f64::from(score.unwrap_or(0.0)) * BEAUTY;
            if signs.is_missing(&look.things) {
                let is_called_that = words.are_about(&found.title);
                place += if is_called_that { OVERLOOKED } else { MISSING };
            }
            if score.is_some() && look.is_plain {
                place += PLAIN;
            }
            let seen_one = Seen {
                found,
                small,
                score,
            };
            seen.push((place, glance, seen_one));
        }
        seen
    };
    let mut all: Vec<_> = thread::scope(|scope| {
        let looking: Vec<_> = (0..SMALL_AT_ONCE).map(|_| scope.spawn(see)).collect();
        let seen = looking.into_iter().filter_map(|own| own.join().ok());
        seen.flatten().collect()
    });
    all.sort_by(|one, other| one.0.total_cmp(&other.0));
    let mut hands: HashMap<String, f64> = HashMap::new();
    for (place, _, own) in all.iter_mut().filter(|own| !own.2.found.by.is_empty()) {
        let before = hands.entry(own.found.by.clone()).or_default();
        *place += before.min(SAME_HANDS);
        *before += SAME_HAND;
    }
    all.sort_by(|one, other| one.0.total_cmp(&other.0));
    let mut glances: Vec<Glance> = Vec::new();
    all.retain(|(_, own, _)| {
        let is_new = glances.iter().all(|other| !is_same(own, other));
        glances.push(*own);
        is_new
    });
    all.into_iter().map(|(_, _, own)| own).collect()
}

/// How many colours are enough to know a picture again.
const GLANCE: usize = 8;

/// A picture in a few colours.
type Glance = [[u8; 4]; GLANCE * GLANCE];

/// What stays of a picture after a short look. `None` when it can't be read.
fn glance(file: &[u8]) -> Option<Glance> {
    let small = Pixels::read(file).ok()?.sized(GLANCE, GLANCE);
    small.data.as_chunks().0.try_into().ok()
}

/// Whether two pictures are the same, apart from how they were made smaller.
fn is_same(one: &Glance, other: &Glance) -> bool {
    let parts = one.as_flattened().iter().zip(other.as_flattened());
    let apart: usize = parts.map(|(a, b)| usize::from(a.abs_diff(*b))).sum();
    apart < 3 * one.as_flattened().len()
}

/// Finds pictures for some words, and looks at them. The ones that fit best
/// come first: what the words are about, what can be seen in them, and how good
/// they are.
///
/// # Errors
///
/// Says when there is nothing, or nobody can be asked.
pub fn find(
    net: &dyn Net,
    wanted: Wanted,
    words: &str,
    most: usize,
) -> Result<Vec<Seen>, CantFind> {
    let nothing = || CantFind::Nothing(words.to_owned());
    let own = Words::of(words).ok_or_else(nothing)?;
    let found = search(net, wanted, &own)?.ok_or_else(nothing)?;
    let mut seen = see(net, found, wanted, &own);
    seen.truncate(most);
    if seen.is_empty() {
        return Err(CantFind::Unseen(words.to_owned()));
    }
    Ok(seen)
}

/// Pictures that are said to be about some words, the best first, and the
/// place that each of them has.
fn search(
    net: &dyn Net,
    wanted: Wanted,
    words: &Words,
) -> Result<Option<Vec<(f64, Found)>>, CantFetch> {
    let places: [Ask; 2] = match wanted {
        Wanted::Photo => [commons::photos, openverse::photos],
        Wanted::Art => [cleveland::art, commons::art],
    };
    let mut wrong = None;
    let mut all: Vec<Ranked> = Vec::new();
    for ask in places {
        match ask(net, words) {
            Ok(more) => all.extend(more),
            Err(error) => wrong = Some(error),
        }
        // The second place is only asked when the first one hasn't got enough.
        let fits = all.iter();
        let fits = fits.filter(|one| one.bonus >= 0.0 && words.is_met_by(one.fit));
        if fits.count() >= ENOUGH {
            break;
        }
    }
    let mut found = best(all);
    found.truncate(LOOKED_AT);
    match (found.is_empty(), wrong) {
        (true, Some(error)) => Err(error),
        (true, None) => Ok(None),
        _ => Ok(Some(found)),
    }
}

/// Asks one place for pictures about some words.
type Ask = fn(&dyn Net, &Words) -> Result<Vec<Ranked>, CantFetch>;

/// A picture, and what speaks for it.
struct Ranked {
    found: Found,
    /// How much of what is looked for it is about, from 0 to 1.
    fit: f64,
    /// How many places it is better than where it stands in the list.
    bonus: f64,
}

impl Ranked {
    /// `kinds` are single words for it, and `about` is what else is said.
    fn new(found: Found, [kinds, about]: [&str; 2], words: &Words, bonus: f64) -> Self {
        let title = &found.title;
        let fit = words.fit(Said {
            title,
            kinds,
            about,
        });
        Self { found, fit, bonus }
    }
}

/// Puts the best ones first, and only keeps a few of what is nearly the same.
fn best(mut all: Vec<Ranked>) -> Vec<(f64, Found)> {
    let mut known = HashSet::new();
    all.retain(|own| is_decent(&own.found.title) && known.insert(own.found.page.clone()));
    // What only shares a word is better than nothing, and worse than anything.
    let most = all.iter().map(|own| own.fit).fold(0.0, f64::max);
    all.retain(|own| own.fit > most / 2.0);
    let mut all: Vec<(f64, Found)> = all
        .into_iter()
        .enumerate()
        .map(|(at, own)| {
            #[expect(clippy::cast_precision_loss, reason = "a place in a short list")]
            let mut place = at as f64 / 4.0 + (1.0 - own.fit) * APART - own.bonus;
            if own.found.size.0.max(own.found.size.1) < 1_200 {
                place += 6.0;
            }
            (place, own.found)
        })
        .collect();
    all.sort_by(|one, other| one.0.total_cmp(&other.0));
    let mut series: HashMap<String, usize> = HashMap::new();
    all.retain(|(_, own)| {
        let letters = own.title.chars().filter(|own| own.is_alphabetic());
        let name: String = letters.flat_map(char::to_lowercase).take(24).collect();
        let count = series.entry(name).or_default();
        *count += 1;
        *count <= ALIKE
    });
    all
}

/// Whether a title or the names of categories say that something can be shown
/// at work.
fn is_decent(words: &str) -> bool {
    // The last two are proof in the case of a man who abused children, which
    // comes up as "modern office".
    const NOT: [&str; 20] = [
        "nude",
        "nudes",
        "nudity",
        "naked",
        "topless",
        "erotic",
        "erotica",
        "sex",
        "sexual",
        "porn",
        "pornography",
        "fetish",
        "genitalia",
        "bdsm",
        "corpse",
        "corpses",
        "cadaver",
        "cadavers",
        "epstein",
        "efta",
    ];
    let words = words.to_lowercase();
    let words = words.split(|own: char| !own.is_alphanumeric());
    let mut words = words.map(|word| word.trim_end_matches(|own: char| own.is_ascii_digit()));
    !words.any(|word| NOT.contains(&word))
}

/// Asks for JSON.
fn ask(net: &dyn Net, address: &str) -> Result<Json, CantFetch> {
    let answer = net.get(address, ANSWER)?;
    Ok(serde_json::from_slice(&answer).unwrap_or_default())
}

/// Words as a part of an address.
fn quoted(words: &str) -> String {
    let mut own = String::with_capacity(words.len() * 2);
    for byte in words.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            own.push(char::from(byte));
        } else {
            own.push('%');
            let digits = [byte >> 4, byte & 15].map(|half| char::from_digit(half.into(), 16));
            own.extend(
                digits
                    .into_iter()
                    .flatten()
                    .map(|own| own.to_ascii_uppercase()),
            );
        }
    }
    own
}

/// What a bit of a web page says, without its tags and in one line.
fn plain(page: &str) -> String {
    let mut words = String::new();
    let mut is_in_tag = false;
    for letter in page.chars() {
        match letter {
            '<' => {
                is_in_tag = true;
                words.push(' ');
            }
            '>' if is_in_tag => is_in_tag = false,
            _ if !is_in_tag => words.push(letter),
            _ => {}
        }
    }
    let signs = [
        ("&nbsp;", " "),
        ("&#160;", " "),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&#039;", "'"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&amp;", "&"),
    ];
    let words = signs
        .into_iter()
        .fold(words, |words, (from, to)| words.replace(from, to));
    let mut words: Vec<&str> = words.split_whitespace().collect();
    // Some things are there twice, once for eyes and once for programs.
    let half = words.len() / 2;
    if words.len().is_multiple_of(2) && words[..half] == words[half..] {
        words.truncate(half);
    }
    let words = words.join(" ");
    match words.char_indices().nth(90) {
        Some((end, _)) => format!("{}…", words[..end].trim_end()),
        None => words,
    }
}

fn text(json: &Json) -> String {
    json.as_str().unwrap_or_default().to_owned()
}

/// A number, which some places write as words.
fn number(json: &Json) -> u32 {
    let own = json.as_u64().and_then(|own| own.try_into().ok());
    own.or_else(|| json.as_str()?.parse().ok()).unwrap_or(0)
}

#[cfg(test)]
#[path = "found_tests.rs"]
mod tests;
