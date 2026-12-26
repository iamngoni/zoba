//
//  Zoba
//  testing.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Small pages on their way to being layers, with a picture of each to
//! compare.

#![allow(clippy::unwrap_used, reason = "a helper that breaks fails its test")]

use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, Condvar, LazyLock, Mutex, OnceLock, PoisonError},
    time::Duration,
};

use serde_json::Value as Json;
use zoba_doc::{At, Document, Draft, Rect};
use zoba_draw::{Format, Look, Stock};
use zoba_file::Id;
use zoba_image::Pixels;
use zoba_view::{Behind, Studio, Subject, Views, Wish};
use zoba_web::{Page, Part, Screen, Site, browser};

use crate::{
    CantRead, Layers, layers_of,
    style::{NAMES, Style},
    tree::{Element, Kid, Slice, Text},
};

/// How long a page may take to be there, and to be read. No page of the tests
/// takes nearly as long, unless the computer is a slow one.
pub(crate) const PATIENCE: Duration = Duration::from_secs(60);

/// What a small page is shown on.
pub(crate) const SMALL: Screen = Screen {
    w: 640,
    h: 480,
    density: 2.0,
    is_touched: false,
    is_dark: false,
};

/// How far apart two pixels are when anybody can see it. Letters are drawn a
/// little differently by everybody.
const CLEARLY: u8 = 40;

/// One studio for all tests, with only the Mac's fonts: tests don't ask the
/// internet for any.
static STUDIO: LazyLock<Studio> = LazyLock::new(|| Studio::with(Stock::default()).unwrap());

pub(crate) fn studio() -> &'static Studio {
    &STUDIO
}

/// Styles where only these say something.
pub(crate) fn styles(own: &[(&str, &str)]) -> Style {
    for (name, _) in own {
        assert!(NAMES.contains(name), "`{name}` isn't asked for");
    }
    Style::new(NAMES.map(|name| {
        let found = own.iter().find(|(one, _)| *one == name);
        found.map_or("", |(_, value)| value).into()
    }))
}

/// An element that no browser has seen.
pub(crate) fn element(tag: &str, [x, y, w, h]: [f64; 4], own: &[(&str, &str)]) -> Element {
    Element {
        tag: tag.to_owned(),
        rect: Rect::new(x, y, w, h),
        style: styles(own),
        ..Element::default()
    }
}

/// Words on one line of such an element.
pub(crate) fn text(words: &str, [x, y, w, h]: [f64; 4], own: &[(&str, &str)]) -> Kid {
    let units: Vec<u16> = words.encode_utf16().collect();
    Kid::Text(Text {
        slices: vec![Slice {
            start: 0,
            end: units.len(),
            rect: Rect::new(x, y, w, h),
        }],
        shown: units.clone(),
        written: units,
        style: styles(own),
        ..Text::default()
    })
}

/// A page that became layers, and what both look like.
pub(crate) struct Turned {
    pub layers: Layers,
    pub page: Pixels,
    pub own: Pixels,
}

/// A page with only this in it, and no space around it.
pub(crate) fn html(inside: &str) -> String {
    format!(
        "<!doctype html><html lang=en><meta charset=utf-8><title>A page</title>\
         <style>body{{margin:0;font:16px/24px Arial;color:#111}}</style>{inside}"
    )
}

/// How many pages are open at once. More would only wait for each other, and
/// take too long where the computer is busy with something else.
const AT_ONCE: usize = 6;

/// How many are open, and what tells that one of them no longer is.
static OPEN: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());

/// The right to have a page open.
struct Turn;

impl Turn {
    fn wait() -> Self {
        let open = OPEN.0.lock().unwrap_or_else(PoisonError::into_inner);
        let open = OPEN.1.wait_while(open, |open| *open >= AT_ONCE);
        *open.unwrap_or_else(PoisonError::into_inner) += 1;
        Self
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        *OPEN.0.lock().unwrap_or_else(PoisonError::into_inner) -= 1;
        OPEN.1.notify_one();
    }
}

/// A page on a site of its own, open in the browser that tests share.
pub(crate) struct Opened {
    pub page: Page,
    /// It is there for as long as the page.
    _site: Site,
    _turn: Turn,
}

/// Opens the first page of a site.
pub(crate) fn open(site: Site, screen: Screen) -> Opened {
    let turn = Turn::wait();
    let page = browser().open(screen).unwrap();
    let arrival = page.go(&site.at("/"), PATIENCE).unwrap();
    assert!(arrival.is_loaded);
    Opened {
        page,
        _site: site,
        _turn: turn,
    }
}

/// What is there for the pages of tests to show.
fn shown() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/test")
}

/// A site with one page that has this in it, and with the pictures and the
/// font of `assets/test`.
fn site(inside: &str) -> Site {
    let site = Site::new(&[("/", &html(inside))]);
    for file in std::fs::read_dir(shown()).unwrap() {
        let path = file.unwrap().path();
        let kind = match path.extension().and_then(|own| own.to_str()) {
            Some("png") => "image/png",
            Some("svg") => "image/svg+xml",
            Some("ttf") => "font/ttf",
            _ => continue,
        };
        let file = path.file_name().unwrap().to_str().unwrap();
        site.put(&format!("/{file}"), kind, &std::fs::read(&path).unwrap());
    }
    site
}

/// Opens a small page with this in it.
pub(crate) fn opened(inside: &str) -> Opened {
    open(site(inside), SMALL)
}

/// The pages in `assets/test` that somebody has asked for, as layers.
static GALLERY: LazyLock<Mutex<HashMap<String, Arc<OnceLock<Turned>>>>> =
    LazyLock::new(Mutex::default);

/// A page of `assets/test` as layers, and with it what its test looks at. All
/// tests share it.
pub(crate) fn gallery<T>(name: &str, look: impl FnOnce(&Turned) -> T) -> T {
    let own = {
        let mut all = GALLERY.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(all.entry(name.to_owned()).or_default())
    };
    let own = own.get_or_init(|| {
        let inside = std::fs::read_to_string(shown().join(format!("{name}.html"))).unwrap();
        let turned = turned(&inside);
        turned.leave(name);
        turned
    });
    look(own)
}

/// Turns a small page with this in it into layers.
pub(crate) fn turned(inside: &str) -> Turned {
    turned_of(&opened(inside).page, None).unwrap()
}

/// Turns an open page into layers, or something on it.
pub(crate) fn turned_of(page: &Page, what: Option<&str>) -> Result<Turned, CantRead> {
    let layers = layers_of(page, what, PATIENCE, studio())?;
    let seen = page.picture(what.map_or(Part::All, Part::Of))?;
    let seen = Pixels::read(&seen.file).unwrap();
    let own = drawn(&layers);
    Ok(Turned {
        layers,
        page: seen,
        own,
    })
}

/// A picture of layers, as sharp as those of pages.
fn drawn(layers: &Layers) -> Pixels {
    let page = Id::from_hash("page");
    let doc = Document::new("Own", Id::from_hash("own"), page);
    let mut draft = Draft::new(&doc);
    for asset in &layers.assets {
        draft.add_asset(asset.clone());
    }
    let top = draft
        .insert_json(&page.into(), At::End, &layers.layer)
        .unwrap();
    assert_eq!(draft.warnings(), &[] as &[String], "nothing odd in them");
    let (doc, _) = draft.finish();
    let view = Views::new(studio()).settled(&doc, &[top], PATIENCE);
    let wish = Wish {
        scale: Some(2.0),
        most: 16_000,
        behind: Behind::Nothing,
        ..Wish::default()
    };
    let subject = Subject::Alone(vec![top.into()]);
    let taken = view.picture(&subject, &wish, &Look::default()).unwrap();
    Pixels::of(&taken.image).unwrap()
}

impl Turned {
    /// The share of the page that looks clearly different, looked at from a
    /// little further away.
    pub fn apart(&self) -> f64 {
        let (wide, high) = (self.page.width, self.page.height);
        let own = (self.own.width, self.own.height);
        assert_eq!(own, (wide, high), "they are as large as each other");
        let half = |own: &Pixels| own.clone().sized(wide.div_ceil(2), high.div_ceil(2));
        let (page, own) = (half(&self.page), half(&self.own));
        let pairs = page
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .zip(own.data.as_chunks::<4>().0);
        let is_apart =
            |(a, b): &(&[u8; 4], &[u8; 4])| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > CLEARLY);
        #[expect(clippy::cast_precision_loss, reason = "a share of a small picture")]
        let share = pairs.filter(is_apart).count() as f64 / (page.width * page.height) as f64;
        share
    }

    /// Leaves both pictures and the layers in the folder `ZOBA_SHOTS` names, if
    /// any, to be looked at.
    pub fn leave(&self, name: &str) {
        if let Some(folder) = std::env::var_os("ZOBA_SHOTS") {
            let folder = std::path::Path::new(&folder);
            for (end, own) in [("page", &self.page), ("own", &self.own)] {
                let file = own.file(Format::Png).unwrap();
                std::fs::write(folder.join(format!("{name}-{end}.png")), file).unwrap();
            }
            let json = serde_json::to_string_pretty(&self.layers.layer).unwrap();
            std::fs::write(folder.join(format!("{name}.json")), json).unwrap();
        }
    }

    /// Checks that everything is where it was, and that no more than a share
    /// of the page looks different.
    pub fn is_like(&self, name: &str, most: f64) {
        self.leave(name);
        let apart = self.apart();
        // For looking at many at once while working on it.
        eprintln!(
            "GALLERY {name:10} {apart:.4} {} {} {:?}",
            self.layers.count, self.layers.is_same, self.layers.notes
        );
        assert!(apart <= most, "{name}: {apart:.4} of it looks different");
        assert!(self.layers.is_same, "{name}: something isn't in its place");
    }

    /// The first layer of this name, or the first text with these words.
    pub fn at(&self, name: &str) -> &Json {
        let found = self.all(&|own| own["name"] == name || words(own) == name);
        let names = || self.names();
        found
            .first()
            .unwrap_or_else(|| panic!("no {name}, only {:?}", names()))
    }

    /// All layers that are like this, from the top down.
    pub fn all<'a>(&'a self, is: &dyn Fn(&Json) -> bool) -> Vec<&'a Json> {
        fn walk<'a>(own: &'a Json, is: &dyn Fn(&Json) -> bool, to: &mut Vec<&'a Json>) {
            if is(own) {
                to.push(own);
            }
            for kid in own["children"].as_array().into_iter().flatten() {
                walk(kid, is, to);
            }
        }
        let mut found = Vec::new();
        walk(&self.layers.layer, is, &mut found);
        found
    }

    pub fn names(&self) -> Vec<String> {
        let all = self.all(&|_| true);
        all.into_iter()
            .map(|own| match own["name"].as_str() {
                Some(name) => name.to_owned(),
                None => words(own),
            })
            .collect()
    }
}

/// The words of a text.
pub(crate) fn words(own: &Json) -> String {
    match own["runs"].as_array() {
        Some(runs) => runs.iter().filter_map(|run| run["text"].as_str()).collect(),
        None => own["text"].as_str().unwrap_or_default().to_owned(),
    }
}

/// The layers in one.
pub(crate) fn kids(own: &Json) -> &[Json] {
    own["children"].as_array().map_or(&[], Vec::as_slice)
}

/// Whether two numbers are the same but for how computers count.
pub(crate) fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}
