//
//  Zoba
//  html.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns HTML into layers: what somebody writes, a file, or a page on the web.

use std::{io::Write as _, path::Path, time::Duration};

use serde_json::Value as Json;
use tempfile::TempPath;
use zoba_file::{Device, JsonMap};
use zoba_html::{Layers, layers_in, layers_of};
use zoba_layout::screen as natural;
use zoba_web::{Page, Screen, address_of, of_file};

use crate::{
    Desk,
    args::{Answer, Args, short},
    pages::screen,
};

/// How long a page may take to be there.
const TO_COME: Duration = Duration::from_secs(25);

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

/// The window that HTML is seen in, as far as somebody says.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Window {
    pub w: Option<f64>,
    pub h: Option<f64>,
    pub device: Option<Device>,
}

impl Window {
    /// Takes what is said about it. A size such as "fill" is one of the layer,
    /// so that stays.
    pub fn take(keys: &mut JsonMap) -> Answer<Self> {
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
        *keys = args.rest();
        Ok(Self { w, h, device })
    }

    /// The screen that is, which is a computer's when nobody says.
    pub fn screen(&self) -> Screen {
        let device = self.device.unwrap_or(Device::Desktop);
        let own = natural(device);
        // Whoever only says how wide it is mostly means a phone or a tablet.
        let high = match self.w {
            Some(w) if self.device.is_none() && w <= 500.0 => natural(Device::Phone).1,
            Some(w) if self.device.is_none() && w <= 1_000.0 => natural(Device::Tablet).1,
            _ => own.1,
        };
        let size = (self.w.unwrap_or(own.0), self.h.unwrap_or(high));
        screen(size, device, false).unwrap_or_default()
    }
}

/// Takes the device somebody names.
pub(crate) fn device(args: &mut Args) -> Answer<Option<Device>> {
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
    /// Writes HTML down. What it names is looked for in `folder`. A piece is as
    /// wide as what is in it when nobody says how wide.
    pub fn new(html: &str, folder: &Path, w: Option<f64>) -> Answer<Self> {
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
        let failed = |error: std::io::Error| format!("the HTML can't be written down: {error}");
        let mut file = tempfile::Builder::new();
        let file = file.prefix("zoba-").suffix(".html").tempfile();
        let mut file = file.map_err(failed)?;
        file.write_all(text.as_bytes()).map_err(failed)?;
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
    /// Turns HTML into layers. `from` is its text, a file, or an address, and
    /// `folder` is where files are that it names.
    pub(crate) fn html(&self, from: &str, folder: &Path, window: Window) -> Answer<Layers> {
        let written = is_html(from).then(|| Written::new(from, folder, window.w));
        let written = written.transpose()?;
        let address = match &written {
            Some(written) => written.address(),
            None => address_of(from, folder).ok_or_else(|| {
                format!(
                    "`{}` is neither HTML nor a file or an address that has some",
                    from.trim()
                )
            })?,
        };
        let page = self.pages().lend(window.screen())?;
        let arrival = page.go(&address, TO_COME);
        let arrival = arrival.map_err(|error| error.to_string())?;
        let is_piece = written.as_ref().is_some_and(|own| own.is_piece);
        let layers = if is_piece {
            layers_in(&page, self.studio())
        } else {
            layers_of(&page, None, self.studio())
        };
        let mut layers = layers.map_err(|error| error.to_string())?;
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
