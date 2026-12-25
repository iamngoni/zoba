//
//  Zoba
//  tailwind.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Styles as Tailwind's classes, for version 4.

use std::{collections::HashSet, fmt::Write as _};

use super::{
    element::Element,
    names::class_for,
    style::{Style, list, number, parts},
};
use crate::fonts::names;

/// How many pixels a step is.
const STEP: f64 = 4.0;
/// The most steps that are still easier to read than pixels.
const STEPS: f64 = 96.0;

/// Sizes of letters, in pixels.
const LETTERS: [(&str, f64); 13] = [
    ("xs", 12.0),
    ("sm", 14.0),
    ("base", 16.0),
    ("lg", 18.0),
    ("xl", 20.0),
    ("2xl", 24.0),
    ("3xl", 30.0),
    ("4xl", 36.0),
    ("5xl", 48.0),
    ("6xl", 60.0),
    ("7xl", 72.0),
    ("8xl", 96.0),
    ("9xl", 128.0),
];

const CORNERS: [(&str, f64); 8] = [
    ("xs", 2.0),
    ("sm", 4.0),
    ("md", 6.0),
    ("lg", 8.0),
    ("xl", 12.0),
    ("2xl", 16.0),
    ("3xl", 24.0),
    ("4xl", 32.0),
];

const BLURS: [(&str, f64); 7] = [
    ("xs", 4.0),
    ("sm", 8.0),
    ("md", 12.0),
    ("lg", 16.0),
    ("xl", 24.0),
    ("2xl", 40.0),
    ("3xl", 64.0),
];

const WEIGHTS: [(&str, &str); 9] = [
    ("100", "thin"),
    ("200", "extralight"),
    ("300", "light"),
    ("400", "normal"),
    ("500", "medium"),
    ("600", "semibold"),
    ("700", "bold"),
    ("800", "extrabold"),
    ("900", "black"),
];

const LEADINGS: [(&str, &str); 6] = [
    ("1", "none"),
    ("1.25", "tight"),
    ("1.375", "snug"),
    ("1.5", "normal"),
    ("1.625", "relaxed"),
    ("2", "loose"),
];

/// Declarations that Tailwind has one word for.
const WORDS: &[(&str, &str, &str)] = &[
    ("position", "absolute", "absolute"),
    ("position", "relative", "relative"),
    ("display", "flex", "flex"),
    ("display", "grid", "grid"),
    ("display", "block", "block"),
    ("flex-direction", "column", "flex-col"),
    ("flex-wrap", "wrap", "flex-wrap"),
    ("align-content", "center", "content-center"),
    ("align-content", "start", "content-start"),
    ("align-content", "flex-start", "content-start"),
    ("align-content", "end", "content-end"),
    ("justify-content", "center", "justify-center"),
    ("justify-content", "flex-end", "justify-end"),
    ("justify-content", "space-between", "justify-between"),
    ("justify-content", "space-around", "justify-around"),
    ("justify-content", "space-evenly", "justify-evenly"),
    ("justify-items", "start", "justify-items-start"),
    ("justify-items", "center", "justify-items-center"),
    ("justify-items", "end", "justify-items-end"),
    ("align-items", "flex-start", "items-start"),
    ("align-items", "start", "items-start"),
    ("align-items", "center", "items-center"),
    ("align-items", "flex-end", "items-end"),
    ("align-items", "end", "items-end"),
    ("align-items", "baseline", "items-baseline"),
    ("flex", "1", "flex-1"),
    ("flex-shrink", "0", "shrink-0"),
    ("justify-self", "stretch", "justify-self-stretch"),
    ("justify-self", "start", "justify-self-start"),
    ("align-self", "stretch", "self-stretch"),
    ("align-self", "start", "self-start"),
    ("align-self", "flex-start", "self-start"),
    ("overflow", "hidden", "overflow-hidden"),
    ("overflow", "visible", "overflow-visible"),
    ("object-fit", "cover", "object-cover"),
    ("object-fit", "contain", "object-contain"),
    ("font-style", "italic", "italic"),
    ("font-style", "normal", "not-italic"),
    ("font-variant-numeric", "tabular-nums", "tabular-nums"),
    ("font-variant-numeric", "lining-nums", "lining-nums"),
    ("font-variant-numeric", "oldstyle-nums", "oldstyle-nums"),
    ("font-variant-numeric", "slashed-zero", "slashed-zero"),
    ("font-variant-numeric", "normal", "normal-nums"),
    ("letter-spacing", "normal", "tracking-normal"),
    ("vertical-align", "baseline", "align-baseline"),
    ("text-align", "left", "text-left"),
    ("text-align", "center", "text-center"),
    ("text-align", "right", "text-right"),
    ("text-align", "justify", "text-justify"),
    ("text-decoration-line", "underline", "underline"),
    ("text-decoration-line", "line-through", "line-through"),
    ("text-overflow", "ellipsis", "text-ellipsis"),
    ("white-space", "nowrap", "whitespace-nowrap"),
    ("white-space", "pre", "whitespace-pre"),
    ("white-space", "pre-wrap", "whitespace-pre-wrap"),
    ("overflow-wrap", "anywhere", "wrap-anywhere"),
    ("color", "transparent", "text-transparent"),
    ("background-clip", "text", "bg-clip-text"),
    ("border", "0", "border-0"),
    ("border-radius", "50%", "rounded-full"),
    ("border-radius", "inherit", "rounded-[inherit]"),
    ("translate", "-50%", "-translate-x-1/2"),
    ("translate", "0 -50%", "-translate-y-1/2"),
    ("translate", "-50% -50%", "-translate-1/2"),
    ("scale", "-1 1", "-scale-x-100"),
    ("scale", "1 -1", "-scale-y-100"),
    ("scale", "-1", "-scale-100"),
    ("transform-origin", "0 0", "origin-top-left"),
    ("pointer-events", "none", "pointer-events-none"),
    ("content", "\"\"", ""),
];

/// The classes that say a length, by what they start with.
const LENGTHS: [(&str, &str); 11] = [
    ("inset", "inset"),
    ("top", "top"),
    ("right", "right"),
    ("bottom", "bottom"),
    ("left", "left"),
    ("width", "w"),
    ("min-width", "min-w"),
    ("max-width", "max-w"),
    ("height", "h"),
    ("min-height", "min-h"),
    ("max-height", "max-h"),
];

/// Gives the elements of a page Tailwind's classes.
#[derive(Debug)]
pub(crate) struct Dresser {
    /// The names of the page's own variables. When it has a `radius-xl`,
    /// `rounded-xl` isn't what it usually is.
    own: HashSet<String>,
    /// The fonts that no variable stands for, with the names they are given.
    fonts: Vec<(String, String)>,
}

impl Dresser {
    /// `main` is the font of most words.
    pub fn new(own: HashSet<String>, main: Option<&str>) -> Self {
        let mut dresser = Self {
            own,
            fonts: Vec::new(),
        };
        if let Some(main) = main.filter(|main| !main.starts_with("var(")) {
            dresser.fonts.push((main.to_owned(), "sans".to_owned()));
        }
        dresser
    }

    /// Gives an element and everything in it their classes.
    pub fn dress(&mut self, root: &mut Element) {
        root.change(&mut |element| {
            let mut all = self.classes(&element.style, "");
            for sheet in &element.sheets {
                let place = format!("{}:", sheet.place.name());
                let mut own = self.classes(&sheet.style, &place);
                if own.is_empty() {
                    own.push(format!("{place}content-['']"));
                }
                all.append(&mut own);
            }
            element.class = all.join(" ");
        });
    }

    /// The names of the fonts, for Tailwind to know them by.
    pub fn fonts(&self) -> String {
        if self.fonts.is_empty() {
            return String::new();
        }
        let mut out = String::from("@theme static {\n");
        for (family, name) in &self.fonts {
            let _ = writeln!(out, "  --font-{name}: {family};");
        }
        out + "}\n"
    }

    /// The classes for a style, each with something in front.
    pub fn classes(&mut self, style: &Style, before: &str) -> Vec<String> {
        let mut joined = together(style);
        joined.extend(self.border(style));
        let mut all = Vec::new();
        let has_leading = style.has("line-height");
        let mut is_written_out = false;
        for (property, value) in style.iter() {
            if let Some(own) = joined.iter().find(|own| own.says.contains(&property)) {
                if own.says[0] == property {
                    all.extend_from_slice(&own.classes);
                }
                continue;
            }
            let own = self.class(property, value, has_leading);
            is_written_out |= property == "background" && own.is_none();
            let own = own.unwrap_or_else(|| vec![format!("[{property}:{}]", arbitrary(value))]);
            // Tailwind puts what it has no class for last, and a background
            // that comes last takes back what was said about it before.
            let is_about = is_written_out && property.starts_with("background-");
            let last = if is_about { "[&]:" } else { "" };
            let own = own.into_iter().filter(|own| !own.is_empty());
            all.extend(own.map(|own| format!("{last}{own}")));
        }
        for class in &mut all {
            class.insert_str(0, before);
        }
        all
    }

    /// The classes for one declaration. `None` when there is no better one
    /// than to write it out.
    fn class(&mut self, property: &str, value: &str, has_leading: bool) -> Option<Vec<String>> {
        let mut words = WORDS.iter();
        let word = words.find(|(own, says, _)| *own == property && *says == value);
        if let Some((_, _, class)) = word {
            return Some(vec![(*class).to_owned()]);
        }
        let mut lengths = LENGTHS.iter();
        if let Some((_, start)) = lengths.find(|(own, _)| *own == property) {
            return Some(vec![length(start, value)]);
        }
        let one = |class: String| Some(vec![class]);
        match property {
            "gap" => Some(match parts(value)[..] {
                [rows, columns] => vec![length("gap-y", rows), length("gap-x", columns)],
                _ => vec![length("gap", value)],
            }),
            "padding" => Some(around("p", value)),
            "margin" => Some(around("m", value)),
            "z-index" => one(format!("z-[{value}]")),
            "flex" => one(format!("flex-[{}]", arbitrary(value))),
            "grid-template-columns" => one(tracks("grid-cols", value)),
            "grid-template-rows" => one(tracks("grid-rows", value)),
            "grid-column" => one(format!("col-span-{}", value.strip_prefix("span ")?)),
            "grid-row" => one(format!("row-span-{}", value.strip_prefix("span ")?)),
            "font-family" => one(self.font(value)),
            "font-size" => one(self.size(value, has_leading)),
            "font-weight" => one(self.weight(value)),
            "line-height" => one(self.leading(value)),
            "outline" => {
                let [width, "solid", color] = parts(value)[..] else {
                    return None;
                };
                let color = self.color(color)?;
                Some(vec![thick("outline", width), format!("outline-{color}")])
            }
            "outline-offset" => one(match value.strip_prefix('-') {
                Some(value) if pixels(value).is_some() => thick("-outline-offset", value),
                _ => thick("outline-offset", value),
            }),
            "letter-spacing" => one(match named(value, "tracking-") {
                Some(name) => format!("tracking-{name}"),
                None => format!("tracking-[{}]", arbitrary(value)),
            }),
            "vertical-align" => one(format!("align-[{}]", arbitrary(value))),
            "color" => one(format!("text-{}", self.color(value)?)),
            "background" => one(match self.color(value) {
                Some(color) => format!("bg-{color}"),
                None if is_gradients(value) => format!("bg-[{}]", arbitrary(value)),
                None => return None,
            }),
            "background-blend-mode" if !value.contains(',') => one(format!("bg-blend-{value}")),
            "border-radius" => Some(self.corners(value)),
            "box-shadow" => Some(self.shadows(value)),
            "text-shadow" => one(format!("text-shadow-[{}]", arbitrary(value))),
            "opacity" => one(match value.parse::<f64>() {
                Ok(share) => {
                    let percent = share * 100.0;
                    if is_whole(percent) {
                        format!("opacity-{}", number(percent))
                    } else {
                        format!("opacity-[{value}]")
                    }
                }
                Err(_) => format!("opacity-[{}]", arbitrary(value)),
            }),
            "mix-blend-mode" => one(format!("mix-blend-{value}")),
            "filter" => {
                let name = self.blur(value)?;
                one(format!("blur-{name}"))
            }
            "backdrop-filter" => {
                let name = self.blur(value)?;
                one(format!("backdrop-blur-{name}"))
            }
            "rotate" => {
                let angle: f64 = value.strip_suffix("deg")?.parse().ok()?;
                one(if !is_whole(angle) {
                    format!("rotate-[{value}]")
                } else if angle < 0.0 {
                    format!("-rotate-{}", number(-angle))
                } else {
                    format!("rotate-{}", number(angle))
                })
            }
            _ => None,
        }
    }

    /// Whether a name means what it means to everybody.
    fn is_usual(&self, name: &str) -> bool {
        !self.own.contains(name)
    }

    /// The name of a size among some of Tailwind's.
    fn among(&self, sizes: &[(&str, f64)], start: &str, value: &str) -> Option<String> {
        let size = pixels(value)?;
        let mut sizes = sizes.iter();
        let (name, _) = sizes.find(|(_, own)| (own - size).abs() < 0.001)?;
        self.is_usual(&format!("{start}{name}"))
            .then(|| (*name).to_owned())
    }

    /// A colour as it is written after `bg-` or `text-`.
    fn color(&self, value: &str) -> Option<String> {
        if value.starts_with('#') && !value.contains(' ') {
            for (color, name) in [("#FFFFFF", "white"), ("#000000", "black")] {
                if value == color && self.is_usual(&format!("color-{name}")) {
                    return Some(name.to_owned());
                }
            }
            return Some(format!("[{value}]"));
        }
        if let Some(name) = named(value, "color-") {
            return Some(name.to_owned());
        }
        let mixed = value.strip_prefix("color-mix(in srgb, ")?;
        let (color, share) = mixed.strip_suffix("%, transparent)")?.split_once(' ')?;
        let name = named(color, "color-")?;
        let is_plain = share.parse::<f64>().is_ok_and(is_whole);
        Some(if is_plain {
            format!("{name}/{share}")
        } else {
            format!("{name}/[{share}%]")
        })
    }

    /// The classes for a border. One that says everything about it at once
    /// would come after the ones about its sides.
    fn border(&self, style: &Style) -> Option<Joined> {
        let value = style.get("border").filter(|value| *value != "0")?;
        let [width, kind, color] = parts(value)[..] else {
            return None;
        };
        let mut all = Vec::new();
        let widths = style.get("border-width").unwrap_or(width);
        let mut side = |start: &str, width: &str| {
            if width != "0" {
                all.push(if width == "1px" {
                    start.to_owned()
                } else {
                    thick(start, width)
                });
            }
        };
        match parts(widths)[..] {
            [all] => side("border", all),
            [y, x] => {
                side("border-y", y);
                side("border-x", x);
            }
            [top, x, bottom] => {
                side("border-t", top);
                side("border-x", x);
                side("border-b", bottom);
            }
            [top, right, bottom, left] => {
                side("border-t", top);
                side("border-r", right);
                side("border-b", bottom);
                side("border-l", left);
            }
            _ => {}
        }
        // Everything has a solid border without any width to begin with.
        if kind != "solid" {
            all.push(format!("border-{kind}"));
        }
        all.push(self.color(color).map_or_else(
            || format!("border-[color:{}]", arbitrary(color)),
            |name| format!("border-{name}"),
        ));
        Some(Joined {
            says: &["border", "border-width"],
            classes: all,
        })
    }

    fn font(&mut self, value: &str) -> String {
        if let Some(name) = named(value, "font-") {
            return format!("font-{name}");
        }
        if let Some((_, name)) = self.fonts.iter().find(|(family, _)| family == value) {
            return format!("font-{name}");
        }
        let first = names(value).next().unwrap_or("other");
        let plain = class_for(first);
        let mut name = plain.clone();
        let mut again = 2;
        while self.own.contains(&format!("font-{name}"))
            || self.fonts.iter().any(|(_, own)| *own == name)
        {
            name = format!("{plain}-{again}");
            again += 1;
        }
        self.fonts.push((value.to_owned(), name.clone()));
        format!("font-{name}")
    }

    fn size(&self, value: &str, has_leading: bool) -> String {
        if let Some(name) = named(value, "text-") {
            return format!("text-{name}");
        }
        // Tailwind's own sizes also say how tall lines are.
        let name = self.among(&LETTERS, "text-", value).filter(|_| has_leading);
        name.map_or_else(
            || format!("text-[{}]", arbitrary(value)),
            |name| format!("text-{name}"),
        )
    }

    fn weight(&self, value: &str) -> String {
        if let Some(name) = named(value, "font-weight-") {
            return format!("font-{name}");
        }
        let mut weights = WEIGHTS.iter();
        match weights.find(|(own, _)| *own == value) {
            Some((_, name)) if self.is_usual(&format!("font-weight-{name}")) => {
                format!("font-{name}")
            }
            _ => format!("font-[{}]", arbitrary(value)),
        }
    }

    fn leading(&self, value: &str) -> String {
        if let Some(name) = named(value, "leading-") {
            return format!("leading-{name}");
        }
        if pixels(value).is_some() {
            return length("leading", value);
        }
        let mut leadings = LEADINGS.iter();
        match leadings.find(|(own, _)| *own == value) {
            Some((_, name)) if self.is_usual(&format!("leading-{name}")) => {
                format!("leading-{name}")
            }
            _ => format!("leading-[{}]", arbitrary(value)),
        }
    }

    /// How round corners are, as few classes as it takes.
    fn corners(&self, value: &str) -> Vec<String> {
        let round = |start: &str, value: &str| {
            if value == "0" {
                return format!("{start}-none");
            }
            let name = named(value, "radius-").map(str::to_owned);
            let name = name.or_else(|| self.among(&CORNERS, "radius-", value));
            // Nobody has corners as round as that for any other reason.
            let is_pill = pixels(value).is_some_and(|size| size >= 999.0);
            match name {
                Some(name) => format!("{start}-{name}"),
                None if is_pill => format!("{start}-full"),
                None => format!("{start}-[{}]", arbitrary(value)),
            }
        };
        let own = parts(value);
        let four = match own[..] {
            [all] => return vec![round("rounded", all)],
            [a, b] => [a, b, a, b],
            [a, b, c] => [a, b, c, b],
            [a, b, c, d] => [a, b, c, d],
            _ => return vec![format!("rounded-[{}]", arbitrary(value))],
        };
        let [a, b, c, d] = four;
        let pairs = if a == b && c == d {
            vec![("t", a), ("b", c)]
        } else if a == d && b == c {
            vec![("l", a), ("r", b)]
        } else {
            vec![("tl", a), ("tr", b), ("br", c), ("bl", d)]
        };
        let shown = pairs.into_iter().filter(|(_, own)| *own != "0");
        shown
            .map(|(side, own)| round(&format!("rounded-{side}"), own))
            .collect()
    }

    /// Shadows, with those that are a border by names of their own.
    fn shadows(&self, value: &str) -> Vec<String> {
        let all = list(value);
        let mut rest = &all[..];
        let mut out = Vec::new();
        for (start, class) in [("inset 0 0 0 ", "inset-ring"), ("0 0 0 ", "ring")] {
            let ring = rest.first().and_then(|first| {
                let (width, color) = first.strip_prefix(start)?.split_once(' ')?;
                Some((width, self.color(color)?))
            });
            let Some((width, color)) = ring else { continue };
            let width = match pixels(width) {
                Some(width) if (width - 1.0).abs() < 0.001 => String::new(),
                Some(width) if is_whole(width) => format!("-{}", number(width)),
                _ => format!("-[{}]", arbitrary(width)),
            };
            out.push(format!("{class}{width}"));
            out.push(format!("{class}-{color}"));
            rest = &rest[1..];
        }
        if rest.iter().any(|own| own.starts_with("inset ")) && !out.is_empty() {
            // Tailwind would put them in another order.
            return vec![format!("shadow-[{}]", arbitrary(value))];
        }
        if !rest.is_empty() {
            out.push(format!("shadow-[{}]", arbitrary(&rest.join(", "))));
        }
        out
    }

    /// How strong a blur is, when there is nothing else.
    fn blur(&self, value: &str) -> Option<String> {
        let own = value.strip_prefix("blur(")?.strip_suffix(')')?;
        if own.contains(['(', ')']) {
            return None;
        }
        let name = self.among(&BLURS, "blur-", own);
        Some(name.unwrap_or_else(|| format!("[{own}]")))
    }
}

/// Declarations that are said together.
struct Joined {
    /// What they are about. They stand where the first of these would.
    says: &'static [&'static str],
    classes: Vec<String>,
}

/// What Tailwind has one class for several of.
fn together(style: &Style) -> Vec<Joined> {
    let mut all = Vec::new();
    let mut add = |says, class| {
        all.push(Joined {
            says,
            classes: vec![class],
        });
    };
    let is = |property: &str, value: &str| style.get(property) == Some(value);
    if is("overflow", "hidden") && is("text-overflow", "ellipsis") && is("white-space", "nowrap") {
        let says = &["overflow", "text-overflow", "white-space"];
        add(says, "truncate".to_owned());
    }
    if let Some(lines) = style.get("-webkit-line-clamp") {
        let says = &[
            "display",
            "-webkit-box-orient",
            "overflow",
            "-webkit-line-clamp",
        ];
        add(says, format!("line-clamp-{lines}"));
    }
    if let Some(size) = style.get("width").filter(|size| is("height", size)) {
        add(&["width", "height"], length("size", size));
    }
    all
}

/// The number of pixels, for a length that is written in them.
fn pixels(value: &str) -> Option<f64> {
    if value == "0" {
        return Some(0.0);
    }
    value.strip_suffix("px")?.parse().ok()
}

fn is_whole(value: f64) -> bool {
    (value - value.round()).abs() < 0.0005
}

/// The variable that a value is, without how such names start.
fn named<'v>(value: &'v str, start: &str) -> Option<&'v str> {
    value
        .strip_prefix("var(--")?
        .strip_suffix(')')?
        .strip_prefix(start)
}

/// A class that says a length: in Tailwind's steps if it can.
fn length(start: &str, value: &str) -> String {
    if let Some(pixels) = pixels(value) {
        let (sign, size) = if pixels < 0.0 {
            ("-", -pixels)
        } else {
            ("", pixels)
        };
        let steps = size / STEP;
        if (size - 1.0).abs() < 0.0005 {
            return format!("{sign}{start}-px");
        }
        if is_whole(steps * 4.0) && steps <= STEPS {
            return format!("{sign}{start}-{}", number(steps));
        }
        return format!("{start}-[{value}]");
    }
    let word = match value {
        "100%" => Some("full"),
        "50%" => Some("1/2"),
        "max-content" => Some("max"),
        "auto" => Some("auto"),
        "none" => Some("none"),
        value => named(value, "spacing-"),
    };
    word.map_or_else(
        || format!("{start}-[{}]", arbitrary(value)),
        |word| format!("{start}-{word}"),
    )
}

/// A class that says how thick a line is, which Tailwind counts in pixels.
fn thick(start: &str, value: &str) -> String {
    match pixels(value) {
        Some(width) if is_whole(width) => format!("{start}-{}", number(width)),
        _ => format!("{start}-[length:{}]", arbitrary(value)),
    }
}

/// Space around something, as few classes as it takes.
fn around(start: &str, value: &str) -> Vec<String> {
    let [top, right, bottom, left] = match parts(value)[..] {
        [all] => return vec![length(start, all)],
        [y, x] => [y, x, y, x],
        [top, x, bottom] => [top, x, bottom, x],
        [top, right, bottom, left] => [top, right, bottom, left],
        _ => return vec![format!("{start}-[{}]", arbitrary(value))],
    };
    let mut sides = Vec::new();
    if left == right {
        sides.push(("x", left));
    } else {
        sides.extend([("l", left), ("r", right)]);
    }
    if top == bottom {
        sides.push(("y", top));
    } else {
        sides.extend([("t", top), ("b", bottom)]);
    }
    let sides = sides.into_iter().filter(|(_, own)| *own != "0");
    sides
        .map(|(side, own)| length(&format!("{start}{side}"), own))
        .collect()
}

/// Columns or rows. Equal ones only have to be counted.
fn tracks(start: &str, value: &str) -> String {
    let equal = "minmax(0, 1fr)";
    let count = if value == equal {
        Some("1")
    } else {
        value
            .strip_prefix("repeat(")
            .and_then(|rest| rest.strip_suffix(", minmax(0, 1fr))"))
    };
    count.map_or_else(
        || format!("{start}-[{}]", arbitrary(value)),
        |count| format!("{start}-{count}"),
    )
}

/// Whether a background is only made of gradients.
fn is_gradients(value: &str) -> bool {
    let gradients = ["linear-gradient(", "radial-gradient(", "conic-gradient("];
    list(value)
        .iter()
        .all(|own| gradients.iter().any(|start| own.starts_with(start)) && own.ends_with(')'))
}

/// A value as it can stand in a class, where there are no spaces.
fn arbitrary(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while !rest.is_empty() {
        // Addresses and names of variables keep their underlines.
        let start = ["url(", "var("]
            .iter()
            .filter_map(|own| rest.find(own))
            .min();
        let (before, after) = rest.split_at(start.unwrap_or(rest.len()));
        for letter in before.replace(", ", ",").chars() {
            match letter {
                ' ' => out.push('_'),
                '_' => out.push_str("\\_"),
                '"' => out.push('\''),
                letter => out.push(letter),
            }
        }
        let end = after.find(')').map_or(after.len(), |at| at + 1);
        out.push_str(&after[..end].replace('"', "'"));
        rest = &after[end..];
    }
    out
}

#[cfg(test)]
#[path = "tailwind_tests.rs"]
mod tests;
