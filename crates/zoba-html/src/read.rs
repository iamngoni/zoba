//
//  Zoba
//  read.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Asks a page everything that its layers need.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};
use zoba_doc::Rect;
use zoba_file::Color;
use zoba_web::{Area, CantBrowse, Page};

use crate::{
    CantRead,
    fonts::Face,
    order,
    style::{NAMES, Style},
    tree::{self, Element, Extra, Text},
};

const SCRIPT: &str = include_str!("read.js");
const COMPONENTS: &str = include_str!("names.js");

/// How long each question may take. Large pages have a lot to say.
const PATIENCE: Duration = Duration::from_secs(60);

/// What a page draws by itself, or another page in it.
const DRAWS_ITSELF: [&str; 4] = ["canvas", "iframe", "embed", "object"];

/// How long that may take. What moves for longer mostly never stops.
const DRAWING: Duration = Duration::from_millis(500);

/// Of how many such things at the top of a page pictures are taken first.
const FIRST: usize = 12;

/// How many pixels a unit has in pictures of what no layer can be.
const DENSITY: f64 = 2.0;

/// The most pixels a side of such a picture has.
const MOST: f64 = 4_096.0;

/// How many pixels the box of a letter is high or wide in a picture that shows
/// how it is drawn.
const LETTER: f64 = 400.0;

/// What a picture shows of an element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    /// It and everything in it.
    All,
    /// Only its box.
    Box,
    /// Only its letters.
    Letters,
}

impl Part {
    /// As the script on the page calls it.
    const fn word(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Box => "box",
            Self::Letters => "letters",
        }
    }
}

/// Letters of a page in one of its fonts, as styles ask for it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Sample {
    pub family: String,
    pub weight: String,
    pub slant: String,
    pub variation: String,
    pub size: f64,
}

/// What a browser knows about a font at some size.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub(crate) struct Metrics {
    /// How far up from their line its letters reach.
    pub ascent: f64,
    /// How high a line is when no style says so.
    pub line: f64,
}

/// What a page is, while somebody reads it. The page stands still for as long,
/// and is as it was afterwards.
pub(crate) struct Reading<'a> {
    page: &'a Page,
    pub root: Element,
    pub about: About,
    /// When it has taken long enough.
    until: Instant,
    /// Pictures of what draws itself where the page begins, by its number.
    /// Some of it goes along as soon as the page moves.
    first: HashMap<usize, (Vec<u8>, Rect)>,
}

/// What the script on the page says about all of it.
#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct About {
    extras: Vec<Extra>,
    /// How wide and high the whole page is.
    pub size: (f64, f64),
    /// How much of it is seen at once.
    pub screen: (f64, f64),
    /// The colour behind it.
    pub behind: String,
    pub title: String,
    pub address: String,
}

/// Puts a page back as it was.
struct Restore<'a>(&'a Page);

impl Drop for Restore<'_> {
    fn drop(&mut self) {
        // When it has gone, there is nothing to put back.
        drop(self.0.within("globalThis.zobaRead?.end()", PATIENCE));
    }
}

impl<'a> Reading<'a> {
    /// Starts to read a page, or something on it.
    pub fn begin(page: &'a Page, what: Option<&str>, until: Instant) -> Result<Self, CantRead> {
        page.within(SCRIPT, PATIENCE)?;
        let restore = Restore(page);
        let about = page.within(&format!("zobaRead.begin({})", json!(what)), PATIENCE)?;
        if about.is_null() {
            let what = what.unwrap_or("that");
            return Err(CantBrowse::Nothing(format!("`{what}`")).into());
        }
        let mut about: About = serde_json::from_value(about).map_err(|_| CantRead::Odd)?;
        let behind = about.behind.parse().unwrap_or(Color::WHITE);
        about.behind = behind.to_string();
        // Its code may be written with names, or not.
        let names = page.run(COMPONENTS).unwrap_or_default();
        for (at, name) in names.as_object().into_iter().flatten() {
            let own = at.parse::<usize>().ok();
            if let Some(own) = own.and_then(|at| about.extras.get_mut(at)) {
                own.component = name.as_str().map(ToOwned::to_owned);
            }
        }
        let seen = page.command(
            "DOMSnapshot.captureSnapshot",
            json!({"computedStyles": NAMES.as_slice(), "includePaintOrder": true}),
        )?;
        let extras = std::mem::take(&mut about.extras);
        let mut root = tree::read(seen, extras).ok_or(CantRead::Odd)?;
        order::sort(&mut root);
        std::mem::forget(restore);
        let mut own = Self {
            page,
            root,
            about,
            until,
            first: HashMap::new(),
        };
        own.first = own.firsts();
        Ok(own)
    }

    /// How much time there is left for what takes some.
    pub fn left(&self) -> Duration {
        self.until.saturating_duration_since(Instant::now())
    }

    /// Pictures of what draws itself and is seen while the page is at its top.
    fn firsts(&self) -> HashMap<usize, (Vec<u8>, Rect)> {
        let mut all = Vec::new();
        self.root.walk(&mut |own| {
            let (Rect { y, w, h, .. }, high) = (own.rect, self.about.screen.1);
            let is_there = w >= 1.0 && h >= 1.0 && y >= 0.0 && y + h <= high;
            if is_there && own.style.is_seen() && DRAWS_ITSELF.contains(&&*own.tag) {
                all.push(own);
            }
        });
        let taken = all.into_iter().take(FIRST);
        let taken = taken.filter_map(|own| Some((own.number?, self.picture(own, Part::All)?)));
        taken.collect()
    }

    /// A picture of an element alone, with nothing behind it or in front of
    /// it, and which part of its box that shows: what is beside the page can't
    /// be seen.
    pub fn picture(&self, own: &Element, part: Part) -> Option<(Vec<u8>, Rect)> {
        let known = own.number.and_then(|own| self.first.get(&own));
        match known.filter(|_| part == Part::All) {
            Some(known) => Some(known.clone()),
            None => self.pictured(own, part, |area| (area, DENSITY)),
        }
    }

    /// A picture of an element's box alone, with this much around it, and
    /// which part of the box that shows.
    pub fn framed(&self, own: &Element, more: [f64; 4]) -> Option<(Vec<u8>, Rect)> {
        self.pictured(own, Part::Box, |area| (grown(&area, more), DENSITY))
    }

    /// The letters of an element that hasn't many, large enough to see how
    /// they are drawn, and which part of its box that shows, or how much
    /// around it: letters may stick out of their box.
    pub fn letters(&self, own: &Element) -> Option<(Vec<u8>, Rect)> {
        self.pictured(own, Part::Letters, |area| {
            let longest = area.w.max(area.h);
            let room = longest / 4.0;
            let area = Rect::new(
                area.x - room,
                area.y - room,
                room.mul_add(2.0, area.w),
                room.mul_add(2.0, area.h),
            );
            (area, (LETTER / longest).max(DENSITY))
        })
    }

    fn pictured(
        &self,
        own: &Element,
        part: Part,
        wanted: impl FnOnce(Rect) -> (Rect, f64),
    ) -> Option<(Vec<u8>, Rect)> {
        let number = own.number?;
        let Rect { x, y, w, h } = own.rect;
        let place = json!([x, y, w, h]);
        let (part, added) = (json!(part.word()), json!(own.added()));
        let ask = format!("zobaRead.only({number}, {part}, {added}, {place})");
        let area = self.page.within(&ask, PATIENCE).ok()?;
        // Some of these only draw themselves once they can be seen.
        if DRAWS_ITSELF.contains(&&*own.tag) {
            drop(self.page.still(DRAWING));
        }
        let taken = area_of(&area).and_then(|mut here| {
            // Of something that goes over several lines this may be one part.
            if let Some(whole) = own.whole {
                let (x, y) = (own.rect.x - whole.x, own.rect.y - whole.y);
                here = Rect::new(here.x + x, here.y + y, own.rect.w, own.rect.h);
            }
            let (area, density) = wanted(here);
            let (file, seen) = self.shoot(area, density)?;
            Some((file, seen.moved(area.x - here.x, area.y - here.y)))
        });
        drop(self.page.within("zobaRead.all()", PATIENCE));
        taken
    }

    /// A picture of a part of the page, and what of that part is on the page.
    fn shoot(&self, own: Rect, density: f64) -> Option<(Vec<u8>, Rect)> {
        let (wide, high) = self.about.size;
        let (x, y) = (own.x.max(0.0), own.y.max(0.0));
        let part = Area {
            x,
            y,
            w: own.right().min(wide) - x,
            h: own.bottom().min(high) - y,
        };
        if part.w < 1.0 || part.h < 1.0 {
            return None;
        }
        let density = density.min(MOST / part.w.max(part.h));
        let file = self.page.cut(part, density).ok()?;
        Some((file, Rect::new(x - own.x, y - own.y, part.w, part.h)))
    }

    /// How wide a part of a text is.
    pub fn wide(&self, text: &Text, start: usize, end: usize) -> Option<f64> {
        let (number, nth) = text.place?;
        let own = format!("zobaRead.wide({number}, {nth}, {start}, {end})");
        self.page.within(&own, PATIENCE).ok()?.as_f64()
    }

    /// What the browser knows about the font of some letters.
    pub fn metrics(&self, style: &Style) -> Option<Metrics> {
        let names = [
            "font-family",
            "font-size",
            "font-weight",
            "font-style",
            "font-variation-settings",
        ];
        let styles = names.map(|name| (name, style.get(name)));
        let own = format!("zobaRead.metrics({})", json!(HashMap::from(styles)));
        serde_json::from_value(self.page.within(&own, PATIENCE).ok()?).ok()
    }

    /// The same letters in some fonts of the page, one below the other: a
    /// picture in which each has as many pixels. They are `high`.
    pub fn sample(&self, fonts: &[Sample], words: &str, high: f64) -> Option<Vec<u8>> {
        let own = format!(
            "zobaRead.show({}, {}, {})",
            json!(fonts),
            json!(words),
            high / DENSITY
        );
        let area = self.page.within(&own, PATIENCE).ok()?;
        let taken = area_of(&area).and_then(|own| self.shoot(own, DENSITY));
        drop(self.page.within("zobaRead.unshow()", PATIENCE));
        taken.map(|(file, _)| file)
    }

    /// The file behind an address on the page, which may take `most`.
    pub fn file(&self, address: &str, most: Duration) -> Option<Vec<u8>> {
        self.page.file(address, most).ok()
    }

    /// The fonts that some texts are really in, by their nodes.
    pub fn faces(&self, texts: &[i64]) -> HashMap<i64, Face> {
        let ask = |method: &str, params: Json| self.page.command(method, params).ok();
        let mut faces = HashMap::new();
        let is_ready = ask("DOM.enable", json!({})).is_some()
            && ask("DOM.getDocument", json!({"depth": 0})).is_some()
            && ask("CSS.enable", json!({})).is_some();
        if is_ready {
            let nodes = ask(
                "DOM.pushNodesByBackendIdsToFrontend",
                json!({"backendNodeIds": texts}),
            );
            let nodes = nodes.unwrap_or_default();
            for (at, text) in texts.iter().enumerate() {
                let node = &nodes["nodeIds"][at];
                let fonts = ask("CSS.getPlatformFontsForNode", json!({"nodeId": node}));
                let face = fonts.and_then(|own| Face::of(&own["fonts"]));
                faces.extend(face.map(|face| (*text, face)));
            }
        }
        ask("CSS.disable", json!({}));
        ask("DOM.disable", json!({}));
        faces
    }
}

/// An area with some room around it, from the top on clockwise.
fn grown(own: &Rect, [top, right, bottom, left]: [f64; 4]) -> Rect {
    Rect::new(
        own.x - left,
        own.y - top,
        own.w + left + right,
        own.h + top + bottom,
    )
}

/// Where something is, as the script on the page says it.
fn area_of(own: &Json) -> Option<Rect> {
    let side = |at: usize| own[at].as_f64().filter(|own| own.is_finite());
    Some(Rect::new(side(0)?, side(1)?, side(2)?, side(3)?))
}

impl Drop for Reading<'_> {
    fn drop(&mut self) {
        drop(Restore(self.page));
    }
}

#[cfg(test)]
#[path = "read_tests.rs"]
mod tests;
