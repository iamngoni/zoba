//
//  Zoba
//  wish.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What somebody wants a picture to be.
//!
//! A wish says what is wanted and nothing about how it is made, such as
//! `{photo: "bread on a table"}`. Until it has come true, a picture stands in
//! for it that keeps the wish.

use std::{fmt::Write as _, sync::Arc};

use serde_json::{Value as Json, json};
use zoba_doc::{FillKind, Node};
use zoba_file::{Asset, AssetData, AssetId, Color, IdMaker, JsonMap, Name};
use zoba_image::Painter;

use crate::args::{Answer, Args, short};

/// The key under which a stand-in keeps its wish.
const KEPT: &str = "wish";

/// How large a stand-in is when nobody says how large the picture will be.
const USUAL: (f64, f64) = (1_200.0, 800.0);

/// The most letters of a wish that are repeated to people.
const TOLD: usize = 60;

/// A picture to start from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// One that is here.
    Is(Arc<Asset>),
    /// One at an address on the web.
    At(Arc<str>),
}

/// A colour a drawing may have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tint {
    /// The colour.
    pub color: Color,
    /// The variable that has it, which the drawing will follow.
    pub name: Option<Name>,
}

/// What is wanted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A photo that somebody took.
    Photo(String),
    /// A painting, print or drawing from a museum.
    Art(String),
    /// A picture that is made for this.
    New(String),
    /// A flat drawing, as shapes.
    Drawing(String),
    /// Icons that go together, as shapes.
    Icons {
        /// What each one shows.
        show: Vec<String>,
        /// What they all look like.
        style: String,
    },
    /// The very picture there is.
    Is(Source),
    /// A picture with something else behind what it shows.
    Background {
        /// The picture.
        of: Source,
        /// What is to be behind it.
        shows: String,
    },
    /// A picture that is different in some way.
    Change {
        /// The picture.
        of: Source,
        /// What is different.
        how: String,
    },
    /// A picture, as shapes.
    Trace(Source),
}

impl Kind {
    /// Whether it is drawn in a few colours to become shapes.
    const fn is_drawn(&self) -> bool {
        matches!(self, Self::Drawing(_) | Self::Icons { .. })
    }
}

/// What somebody wants a picture to be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wish {
    /// What is wanted.
    pub kind: Kind,
    /// Whether what is behind the thing it shows goes away.
    pub is_cut: bool,
    /// Whether what looks like the background inside of the thing goes too.
    /// Without this, Zoba decides.
    pub holes: Option<bool>,
    /// Which one it is of those that are found, from 1. Without this it is
    /// the best that the design doesn't have yet.
    pub pick: Option<usize>,
    /// Who is to make it. Without this it is whoever the user chose.
    pub painter: Option<Painter>,
    /// The colours a drawing has. Any, when there are none.
    pub colors: Vec<Tint>,
}

/// Where a wish finds what it names.
pub(crate) trait Place {
    /// A picture by its file, ID or address, or the one there is already when
    /// nothing is named.
    fn picture(&self, name: Option<&str>) -> Answer<Source>;

    /// A colour, or a variable that has one.
    fn color(&self, text: &str) -> Answer<Tint>;

    /// The colours of the design that a drawing goes with.
    fn palette(&self) -> Vec<Tint>;
}

/// The kinds of wishes, with the other names they go by.
const KINDS: [&[&str]; 9] = [
    &["photo", "stock"],
    &["art", "painting"],
    &["new", "generate", "ai"],
    &["drawing", "illustration"],
    &["icons"],
    &["background", "replaceBackground"],
    &["change"],
    &["trace", "vectorize"],
    &["cut", "removeBackground"],
];

/// What says more about a wish.
const MORE: [&[&str]; 8] = [
    &["of", "from", "picture", "source"],
    &["clear", "transparent"],
    &["holes"],
    &["pick"],
    &["painter"],
    &["colors", "colours", "palette"],
    &["style"],
    &["cut"],
];

/// Whether an object has a wish in it.
pub(crate) fn is_wish(map: &JsonMap) -> bool {
    let is_other = map
        .get("paint")
        .or_else(|| map.get("type"))
        .is_some_and(|kind| kind != "image");
    let mut kinds = KINDS.iter().map(|names| names[0]);
    !is_other
        && kinds.any(|name| {
            map.get(name).is_some_and(|value| match value {
                Json::String(text) => !text.is_empty(),
                Json::Bool(is_on) => *is_on,
                Json::Array(_) => name == "icons",
                _ => false,
            })
        })
}

/// Takes the wish out of an object, and leaves what isn't about it.
pub(crate) fn lift(map: &mut JsonMap) -> JsonMap {
    let names = KINDS.iter().chain(&MORE).copied().flatten();
    let own = names.filter_map(|name| {
        let value = map.shift_remove(*name)?;
        Some(((*name).to_owned(), value))
    });
    own.collect()
}

impl Wish {
    /// Reads a wish.
    pub(crate) fn read(args: &mut Args, place: &dyn Place) -> Answer<Self> {
        let cut = args.take(KINDS[8]);
        let cut = cut.filter(|own| *own != Json::Bool(false));
        let mut said = KINDS[..8].iter().filter_map(|names| {
            let value = args.take(names)?;
            Some((names[0], value))
        });
        let (kind, others): (_, Vec<_>) = (said.next(), said.map(|(name, _)| name).collect());
        if let (Some((name, _)), [other, ..]) = (&kind, &others[..]) {
            return Err(format!(
                "a picture is wanted either by `{name}` or by `{other}`, not by both"
            ));
        }
        let of = args.text(MORE[0])?;
        let is_clear = args.flag(MORE[1])?.unwrap_or(false);
        let holes = args.flag(MORE[2])?;
        let pick = args.count(MORE[3])?;
        if pick == Some(0) {
            return Err("`pick` counts from 1".to_owned());
        }
        let painter = args.text(MORE[4])?.map(|name| painter(&name)).transpose()?;
        let colors = args.take_whole(MORE[5]);
        let has_style = matches!(kind, Some(("new" | "drawing" | "icons", _)));
        let style = if has_style { args.text(MORE[6])? } else { None };
        let is_cut = match &cut {
            None => is_clear,
            Some(Json::Bool(true) | Json::String(_)) => true,
            Some(other) => {
                return Err(format!(
                    "`cut` is true, or a picture to cut something out of, not {}",
                    short(other)
                ));
            }
        };
        // `cut` and `trace` may name the picture themselves.
        let named = |value: Option<&Json>| match value.and_then(Json::as_str) {
            Some(name) => place.picture(Some(name)),
            None => place.picture(of.as_deref()),
        };
        let kind = match &kind {
            None if cut.is_some() || of.is_some() => Kind::Is(named(cut.as_ref())?),
            None => {
                return Err(
                    "say what the picture is, such as {photo: \"bread on a table\"}, \
                            {new: \"…\"}, {drawing: \"…\"} or {cut: true}"
                        .to_owned(),
                );
            }
            Some(("trace", value)) => Kind::Trace(named(Some(value))?),
            Some(("icons", value)) => Kind::Icons {
                show: list(value)?,
                style: style.clone().unwrap_or_else(|| {
                    "simple solid shapes with rounded corners, friendly and clear when small"
                        .to_owned()
                }),
            },
            Some((name, value)) => {
                let words = match value {
                    Json::String(words) if !words.trim().is_empty() => words.trim().to_owned(),
                    other => {
                        return Err(format!(
                            "`{name}` takes what the picture shows in words, not {}",
                            short(other)
                        ));
                    }
                };
                // What it looks like is a part of what it shows.
                let words = match &style {
                    Some(style) => format!("{words}. Style: {}", style.trim()),
                    None => words,
                };
                match *name {
                    "photo" => Kind::Photo(words),
                    "art" => Kind::Art(words),
                    "new" => Kind::New(words),
                    "drawing" => Kind::Drawing(words),
                    "background" => Kind::Background {
                        of: place.picture(of.as_deref())?,
                        shows: words,
                    },
                    _ => Kind::Change {
                        of: place.picture(of.as_deref())?,
                        how: words,
                    },
                }
            }
        };
        let is_drawn = kind.is_drawn();
        let colors = match colors {
            Some(colors) => {
                let colors = match &colors {
                    Json::Array(_) => list(&colors)?,
                    // Any will do.
                    Json::String(word) if word == "any" => Vec::new(),
                    one => list(&json!([one]))?,
                };
                let colors = colors.iter().map(|color| place.color(color));
                colors.collect::<Answer<Vec<_>>>()?
            }
            None if is_drawn => place.palette(),
            None => Vec::new(),
        };
        Ok(Self {
            kind,
            is_cut,
            holes,
            pick,
            painter,
            colors,
        })
    }

    /// Whether it becomes shapes instead of a picture.
    #[must_use]
    pub const fn is_shapes(&self) -> bool {
        self.kind.is_drawn() || matches!(self.kind, Kind::Trace(_))
    }

    /// The picture it starts from, when it is here.
    #[must_use]
    pub const fn source(&self) -> Option<&Arc<Asset>> {
        match &self.kind {
            Kind::Is(of)
            | Kind::Trace(of)
            | Kind::Background { of, .. }
            | Kind::Change { of, .. } => match of {
                Source::Is(asset) => Some(asset),
                Source::At(_) => None,
            },
            _ => None,
        }
    }

    /// What it is, for people. `it` is the one of several that is meant.
    #[must_use]
    pub fn title(&self, it: usize) -> String {
        match &self.kind {
            Kind::Photo(words) => format!("the photo for {}", quoted(words)),
            Kind::Art(words) => format!("the art for {}", quoted(words)),
            Kind::New(words) => format!("the picture of {}", quoted(words)),
            Kind::Drawing(words) => format!("the drawing of {}", quoted(words)),
            Kind::Icons { show, .. } => {
                let shows = show.get(it).map_or("something", String::as_str);
                format!("the icon of {}", quoted(shows))
            }
            Kind::Is(of) if self.is_cut => format!("{} without its background", of.title()),
            Kind::Is(of) => of.title(),
            Kind::Background { of, shows } => {
                format!("{} in front of {}", of.title(), quoted(shows))
            }
            Kind::Change { of, how } => format!("{} changed by {}", of.title(), quoted(how)),
            Kind::Trace(of) => format!("{} as shapes", of.title()),
        }
    }

    /// What the history says when it has come true.
    #[must_use]
    pub fn deed(&self) -> String {
        match &self.kind {
            Kind::Photo(_) | Kind::Art(_) | Kind::New(_) => format!("Put in {}", self.title(0)),
            Kind::Icons { show, .. } if show.len() > 1 => {
                format!("Drew icons of {}", quoted(&show.join(", ")))
            }
            Kind::Drawing(_) | Kind::Icons { .. } => format!("Drew {}", self.title(0)),
            Kind::Is(_) if self.is_cut => "Removed a background".to_owned(),
            Kind::Is(of) => format!("Put in {}", of.title()),
            Kind::Background { shows, .. } => format!("Put {} behind a picture", quoted(shows)),
            Kind::Change { how, .. } => format!("Changed a picture by {}", quoted(how)),
            Kind::Trace(_) => "Turned a picture into shapes".to_owned(),
        }
    }

    /// A name for the picture, as files have them.
    #[must_use]
    pub fn name(&self, it: usize) -> String {
        let words = match &self.kind {
            Kind::Photo(words) | Kind::Art(words) | Kind::New(words) | Kind::Drawing(words) => {
                words.as_str()
            }
            Kind::Icons { show, .. } => show.get(it).map_or("icon", String::as_str),
            Kind::Is(of)
            | Kind::Trace(of)
            | Kind::Background { of, .. }
            | Kind::Change { of, .. } => {
                return of.name();
            }
        };
        let words = words.split_whitespace().take(6);
        words.collect::<Vec<_>>().join(" ")
    }

    /// The wish the way somebody writes it.
    #[must_use]
    pub fn json(&self) -> Json {
        let mut map = JsonMap::new();
        let mut put = |key: &str, value: Json| map.insert(key.to_owned(), value);
        match &self.kind {
            Kind::Photo(words) => put("photo", json!(words)),
            Kind::Art(words) => put("art", json!(words)),
            Kind::New(words) => put("new", json!(words)),
            Kind::Drawing(words) => put("drawing", json!(words)),
            Kind::Icons { show, style } => {
                put("icons", json!(show));
                put("style", json!(style))
            }
            Kind::Is(of) => put("of", of.json()),
            Kind::Background { of, shows } => {
                put("background", json!(shows));
                put("of", of.json())
            }
            Kind::Change { of, how } => {
                put("change", json!(how));
                put("of", of.json())
            }
            Kind::Trace(of) => put("trace", of.json()),
        };
        if self.is_cut {
            put("cut", json!(true));
        }
        if let Some(holes) = self.holes {
            put("holes", json!(holes));
        }
        if let Some(pick) = self.pick {
            put("pick", json!(pick));
        }
        if let Some(painter) = self.painter {
            put("painter", json!(painter));
        }
        if !self.colors.is_empty() {
            let colors = self.colors.iter().map(|tint| match &tint.name {
                Some(name) => format!("${name}"),
                None => tint.color.to_string(),
            });
            put("colors", colors.collect());
        } else if self.kind.is_drawn() {
            // Without a word about them it would be those of the design.
            put("colors", json!("any"));
        }
        Json::Object(map)
    }

    /// A picture that stands in for it until it is there. What changes a
    /// picture shows that one for so long.
    #[must_use]
    pub fn stand_in(&self, it: usize, size: Option<(f64, f64)>) -> Asset {
        let mut made = match self.source() {
            Some(source) => Asset::clone(source),
            None => blank(size.unwrap_or(USUAL)),
        };
        let slug = AssetId::for_content(&self.name(it), &[]);
        let mark = IdMaker::default().next(|_| false);
        // No two are the same, also when they are for the same thing.
        let id = format!("wait-{}-{mark}", slug.name());
        made.id = id.parse().unwrap_or(made.id);
        let mut wish = JsonMap::from_iter([(KEPT.to_owned(), self.json())]);
        if matches!(self.kind, Kind::Icons { .. }) {
            wish.insert("which".to_owned(), json!(it + 1));
        }
        made.extra = Some(wish.into());
        made
    }
}

/// The wish that a picture stands in for. `None` when it is a picture of its
/// own.
#[must_use]
pub fn wished(asset: &Asset) -> Option<&Json> {
    asset.extra.as_ref()?.get(KEPT)
}

/// Who made a picture that somebody found, as people write that, and whether
/// they have to be named where it is shown.
#[must_use]
pub fn credit(asset: &Asset) -> Option<(String, bool)> {
    let credit = asset.extra.as_ref()?.get("credit")?;
    let part = |name: &str| credit[name].as_str().filter(|own| !own.is_empty());
    let title = part("title")?;
    let by = part("by").map_or_default(|by| format!(" by {by}"));
    let licence = part("licence").map_or_default(|own| format!(", {own}"));
    let is_needed = credit["needed"].as_bool().unwrap_or(false);
    Some((format!("\"{title}\"{by}{licence}"), is_needed))
}

/// The pictures in a layer that stand in for something, as it is laid out.
pub(crate) fn stand_ins(node: &Node) -> Vec<AssetId> {
    let mut found: Vec<AssetId> = Vec::new();
    node.walk(&mut |own| {
        let borders = own.borders.iter().flat_map(|border| border.fills.iter());
        for fill in own.fills.iter().chain(borders) {
            if let FillKind::Image { asset, .. } = &fill.kind
                && wished(asset).is_some()
                && !found.contains(&asset.id)
            {
                found.push(asset.id.clone());
            }
        }
    });
    found
}

impl Source {
    fn title(&self) -> String {
        match self {
            Self::Is(asset) => format!("`{}`", asset.id.name()),
            Self::At(address) => format!("the picture at {}", host(address)),
        }
    }

    /// Without what is only there for the web, such as `photo.jpg?w=300`.
    fn name(&self) -> String {
        match self {
            Self::Is(asset) => asset.id.name().to_owned(),
            Self::At(address) => {
                let path = address.split(['?', '#']).next().unwrap_or_default();
                let path = path.split_once("://").map_or(path, |(_, rest)| rest);
                let last = path.trim_end_matches('/').rsplit_once('/');
                let last = last.map_or(host(address), |(_, last)| last);
                last.rsplit_once('.')
                    .map_or(last, |(stem, _)| stem)
                    .to_owned()
            }
        }
    }

    fn json(&self) -> Json {
        match self {
            Self::Is(asset) => json!(asset.id.as_str()),
            Self::At(address) => json!(**address),
        }
    }
}

/// The site an address leads to.
pub(crate) fn host(address: &str) -> &str {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    rest.split(['/', '?', '#']).next().unwrap_or(rest)
}

/// Whether a text is an address on the web.
pub(crate) fn is_address(text: &str) -> bool {
    let start = text.trim_start().get(..8).map(str::to_ascii_lowercase);
    start.is_some_and(|start| start.starts_with("https://") || start.starts_with("http://"))
}

/// A painter by its name.
fn painter(name: &str) -> Answer<Painter> {
    Painter::named(name).ok_or_else(|| {
        let all = Painter::ALL.map(|own| format!("\"{}\"", own.title().to_lowercase()));
        format!("`painter` is {}, not \"{name}\"", all.join(" or "))
    })
}

fn list(value: &Json) -> Answer<Vec<String>> {
    let one = |value: &Json| {
        // Pen pairs each one with its layer.
        let words = value.as_str().or_else(|| value["subject"].as_str());
        let words = words.map(str::trim).filter(|words| !words.is_empty());
        words
            .map(ToOwned::to_owned)
            .ok_or_else(|| format!("expected words, not {}", short(value)))
    };
    match value {
        Json::Array(all) if !all.is_empty() => all.iter().map(one).collect(),
        Json::Array(_) => Err("the list is empty".to_owned()),
        single => Ok(vec![one(single)?]),
    }
}

/// Some words, as people quote them.
pub(crate) fn quoted(words: &str) -> String {
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    match words.char_indices().nth(TOLD) {
        Some((end, _)) => {
            let start = &words[..end];
            // Half a word looks like a mistake.
            let start = start.rsplit_once(' ').map_or(start, |(start, _)| start);
            format!("“{}…”", start.trim_end_matches([',', '.', ';', ':']))
        }
        None => format!("“{words}”"),
    }
}

/// A calm picture with a sign that says there will be one.
fn blank((w, h): (f64, f64)) -> Asset {
    let [w, h] = [w, h].map(|side| side.round().clamp(1.0, 4_000.0));
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" \
         viewBox=\"0 0 {w} {h}\"><rect width=\"{w}\" height=\"{h}\" fill=\"#8B94A3\" \
         fill-opacity=\".16\"/>"
    );
    let least = w.min(h);
    if least >= 40.0 {
        let sign = least * 0.22;
        let (x, y) = ((w - sign) / 2.0, (h - sign) / 2.0);
        // Writing to a string can't fail.
        let _ = write!(
            svg,
            "<g transform=\"translate({x:.1} {y:.1}) scale({:.3})\" fill=\"none\" \
             stroke=\"#8B94A3\" stroke-opacity=\".6\" stroke-width=\"1.5\" \
             stroke-linecap=\"round\" stroke-linejoin=\"round\"><rect x=\"3\" y=\"3\" \
             width=\"18\" height=\"18\" rx=\"2\"/><circle cx=\"9\" cy=\"9\" r=\"2\"/><path \
             d=\"m21 15-3.09-3.09a2 2 0 0 0-2.82 0L6 21\"/></g>",
            sign / 24.0
        );
    }
    svg.push_str("</svg>");
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "between 1 and 4,000"
    )]
    let size = (w as u32, h as u32);
    Asset {
        size: Some(size),
        ..Asset::text("wait.svg", "image/svg+xml", &svg)
    }
}

/// The bytes of a picture that a design has.
pub(super) fn bytes(asset: &Asset, folder: Option<&std::path::Path>) -> Answer<Vec<u8>> {
    match &asset.data {
        AssetData::Bytes(bytes) => Ok(bytes.to_vec()),
        AssetData::Text(text) => Ok(text.as_bytes().to_vec()),
        AssetData::File(file) => {
            let path = folder.map_or_else(|| (&**file).into(), |own| own.join(&**file));
            std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))
        }
        AssetData::Stored(_) => Err(format!("`{}` isn't here", asset.id)),
    }
}

#[cfg(test)]
#[path = "wish_tests.rs"]
mod tests;
