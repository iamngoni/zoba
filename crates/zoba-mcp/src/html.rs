//
//  Zoba
//  html.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns pages into layers: one on the web, a file, or HTML that somebody
//! writes.

use std::{
    cell::Cell,
    fs,
    io::{self, Write as _},
    path::{Path, PathBuf},
    thread::{self, ScopedJoinHandle},
    time::{Duration, Instant},
};

use serde_json::Value as Json;
use tempfile::TempPath;
use thiserror::Error;
use zoba_file::{Device, JsonMap};
use zoba_html::{CantRead, Layers, layers_in, layers_of};
use zoba_layout::screen as natural;
use zoba_web::{CantBrowse, Page, Screen, address_of, of_file, unescaped};

use crate::{
    Desk,
    args::{Answer, Args, short},
};

/// How long a page may take to be there.
const TO_COME: Duration = Duration::from_secs(20);

/// How long everything may take, from asking for a page to its last picture.
/// Programs that agents are in mostly give up after a minute.
const MOST: Duration = Duration::from_secs(48);

/// How many pages are read at once.
const AT_ONCE: usize = 4;

/// The schemes that addresses of pages have. Others run something, or show
/// what is the browser's own.
const SCHEMES: [&str; 4] = ["http:", "https:", "file:", "data:"];

/// The most pixels a picture of a page has. More takes too long and too much
/// memory.
const PIXELS: f64 = 16e6;

/// What makes the styles for Tailwind's classes.
const TAILWIND: &str = "https://cdn.jsdelivr.net/npm/@tailwindcss/browser@4";

/// Classes that only Tailwind has.
const ITS_OWN: [&str; 22] = [
    "items-center",
    "items-start",
    "justify-between",
    "font-medium",
    "font-semibold",
    "text-xs",
    "text-sm",
    "text-lg",
    "text-xl",
    "text-2xl",
    "text-3xl",
    "text-4xl",
    "rounded-md",
    "rounded-lg",
    "rounded-xl",
    "rounded-2xl",
    "rounded-full",
    "tracking-tight",
    "leading-tight",
    "min-h-screen",
    "max-w-md",
    "flex-col",
];

/// Why a page can't become layers.
#[derive(Debug, Error)]
pub enum CantTurn {
    /// There is no page like that.
    #[error("`{0}` is neither HTML nor a file or an address that has some")]
    NoPage(String),
    /// Its address leads to something else.
    #[error("`{0}` isn't the address of a page on the web or on this computer")]
    NotAPage(String),
    /// The browser can't open or read it.
    #[error(transparent)]
    Read(#[from] CantRead),
    /// HTML that somebody writes has to be a file first.
    #[error("the HTML can't be written down: {0}")]
    Disk(#[from] io::Error),
}

impl From<CantBrowse> for CantTurn {
    fn from(error: CantBrowse) -> Self {
        Self::Read(error.into())
    }
}

/// A page that somebody wants as layers, and how it is seen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WebPage {
    /// Its address, a file, or HTML itself.
    pub from: String,
    /// Where files are that it names.
    pub folder: PathBuf,
    /// The part of it that is wanted, as a CSS selector. Without one it is all
    /// of it.
    pub part: Option<String>,
    /// How wide the window is. Without this it is as on the device.
    pub w: Option<f64>,
    /// How high the window is.
    pub h: Option<f64>,
    /// What it is seen on. Without this it is a computer.
    pub device: Option<Device>,
    /// Whether whoever looks prefers dark pages.
    pub is_dark: bool,
}

impl WebPage {
    /// Takes what is said about how a page is seen. A size such as "fill" is
    /// one of the layer, so that stays.
    pub(crate) fn take(from: String, folder: &Path, keys: &mut JsonMap) -> Answer<Self> {
        let mut side = |names: [&str; 2]| {
            let name = names.into_iter().find(|name| keys.contains_key(*name))?;
            let own = keys[name].as_f64()?;
            keys.shift_remove(name);
            Some(own)
        };
        let (w, h) = (side(["w", "width"]), side(["h", "height"]));
        if [w, h].into_iter().flatten().any(|own| own < 1.0) {
            return Err("a page needs a size above zero".to_owned());
        }
        let mut args = Args::new(std::mem::take(keys));
        let device = device(&mut args)?;
        let part = args.text(&["part", "selector"])?;
        let is_dark = args.flag(&["dark"])?.unwrap_or(false);
        *keys = args.rest();
        Ok(Self {
            from,
            folder: folder.to_owned(),
            part: part.filter(|own| !own.trim().is_empty()),
            w,
            h,
            device,
            is_dark,
        })
    }

    /// Whether this is HTML, not where some is.
    pub(crate) fn is_html(&self) -> bool {
        is_html(&self.from)
    }

    /// Whether there may be such a page. Nobody looks for it yet.
    ///
    /// # Errors
    ///
    /// Says what it is instead.
    pub fn check(&self) -> Result<(), CantTurn> {
        if self.is_html() {
            return Ok(());
        }
        self.address().map(drop)
    }

    /// What to call it, such as `stripe.com/pricing` or `localhost:3000`.
    #[must_use]
    pub fn name(&self) -> String {
        called(&self.place())
    }

    /// The same as a file can be called everywhere.
    #[must_use]
    pub fn file_name(&self) -> String {
        name_of(&self.place())
    }

    /// Its address, or nothing when it has none.
    fn place(&self) -> String {
        let own = Some(self).filter(|own| !own.is_html());
        own.and_then(|own| own.address().ok()).unwrap_or_default()
    }

    /// The screen it is seen on.
    fn screen(&self) -> Screen {
        let device = self.device.unwrap_or(Device::Desktop);
        let own = natural(device);
        // Whoever only says how wide it is mostly means a phone or a tablet.
        let high = match self.w {
            Some(w) if self.device.is_none() && w <= 500.0 => natural(Device::Phone).1,
            Some(w) if self.device.is_none() && w <= 1_000.0 => natural(Device::Tablet).1,
            _ => own.1,
        };
        let side = |own: f64| own.round().clamp(1.0, 10_000.0);
        let (w, h) = (side(self.w.unwrap_or(own.0)), side(self.h.unwrap_or(high)));
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to what browsers can"
        )]
        Screen {
            w: w as u32,
            h: h as u32,
            density: (PIXELS / (w * h)).sqrt().clamp(0.5, 2.0),
            is_touched: device != Device::Desktop,
            is_dark: self.is_dark,
        }
    }

    /// Where it is, when it isn't HTML itself.
    fn address(&self) -> Result<String, CantTurn> {
        let words = || self.from.trim().to_owned();
        let address = address_of(&self.from, &self.folder);
        let address = address.ok_or_else(|| CantTurn::NoPage(words()))?;
        let is_page = SCHEMES.iter().any(|scheme| {
            let start = address.get(..scheme.len());
            start.is_some_and(|start| start.eq_ignore_ascii_case(scheme))
        });
        is_page
            .then_some(address)
            .ok_or_else(|| CantTurn::NotAPage(words()))
    }
}

/// The most letters in the name of a page.
const NAMED: usize = 60;

/// What a page is called that has nothing to go by.
const UNNAMED: &str = "Page";

/// What to call a design that is made of a page, such as `stripe.com pricing`.
/// A file can have this name everywhere.
#[must_use]
pub fn name_of(address: &str) -> String {
    let own = called(address);
    let is_apart = |own: char| own.is_whitespace() || "<>:\"/\\|?*".contains(own);
    let words: Vec<&str> = own.split(is_apart).filter(|own| !own.is_empty()).collect();
    match words.join(" ").trim_matches(['.', ' ']) {
        "" => UNNAMED.to_owned(),
        name => name.to_owned(),
    }
}

/// What to call a page: its address without what every address has, or the name
/// of its file.
fn called(address: &str) -> String {
    let address = address.trim();
    if address.starts_with("data:") {
        return UNNAMED.to_owned();
    }
    let (scheme, rest) = address.split_once("://").unwrap_or(("", address));
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let rest = unescaped(rest.trim_end_matches('/'));
    let ending = |own: &&str| rest.to_lowercase().ends_with(own);
    let ending = [".html", ".htm", ".php"].iter().find(|own| ending(own));
    let rest = &rest[..rest.len() - ending.map_or(0, |own| own.len())];
    // The page that a folder shows first is called after the folder.
    let folder = rest.strip_suffix("/index").filter(|own| !own.is_empty());
    let rest = folder.unwrap_or(rest);
    let rest = match scheme {
        "file" => rest.rsplit('/').next().unwrap_or_default(),
        _ => rest.strip_prefix("www.").unwrap_or(rest),
    };
    let plain = |own: char| if own.is_control() { ' ' } else { own };
    let name: String = rest.chars().map(plain).take(NAMED).collect();
    match name.trim_matches(['/', '.', ' ']) {
        "" => UNNAMED.to_owned(),
        name => name.to_owned(),
    }
}

/// Takes the device somebody names.
fn device(args: &mut Args) -> Answer<Option<Device>> {
    let Some(name) = args.text(&["device"])? else {
        return Ok(None);
    };
    let known = Device::from_word(name.trim().to_lowercase().as_str());
    known.map(Some).ok_or_else(|| {
        let all: Vec<&str> = Device::ALL.iter().map(|own| own.word()).collect();
        let given = short(&Json::String(name));
        format!("`device` is one of {}, not {given}", all.join(", "))
    })
}

/// HTML that somebody wrote, as a file that a browser can open. The file is
/// gone with this.
#[derive(Debug)]
pub(crate) struct Written {
    path: TempPath,
    /// Whether it is a piece of a page, not a whole one.
    pub is_piece: bool,
    /// Whether Tailwind's script was put in.
    has_tailwind: bool,
}

/// Whether this is HTML, not where some is.
pub(crate) fn is_html(from: &str) -> bool {
    from.contains('<') && !from.trim_start().starts_with("data:")
}

impl Written {
    /// Writes HTML down in the folder `to`. What it names is looked for in
    /// `folder`. A piece is as wide as what is in it when nobody says how wide.
    pub fn new(html: &str, folder: &Path, w: Option<f64>, to: &Path) -> io::Result<Self> {
        let html = html.replace("className=", "class=");
        let lower = html.to_ascii_lowercase();
        let is_piece = !["<html", "<body", "<head", "<!doctype"]
            .iter()
            .any(|tag| lower.contains(tag));
        let mut head = String::new();
        if !lower.contains("<base") {
            head = format!("<base href=\"{}/\">", of_file(folder).trim_end_matches('/'));
        }
        // Phones show a page that doesn't say this as a small desktop.
        if !lower.contains("viewport") {
            head.push_str("<meta name=\"viewport\" content=\"width=device-width\">");
        }
        let has_tailwind = wants_tailwind(&html);
        if has_tailwind {
            head.push_str("<script src=\"");
            head.push_str(TAILWIND);
            head.push_str("\"></script>");
        }
        let text = if is_piece {
            let wide = if w.is_some() { "auto" } else { "max-content" };
            format!(
                "<!doctype html><html><head><meta charset=\"utf-8\">{head}<style>body{{margin:0;\
                 width:{wide};font-family:Inter,system-ui}}</style></head><body>{html}</body>\
                 </html>"
            )
        } else {
            let at = start_of_head(&lower);
            // Without this, letters beyond ASCII would come out wrong.
            let set = if lower.contains("charset") {
                ""
            } else {
                "<meta charset=\"utf-8\">"
            };
            format!("{}{set}{head}{}", &html[..at], &html[at..])
        };
        let mut file = tempfile::Builder::new();
        fs::create_dir_all(to)?;
        let mut file = file.prefix("zoba-").suffix(".html").tempfile_in(to)?;
        file.write_all(text.as_bytes())?;
        Ok(Self {
            path: file.into_temp_path(),
            is_piece,
            has_tailwind,
        })
    }

    /// Where it is.
    pub fn address(&self) -> String {
        of_file(&self.path)
    }

    /// What there is to say once a page shows it.
    pub fn note(&self, page: &Page) -> Option<String> {
        const MADE: &str = "[...document.querySelectorAll('style')]\
             .some((own) => own.textContent.includes('tailwindcss'))";
        if !self.has_tailwind {
            return None;
        }
        let is_made = page.run(MADE).is_ok_and(|own| own == true);
        Some(if is_made {
            "Its classes are Tailwind's, so Tailwind's script made their styles".to_owned()
        } else {
            format!(
                "Its classes are Tailwind's, but {TAILWIND} can't be reached, so they did nothing"
            )
        })
    }
}

/// Where the head of a page begins, or where it would.
fn start_of_head(lower: &str) -> usize {
    let after = |tag: &str| {
        let start = lower.find(tag)?;
        Some(start + lower[start..].find('>')? + 1)
    };
    after("<head")
        .or_else(|| after("<html"))
        .or_else(|| after("<!doctype"))
        .unwrap_or(0)
}

/// Whether HTML has classes that only Tailwind has, and nothing that makes
/// styles for them.
fn wants_tailwind(html: &str) -> bool {
    if html.contains("tailwind") || html.contains("rel=\"stylesheet\"") {
        return false;
    }
    let lists = html.split("class=").skip(1).filter_map(|rest| {
        let quote = rest.chars().next().filter(|own| "\"'".contains(*own))?;
        rest[1..].split(quote).next()
    });
    let is_its_own = |class: &&str| {
        // Without what it is for, as in `md:text-xl`.
        let own = class.rsplit(':').next().unwrap_or_default();
        let is_shade = |own: &str| {
            let mut parts = own.split('-');
            let kind = parts.next().unwrap_or_default();
            let shade = parts.next_back().unwrap_or_default();
            let shade = shade.split('/').next().unwrap_or_default();
            ["bg", "text", "border", "from", "to", "via", "ring"].contains(&kind)
                && parts.next().is_some()
                && matches!(shade.parse(), Ok(50 | 950 | 100..=900))
        };
        ITS_OWN.contains(&own) || is_shade(own)
    };
    let mut found: Vec<&str> = lists
        .flat_map(str::split_whitespace)
        .filter(is_its_own)
        .collect();
    found.sort_unstable();
    found.dedup();
    let is_made = |class: &&str| html.contains(&format!(".{class}"));
    found.len() >= 2 && !found.iter().any(is_made)
}

impl Desk {
    /// Turns a page into layers. This takes a few seconds, and up to a minute
    /// for a long page on which much moves.
    ///
    /// # Errors
    ///
    /// Says why it can't be opened, or what is missing for that.
    pub fn layers(&self, wanted: &WebPage) -> Result<Layers, CantTurn> {
        self.turned(wanted, &|| ())
    }

    /// The same for several pages, some of them at once, in this order.
    /// `arrived` is called for each that is there and only has to be read, or
    /// that never will be there.
    #[must_use]
    pub fn all_layers(
        &self,
        wanted: &[WebPage],
        arrived: &(dyn Fn() + Sync),
    ) -> Vec<Result<Layers, CantTurn>> {
        let some = wanted.chunks(AT_ONCE).flat_map(|some| {
            thread::scope(|scope| {
                let turned = |page| {
                    let is_told = Cell::new(false);
                    let own = self.turned(page, &|| {
                        is_told.set(true);
                        arrived();
                    });
                    if !is_told.get() {
                        arrived();
                    }
                    own
                };
                let going = some.iter().map(|page| scope.spawn(move || turned(page)));
                let going: Vec<_> = going.collect();
                let done = going.into_iter().map(ScopedJoinHandle::join);
                done.map(|own| own.unwrap_or_else(|_| Err(CantRead::Odd.into())))
                    .collect::<Vec<_>>()
            })
        });
        some.collect()
    }

    fn turned(&self, wanted: &WebPage, arrived: &dyn Fn()) -> Result<Layers, CantTurn> {
        let start = Instant::now();
        let written = wanted.is_html().then(|| {
            let to = self.browser().folder();
            Written::new(&wanted.from, &wanted.folder, wanted.w, &to)
        });
        let written = written.transpose()?;
        let address = match &written {
            Some(written) => written.address(),
            None => wanted.address()?,
        };
        let page = self.browser().open(wanted.screen())?;
        let arrival = page.go(&address, TO_COME)?;
        arrived();
        let left = MOST.saturating_sub(start.elapsed());
        let part = wanted.part.as_deref();
        let is_piece = written.as_ref().is_some_and(|own| own.is_piece);
        let mut layers = if is_piece && part.is_none() {
            layers_in(&page, left, self.studio())?
        } else {
            layers_of(&page, part, left, self.studio())?
        };
        if arrival.status >= 400 {
            let line = format!(
                "The server answered {}, so this may not be the page",
                arrival.status
            );
            layers.notes.insert(0, line);
        }
        let (screen, wide) = (page.screen(), layers.layer["w"].as_f64());
        if screen.is_touched && wide.is_some_and(|wide| wide > f64::from(screen.w) * 1.5) {
            let line = "It isn't made for phones: without <meta name=\"viewport\" \
                        content=\"width=device-width\"> they show it as wide as on a desktop";
            layers.notes.push(line.to_owned());
        }
        layers.notes.extend(written.and_then(|own| own.note(&page)));
        Ok(layers)
    }
}

#[cfg(test)]
#[path = "html_tests.rs"]
mod tests;
