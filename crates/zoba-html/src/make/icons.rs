//
//  Zoba
//  icons.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Finds out which drawings of a page are icons of a collection, so that they
//! can be exchanged and take another weight.

use std::borrow::Cow;

use serde_json::json;
use zoba_draw::{icon, icon_drawn_as, icon_font, icon_weight};
use zoba_file::{Color, JsonMap, Pack};

use crate::{
    piece::number,
    tree::{Element, Kid, Shown},
};

/// A small SVG, as far as it can be an icon.
struct Drawn<'a> {
    /// What its outermost element says.
    root: &'a str,
    /// The outlines in it, when it has nothing else.
    paths: Option<Vec<&'a str>>,
    /// Whether all of it looks the same.
    is_even: bool,
}

/// What an attribute in a tag says.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = tag;
    loop {
        let at = rest.find(name)?;
        let before = rest[..at].chars().last();
        let after = &rest[at + name.len()..];
        if before.is_some_and(char::is_whitespace)
            && let Some(own) = after.strip_prefix("=\"")
        {
            return own.split('"').next();
        }
        rest = after;
    }
}

impl<'a> Drawn<'a> {
    fn read(svg: &'a str) -> Option<Self> {
        let mut tags = svg.split('<').skip(1).filter(|own| !own.starts_with('/'));
        let root = tags.next()?.split('>').next()?;
        let mut paths = Some(Vec::new());
        let mut is_even = true;
        for tag in tags {
            let tag = tag.split('>').next().unwrap_or_default();
            let is = |name: &str| {
                let own = tag.strip_prefix(name);
                own.is_some_and(|own| own.is_empty() || own.starts_with([' ', '/']))
            };
            if is("title") {
                continue;
            }
            let own = [
                " fill=",
                " stroke=",
                " stroke-width=",
                " opacity=",
                " transform=",
            ];
            is_even &= !own.iter().any(|name| tag.contains(name));
            match (attribute(tag, "d").filter(|_| is("path")), &mut paths) {
                (Some(path), Some(all)) => all.push(path),
                _ => paths = None,
            }
        }
        Some(Self {
            root,
            paths,
            is_even,
        })
    }

    /// The colour of its lines, or of what it fills.
    fn color(&self) -> Option<Color> {
        let own = |name: &str| attribute(self.root, name).filter(|own| *own != "none");
        // What says nothing is filled with black.
        let stroke = own("stroke");
        if attribute(self.root, "fill").is_none() && stroke.is_none() {
            return Some(Color::BLACK);
        }
        stroke.or_else(|| own("fill"))?.parse().ok()
    }

    /// How thick its lines are in a box of 24.
    fn line(&self) -> Option<f32> {
        attribute(self.root, "stroke").filter(|own| *own != "none")?;
        let own = attribute(self.root, "stroke-width").unwrap_or("1");
        own.trim_end_matches("px").parse().ok()
    }
}

/// The collection that a word stands for, as its makers and Iconify write it.
fn pack(word: &str) -> Option<Pack> {
    let word = if word == "ph" { "phosphor" } else { word };
    Pack::from_word(word)
}

/// The icon that an element says it is: `data-icon="lucide:check"`, or
/// `class="lucide lucide-check"`.
fn told(own: &Element) -> Option<(Pack, String)> {
    let data = own.attribute("data-icon").and_then(|own| {
        let (word, name) = own.split_once(':')?;
        Some((pack(word)?, name))
    });
    let classes = own.attribute("class").unwrap_or_default();
    let class = classes.split_whitespace().find_map(|class| {
        let (start, name) = class.split_once('-')?;
        let pack = pack(start).filter(|own| matches!(own, Pack::Lucide | Pack::Feather))?;
        Some((pack, name))
    });
    data.into_iter().chain(class).find_map(|(pack, name)| {
        // One that another collection fills in for isn't the same drawing.
        let found = icon(pack, name).filter(|own| own.pack == pack)?;
        let is_whole = icon_font(pack).is_some() || found.name == name;
        // Endings such as `-fill` are part of what it is called.
        let name = if is_whole { found.name } else { name };
        Some((pack, name.to_owned()))
    })
}

/// The icon that a sign of a font of icons is, when the classes of its element
/// say it as the makers of the font want it: `ph-bold ph-house`.
fn classed(own: &Element) -> Option<(Pack, String, f32)> {
    const WAYS: [(&str, &str, f32); 5] = [
        ("thin", "", 100.0),
        ("light", "", 300.0),
        ("bold", "", 700.0),
        ("fill", "-fill", 400.0),
        ("duotone", "-duotone", 400.0),
    ];
    let (mut ending, mut weight, mut found) = ("", 400.0, None);
    let classes = own.attribute("class").unwrap_or_default();
    for word in classes.split_whitespace() {
        let Some(word) = word.strip_prefix("ph-") else {
            continue;
        };
        if let Some(way) = WAYS.iter().find(|(name, ..)| *name == word) {
            (_, ending, weight) = *way;
        } else {
            found = found.or_else(|| icon(Pack::Phosphor, word));
        }
    }
    let phosphor = found.map(|own| (own.pack, format!("{}{ending}", own.name), weight));
    phosphor.or_else(|| told(own).map(|(pack, name)| (pack, name, 400.0)))
}

/// The keys of the icon that a drawing in a page is, if it is one.
pub(super) fn known(own: &Element, svg: &str) -> Option<JsonMap> {
    let drawn = Drawn::read(svg).filter(|own| own.is_even)?;
    let color = drawn.color()?;
    let found = told(own).map(|(pack, name)| {
        let line = drawn
            .line()
            .filter(|_| matches!(pack, Pack::Lucide | Pack::Feather));
        let said = own
            .attribute("data-weight")
            .and_then(|own| own.parse().ok());
        (pack, Cow::from(name), line.map(icon_weight).or(said))
    });
    let (pack, name, weight) = found.or_else(|| {
        let (icon, name, weight) = icon_drawn_as(drawn.paths.as_ref()?)?;
        let line = drawn.line().filter(|_| icon.pack != Pack::Phosphor);
        Some((icon.pack, name, Some(line.map_or(weight, icon_weight))))
    })?;
    Some(keys(pack, &name, weight, color))
}

/// The keys of an icon.
fn keys(pack: Pack, name: &str, weight: Option<f32>, color: Color) -> JsonMap {
    let mut keys = JsonMap::new();
    let mut set = |key: &str, value: serde_json::Value| drop(keys.insert(key.to_owned(), value));
    set("type", json!("icon"));
    set("pack", json!(pack.word()));
    set("icon", json!(name));
    if let Some(weight) = weight.filter(|own| (own - 400.0).abs() > 0.5) {
        set("weight", number(f64::from(weight.round())));
    }
    set("fill", json!(color.to_string()));
    keys
}

/// The icon that letters in a font of icons are: `home` in Material Symbols.
pub(super) fn lettered(own: &Element) -> Option<JsonMap> {
    if own.extra.shown == Shown::Glyph
        && let Some((pack, name, weight)) = classed(own)
    {
        let color = own.style.color("color").unwrap_or_default();
        return Some(keys(pack, &name, Some(weight), color));
    }
    let family = own.style.get("font-family").to_lowercase();
    let first = family.split(',').next()?.trim_matches(['"', '\'', ' ']);
    let pack = match first {
        "material symbols rounded" | "material icons round" => Pack::MaterialRounded,
        "material symbols sharp" | "material icons sharp" => Pack::MaterialSharp,
        "material symbols outlined" | "material icons outlined" | "material icons" => {
            Pack::MaterialOutlined
        }
        _ => return None,
    };
    let [Kid::Text(text)] = own.kids.as_slice() else {
        return None;
    };
    let name = String::from_utf16_lossy(&text.written);
    let found = icon(pack, name.trim())?;
    let color = own.style.color("color").unwrap_or_default();
    let weight = own.style.number("font-weight");
    #[expect(clippy::cast_possible_truncation, reason = "a weight")]
    let weight = (weight > 0.0).then_some(weight as f32);
    Some(keys(pack, found.name, weight, color))
}

#[cfg(test)]
#[path = "icons_tests.rs"]
mod tests;
