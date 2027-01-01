//
//  Zoba
//  whole.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Whole pages: what goes around the layers, and the fonts they need.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fmt::Write as _,
};

use zoba_doc::{FillKind, Node, Shape, TextStyle, expand};
use zoba_draw::{FontAxis, Fonts, Look};
use zoba_file::Path;
use zoba_fonts::known;
use zoba_view::{NoPicture, View};

use super::{
    Said, Writer,
    element::{Element, escaped},
    pictures::Picture,
    sheet::{Rules, block, reset},
    style::{Style, number},
    tailwind::Dresser,
    vars::Vars,
};
use crate::{
    CantMake, Kind,
    files::title,
    fonts::{font_family, names},
    vars::{
        Tokens,
        css::{Flavour, Sheet, Wishes, attribute},
    },
};

/// What makes Tailwind's classes work in a page by itself.
const TAILWIND: &str = "https://cdn.jsdelivr.net/npm/@tailwindcss/browser@4";

/// Pages for some layers.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Pages {
    /// The text of each, in the order of the layers.
    pub all: Vec<String>,
    /// The pictures they need.
    pub pictures: Vec<Picture>,
    /// What isn't quite as it is in the design.
    pub notes: Vec<String>,
}

/// Writes layers as web pages, or only as the rules for a style sheet.
pub(crate) fn pages(
    view: &View,
    layers: &[Path],
    kind: Kind,
    look: &Look<'_>,
) -> Result<Pages, CantMake> {
    let flavour = match kind {
        Kind::Tailwind => Flavour::Tailwind,
        _ => Flavour::Plain,
    };
    view.studio().draw(|artist| {
        let sheet = Sheet::new(Tokens::new(view.doc()), flavour);
        let mut writer = Writer::new(artist, *look, Vars::new(sheet));
        let mut all = Vec::with_capacity(layers.len());
        for layer in layers {
            all.push(writer.page(view, layer, kind)?);
        }
        Ok(Pages {
            all,
            pictures: writer.pictures.all,
            notes: writer.notes,
        })
    })
}

impl<'a> Writer<'a, '_> {
    /// Writes one layer as a page of its own.
    fn page(&mut self, view: &'a View, layer: &Path, kind: Kind) -> Result<String, CantMake> {
        let missing = || CantMake::Layer {
            called: view.doc().called(layer),
            why: NoPicture::NotThere(layer.clone()),
        };
        let laid = view.holder(layer).ok_or_else(missing)?;
        let node = laid.find(layer).ok_or_else(missing)?.node;
        let whole = expand(view.doc(), layer.first());
        let part = whole.as_ref().and_then(|whole| whole.find(layer));
        // Every page only has what it needs itself.
        self.vars.used.clear();
        self.faces = Faces::in_layer(node, self.artist.fonts());
        self.has_themes = false;
        let mut root = self.top(node, part);
        let font = main_font(&root);
        if let Some(font) = &font {
            hoist(&mut root, font);
        }
        let mut body = Style::default();
        if let Some(font) = font {
            body.put("font-family", font);
        }
        if kind == Kind::Css {
            return Ok(self.rules(view, root, &body));
        }
        if let Some(ground) = ground(view, layer, node, part, &root) {
            body.put("background", ground);
        }
        let place = root.style.take("margin");
        root.style
            .put("margin", place.unwrap_or_else(|| "0 auto".to_owned()));
        let head = Head {
            title: title(view, layer),
            fonts: self.fonts(),
            themes: themes(view),
            tail: String::new(),
        };
        Ok(if kind == Kind::Tailwind {
            self.with_tailwind(&head, root, &body)
        } else {
            self.with_sheet(&head, root, &body)
        })
    }

    /// The variables a page needs, in every theme.
    pub(super) fn variables(&self) -> String {
        let used = self.vars.sheet.with_followed(&self.vars.used);
        if used.is_empty() {
            return String::new();
        }
        let wishes = Wishes {
            follows_system: false,
            has_nested_themes: self.has_themes,
        };
        self.vars.sheet.write(Some(&used), wishes)
    }

    /// Only the rules for a layer.
    fn rules(&mut self, view: &View, mut root: Element, around: &Style) -> String {
        for (property, value) in around.iter() {
            if !root.style.has(property) {
                root.style.put(property, value);
            }
        }
        for (name, value) in themes(view) {
            self.note(format!(
                "This is how it looks inside an element with `{name}=\"{value}\"`"
            ));
        }
        let mut rules = Rules::default();
        rules.dress(&mut root);
        [self.variables(), rules.write()]
            .into_iter()
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// A page with a style sheet in it.
    fn with_sheet(&self, head: &Head, mut root: Element, body: &Style) -> String {
        let mut rules = Rules::default();
        rules.dress(&mut root);
        let mut around = String::new();
        let smooth = body.clone().with("-webkit-font-smoothing", "antialiased");
        block(&mut around, "body", &smooth);
        let sheet = [self.variables(), reset(&root), around, rules.write()];
        let sheet = sheet.into_iter().filter(|text| !text.is_empty());
        let sheet = sheet.collect::<Vec<_>>().join("\n");
        head.page(
            &format!("  <style>\n{}  </style>\n", indented(&sheet)),
            "",
            &root,
        )
    }

    /// A page with Tailwind's classes.
    fn with_tailwind(&self, head: &Head, mut root: Element, body: &Style) -> String {
        let used = self.vars.sheet.with_followed(&self.vars.used);
        let mut dresser = Dresser::new(self.vars.sheet.names(&used), body.get("font-family"));
        dresser.dress(&mut root);
        let mut around = dresser.classes(body, "");
        around.push("antialiased".to_owned());
        let sheet = [self.variables(), dresser.fonts()];
        let sheet = sheet.into_iter().filter(|text| !text.is_empty());
        let sheet = sheet.collect::<Vec<_>>().join("\n");
        let mut styles = format!("  <script src=\"{TAILWIND}\"></script>\n");
        if !sheet.is_empty() {
            let _ = write!(
                styles,
                "  <style type=\"text/tailwindcss\">\n{}  </style>\n",
                indented(&sheet)
            );
        }
        head.page(&styles, &around.join(" "), &root)
    }

    /// The link to the fonts of a page, and notes about those that can't be
    /// had.
    pub(super) fn fonts(&mut self) -> Option<String> {
        let (link, unknown) = self.faces.link();
        for name in unknown {
            self.note(format!(
                "Google Fonts has no \"{name}\", so it only shows where it is installed"
            ));
        }
        link
    }
}

/// The colour of the page around a layer.
fn ground(
    view: &View,
    layer: &Path,
    node: &Node,
    part: Said<'_, '_>,
    root: &Element,
) -> Option<String> {
    // A screen goes on in its own colour, however big the window is.
    let is_screen = node.shape == Shape::Frame
        && node.radius.iter().all(|radius| *radius <= 0.0)
        && part.is_some()
        && layer
            .as_id()
            .is_some_and(|id| view.doc().top_of(id) == Some(id));
    let own = matches!(
        &node.fills[..],
        [fill] if matches!(&fill.kind, FillKind::Solid(color) if color.a == 255)
            && fill.opacity >= 1.0
    );
    if is_screen && own {
        return root.style.get("background").map(str::to_owned);
    }
    let page = view.doc().page_of(layer.first())?;
    view.behind(page).map(|color| color.to_string())
}

/// Which themes a view was asked for.
pub(super) fn themes(view: &View) -> Vec<(String, String)> {
    let set = view.theme().0.iter();
    set.map(|(axis, value)| attribute(axis, value)).collect()
}

/// A style sheet as it stands in a page, which ends it at the first `</`.
pub(super) fn indented(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 5 / 4);
    for line in text.lines() {
        if !line.is_empty() {
            out.push_str("    ");
            out.push_str(&line.replace("</", "<\\/"));
        }
        out.push('\n');
    }
    out
}

/// What a page says about itself.
pub(super) struct Head {
    pub title: String,
    /// Where its fonts are.
    pub fonts: Option<String>,
    pub themes: Vec<(String, String)>,
    /// What comes after everything else.
    pub tail: String,
}

impl Head {
    pub fn page(&self, styles: &str, class: &str, root: &Element) -> String {
        let mut out = String::from("<!doctype html>\n<html");
        for (name, value) in &self.themes {
            let _ = write!(out, " {name}=\"{}\"", escaped(value));
        }
        out.push_str(
            ">\n<head>\n  <meta charset=\"utf-8\">\n  \
             <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n",
        );
        let _ = writeln!(out, "  <title>{}</title>", escaped(&self.title));
        if let Some(fonts) = &self.fonts {
            let _ = writeln!(
                out,
                "  <link rel=\"preconnect\" href=\"https://fonts.gstatic.com\" crossorigin>\n  \
                 <link rel=\"stylesheet\" href=\"{}\">",
                escaped(fonts)
            );
        }
        out.push_str(styles);
        out.push_str("</head>\n<body");
        if !class.is_empty() {
            let _ = write!(out, " class=\"{}\"", escaped(class));
        }
        out.push_str(">\n");
        root.write(&mut out, 1);
        out.push('\n');
        out.push_str(&self.tail);
        out.push_str("</body>\n</html>\n");
        out
    }
}

/// The font that most of the words are set in.
pub(super) fn main_font(root: &Element) -> Option<String> {
    let mut counts: HashMap<&str, (usize, usize)> = HashMap::new();
    let mut place = 0;
    root.walk(&mut |element| {
        if let Some(font) = element.style.get("font-family") {
            place += 1;
            counts.entry(font).or_insert((0, place)).0 += 1;
        }
    });
    let mut all: Vec<_> = counts.into_iter().collect();
    // The first one goes before others that are used as much.
    all.sort_by_key(|(_, (count, place))| (std::cmp::Reverse(*count), *place));
    all.first().map(|(font, _)| (*font).to_owned())
}

/// Takes out a font wherever it is the one that is used anyway.
pub(super) fn hoist(element: &mut Element, around: &str) {
    if element.style.get("font-family") == Some(around) {
        element.style.take("font-family");
    }
    let own = element.style.get("font-family").map(str::to_owned);
    let own = own.as_deref().unwrap_or(around);
    for inside in &mut element.inside {
        if let super::element::Inside::Element(inside) = inside {
            hoist(inside, own);
        }
    }
}

/// The fonts of a page.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Faces {
    /// For each family how heavy the letters are, and whether they slant.
    cuts: BTreeMap<String, BTreeSet<(bool, u16)>>,
    /// What else is set about a family of Google's somewhere on the page.
    axes: BTreeMap<String, BTreeMap<String, FontAxis>>,
}

/// How heavy letters are. An axis has the last word.
pub(crate) fn weight_of(style: &TextStyle) -> f64 {
    let axis = style.axes.get("wght").map(|weight| weight.get());
    axis.unwrap_or_else(|| f64::from(style.weight))
        .clamp(1.0, 1000.0)
}

impl Faces {
    /// The fonts of a layer, before anything is known about their weights.
    pub(super) fn in_layer(node: &Node, fonts: &Fonts) -> Self {
        let mut faces = Self::default();
        node.walk(&mut |node| {
            let Shape::Text(words) = &node.shape else {
                return;
            };
            for run in &words.runs {
                let name = names(&run.style.font).next();
                let Some(name) = name.filter(|name| known(name).is_some()) else {
                    continue;
                };
                for axis in fonts.axes(name) {
                    if run.style.axes.contains_key(axis.tag.as_str()) {
                        let axes = faces.axes.entry(name.to_owned()).or_default();
                        axes.insert(axis.tag.clone(), axis);
                    }
                }
            }
        });
        faces
    }

    /// Takes in the fonts of another layer on the same page.
    pub(super) fn join(&mut self, others: Self) {
        for (name, axes) in others.axes {
            self.axes.entry(name).or_default().extend(axes);
        }
    }

    /// Remembers what a style needs.
    pub fn see(&mut self, style: &TextStyle) {
        if let Some(name) = names(&style.font).next() {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "weights go from 1 to 1000"
            )]
            let weight = weight_of(style).round() as u16;
            let cuts = self.cuts.entry(name.to_owned()).or_default();
            cuts.insert((style.italic, weight));
        }
    }

    /// Everything a style has to say about its font apart from the weight. That
    /// can be more than the design does: a font that is there in all its widths
    /// for one text is there like that for all of them.
    pub fn settings(&self, style: &TextStyle) -> Vec<(String, f64)> {
        let asked = style.axes.iter().filter(|(axis, _)| ***axis != *"wght");
        let asked = asked.map(|(axis, value)| (axis.to_string(), value.get()));
        let mut all: BTreeMap<String, f64> = asked.collect();
        let axes = names(&style.font)
            .next()
            .and_then(|name| self.axes.get(name));
        for (axis, own) in axes.into_iter().flatten() {
            if let Some(usual) = own.usual {
                all.entry(axis.clone()).or_insert(usual.into());
            }
        }
        all.into_iter().collect()
    }

    /// Where Google has them, and the ones it doesn't have.
    fn link(&self) -> (Option<String>, Vec<String>) {
        let mut unknown = Vec::new();
        let mut families = Vec::new();
        for (name, cuts) in &self.cuts {
            let axes = self.axes.get(name);
            let Some(family) = known(name) else {
                // Every computer has some font for `serif`.
                if font_family(name).starts_with(['"', '\'']) {
                    unknown.push(name.clone());
                }
                continue;
            };
            let (Some(least), Some(most)) = (family.weights.first(), family.weights.last()) else {
                continue;
            };
            let nearest = |weight: u16| {
                if family.varies {
                    return weight.clamp(*least, *most);
                }
                let mut weights = family.weights.iter().copied();
                let first = weights.next().unwrap_or(weight);
                weights.fold(first, |best, own| {
                    if own.abs_diff(weight) < best.abs_diff(weight) {
                        own
                    } else {
                        best
                    }
                })
            };
            let cuts: BTreeSet<(bool, u16)> = cuts
                .iter()
                .map(|(slants, weight)| (*slants && family.has_italic, nearest(*weight)))
                .collect();
            let name = family.name.replace(' ', "+");
            if axes.is_none() && cuts.iter().eq(&[(false, 400)]) {
                families.push(format!("family={name}"));
                continue;
            }
            let slants = cuts.iter().any(|(slants, _)| *slants);
            // Google wants the names from a to z, and those in capitals last.
            let mut tags: Vec<&str> = axes
                .into_iter()
                .flat_map(BTreeMap::keys)
                .map(|tag| &**tag)
                .collect();
            tags.push("wght");
            tags.extend(slants.then_some("ital"));
            tags.sort_by_key(|tag| (tag.starts_with(|letter: char| letter.is_uppercase()), *tag));
            let list = cuts.iter().map(|(slants, weight)| {
                let values = tags.iter().map(|tag| match *tag {
                    "ital" => u8::from(*slants).to_string(),
                    "wght" => weight.to_string(),
                    tag => axes.and_then(|axes| axes.get(tag)).map_or_default(|axis| {
                        format!("{}..{}", number(axis.min.into()), number(axis.max.into()))
                    }),
                });
                values.collect::<Vec<_>>().join(",")
            });
            let list = list.collect::<Vec<_>>().join(";");
            families.push(format!("family={name}:{}@{list}", tags.join(",")));
        }
        let link = (!families.is_empty()).then(|| {
            let families = families.join("&");
            format!("https://fonts.googleapis.com/css2?{families}&display=swap")
        });
        (link, unknown)
    }
}

#[cfg(test)]
#[path = "whole_tests.rs"]
mod tests;
