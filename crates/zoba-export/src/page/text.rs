//
//  Zoba
//  text.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Words, and how they are set.

use zoba_doc::{Fill, FillKind, Fx, Node, Shape, TextStyle, Words};
use zoba_draw::{Line, font_feature, line_height};
use zoba_file::{Bind, Blend, Key, Props, Real, StrokeAlign, TextAlign, VAlign, Value};

use super::{
    Writer,
    element::{Element, Inside},
    ink::{Coat, Written},
    names::{heading_for, own_name},
    place::Around,
    size::{Extent, Side},
    style::{Style, number, px},
    vars::Said,
    whole::weight_of,
};
use crate::vars::uses::Use;

/// Where some words say how they look: the layer they are in, and what only
/// they say.
#[derive(Clone, Copy)]
struct Told<'p, 'a> {
    part: Said<'p, 'a>,
    own: Option<&'p Props>,
}

impl<'p> Told<'p, '_> {
    fn get(&self, key: Key) -> Option<&'p Value> {
        let own = self.own.and_then(|own| own.get(key));
        own.or_else(|| self.part?.layer.get(key))
    }

    fn number(&self, key: Key) -> Option<&'p Bind<Real>> {
        match self.get(key) {
            Some(Value::Number(number)) => Some(number),
            _ => None,
        }
    }
}

/// What every word says that nobody told anything else. Only words in the
/// middle of others have to say these.
const USUAL: [(&str, &str); 7] = [
    ("font-weight", "400"),
    ("font-style", "normal"),
    ("font-variant-numeric", "normal"),
    ("font-feature-settings", "normal"),
    ("font-variation-settings", "normal"),
    ("letter-spacing", "normal"),
    ("vertical-align", "baseline"),
];

/// Whether browsers can set words the way they are, without a drawing.
pub(crate) fn is_plain(node: &Node, words: &Words) -> bool {
    let is_line = match &node.borders[..] {
        [] => true,
        [border] => {
            let is_solid = matches!(&border.fills[..], [fill] if is_plain_color(fill));
            is_solid && border.dash.is_empty() && border.align != StrokeAlign::Inside
        }
        _ => false,
    };
    let has_plain_effects = node.effects.iter().all(|effect| {
        matches!(
            effect,
            Fx::Shadow { inner: false, .. } | Fx::Blur(_) | Fx::BackdropBlur(_)
        )
    });
    let mut fills = words.runs.iter().flat_map(|run| run.style.fills.iter());
    is_line && has_plain_effects && fills.all(|fill| fill.blend == Blend::Normal)
}

fn is_plain_color(fill: &Fill) -> bool {
    matches!(fill.kind, FillKind::Solid(_)) && fill.blend == Blend::Normal
}

/// An address that a page may lead to. Others could run something.
pub(crate) fn address(link: &str) -> Option<&str> {
    let link = link.trim();
    if link.is_empty() || link.contains(|letter: char| letter.is_control()) {
        return None;
    }
    let scheme = link.find([':', '/', '?', '#']);
    let scheme = scheme.filter(|at| link[*at..].starts_with(':'));
    let is_safe = scheme.is_none_or(|at| {
        let known = ["http", "https", "mailto", "tel"];
        known.iter().any(|own| link[..at].eq_ignore_ascii_case(own))
    });
    is_safe.then_some(link)
}

/// Whether a browser would leave out some of the spaces in these words. Those
/// at the end of a line only show when they make a box wider.
fn has_spaces(text: &str, is_narrow: bool) -> bool {
    text.split('\n').any(|line| {
        let words = line.trim_end();
        if is_narrow && words.len() < line.len() {
            return true;
        }
        let line = words;
        let mut before = true;
        line.chars().any(|letter| {
            let is_space = letter.is_whitespace() && letter != '\u{a0}';
            std::mem::replace(&mut before, is_space) && is_space || letter == '\t'
        })
    })
}

/// Whether words are read from the right.
fn is_from_right(text: &str) -> bool {
    let first = text.chars().find(|letter| letter.is_alphabetic());
    matches!(
        first,
        Some('\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}')
    )
}

/// The lines under and through words.
fn lines_of(style: &TextStyle) -> Option<&'static str> {
    match (style.underline, style.strike) {
        (true, true) => Some("underline line-through"),
        (true, false) => Some("underline"),
        (false, true) => Some("line-through"),
        (false, false) => None,
    }
}

/// The place in a list of the style that most letters have.
fn main_run(words: &Words) -> usize {
    let mut counts: Vec<(usize, usize)> = Vec::new();
    for (at, run) in words.runs.iter().enumerate() {
        let letters = run.text.chars().count();
        let same = counts
            .iter_mut()
            .find(|(first, _)| words.runs[*first].style == run.style);
        match same {
            Some((_, count)) => *count += letters,
            None => counts.push((at, letters)),
        }
    }
    let most = counts.iter().rev().max_by_key(|(_, count)| *count);
    most.map_or(0, |(at, _)| *at)
}

/// The element that says best what some words are.
pub(crate) fn tag_of_words(node: &Node, around: Around<'_>) -> &'static str {
    if around.is_pressed {
        return "span";
    }
    let Shape::Text(words) = &node.shape else {
        return "p";
    };
    if link_of_all(words).is_some() {
        return "a";
    }
    own_name(&node.name).and_then(heading_for).unwrap_or("p")
}

impl<'a> Writer<'a, '_> {
    /// Writes the words of a layer, and how they look.
    pub fn words(
        &mut self,
        element: &mut Element,
        node: &Node,
        part: Said<'_, 'a>,
        around: Around<'_>,
    ) {
        let Shape::Text(words) = &node.shape else {
            return;
        };
        element.is_line = true;
        let main = main_run(words);
        let told = |at: usize| Told {
            part,
            own: match part.and_then(|part| part.layer.get(Key::Runs)) {
                Some(Value::Runs(runs)) => runs.get(at).map(|run| &run.style),
                _ => None,
            },
        };
        let mut base = self.letters(node, &words.runs[main].style, told(main));
        // Said of a whole block, it does nothing.
        base.put("vertical-align", "baseline");
        let raised = words.raised();
        let first = lines_of(&words.runs[0].style);
        let mut runs = words.runs.iter();
        let is_even = runs.all(|run| lines_of(&run.style) == first);
        let whole = link_of_all(words).filter(|_| element.tag == "a");
        for (at, run) in words.runs.iter().enumerate() {
            let mut own = Style::default();
            if run.style != words.runs[main].style || run.style.raise != 0.0 {
                let all = self.letters(node, &run.style, told(at));
                for (property, value) in all.iter() {
                    if base.get(property) != Some(value) {
                        own.put(property, value);
                    }
                }
            }
            if raised != 0.0 {
                // The line stays as it is when all of its letters move.
                own.put("line-height", "0");
            }
            if let Some(lines) = lines_of(&run.style).filter(|_| !is_even) {
                own.put("text-decoration-line", lines);
            }
            let link = run.style.link.as_deref().filter(|_| whole.is_none());
            let link = link.and_then(address).filter(|_| !around.is_pressed);
            let words = pieces(&run.text);
            if own.is_empty() && link.is_none() {
                element.inside.extend(words);
                continue;
            }
            let tag = if link.is_some() { "a" } else { "span" };
            let name = format!(
                "{}-{}",
                element.name,
                if link.is_some() { "link" } else { "part" }
            );
            let mut inside = Element::new(tag, name);
            if let Some(link) = link {
                inside.put("href", link);
            }
            inside.style = own;
            inside.is_line = true;
            inside.inside = words;
            element.inside.push(Inside::Element(inside));
        }
        if let Some(link) = whole {
            element.put("href", link);
        }
        let style = &mut element.style;
        for (property, value) in base.iter() {
            if !USUAL.contains(&(property, value)) {
                style.put(property, value);
            }
        }
        if let Some(lines) = first.filter(|_| is_even) {
            style.put("text-decoration-line", lines);
        }
        self.set(element, node, words, around.parent);
        self.edge_of_letters(&mut element.style, node, part);
        self.shadows_of_letters(&mut element.style, node, part);
        // Browsers make nothing of a last line without anything in it.
        let text = words.text();
        if text.is_empty() || text.ends_with('\n') {
            element.inside.push(Inside::Break);
        }
        if around.parent.is_none() && matches!(element.tag, "a" | "span") {
            element.style.put("display", "block");
        }
    }

    /// Everything that is said about the look of some letters.
    fn letters(&mut self, node: &Node, style: &TextStyle, told: Told<'_, 'a>) -> Style {
        self.faces.see(style);
        let part = told.part;
        let mut out = Style::default();
        let family = self.vars.font(part, told.get(Key::Font), &style.font);
        out.put("font-family", family);
        let size = told.number(Key::FontSize);
        let size = self
            .vars
            .length(part, Key::FontSize, size, Use::Letters, style.size.into());
        out.put("font-size", size);
        let weight = self
            .vars
            .number(part, Key::Weight, told.number(Key::Weight));
        let weight = weight.filter(|_| !style.axes.contains_key("wght"));
        out.put(
            "font-weight",
            weight.unwrap_or_else(|| number(weight_of(style))),
        );
        out.put("font-style", if style.italic { "italic" } else { "normal" });
        out.put("line-height", self.leading(style, told));
        let tracking = if style.tracking == 0.0 {
            "normal".to_owned()
        } else {
            let own = told.number(Key::Tracking);
            self.vars.length(
                part,
                Key::Tracking,
                own,
                Use::Tracking,
                style.tracking.into(),
            )
        };
        out.put("letter-spacing", tracking);
        let raise = if style.raise == 0.0 {
            "baseline".to_owned()
        } else {
            let own = told.number(Key::Raise);
            self.vars
                .length(part, Key::Raise, own, Use::Shift, style.raise.into())
        };
        out.put("vertical-align", raise);
        let (figures, features) = features(style);
        out.put("font-variant-numeric", figures);
        out.put("font-feature-settings", features);
        let axes = self.faces.settings(style).into_iter();
        let axes = axes.map(|(axis, value)| format!("\"{axis}\" {}", number(value)));
        let axes = axes.collect::<Vec<_>>().join(", ");
        out.put(
            "font-variation-settings",
            if axes.is_empty() {
                "normal".to_owned()
            } else {
                axes
            },
        );
        self.tint(&mut out, node, style, told);
        out
    }

    /// The height of a line. Zoba makes each a whole number of units tall.
    fn leading(&mut self, style: &TextStyle, told: Told<'_, 'a>) -> String {
        let Some(lines) = style.line_height else {
            let alone = Words::plain("x".into(), style.clone());
            return px(self.artist.set(&alone, None).size.h);
        };
        let height = line_height(style.size, lines);
        let exact = f64::from(style.size) * f64::from(lines);
        if (exact - height).abs() > 0.005 {
            return px(height);
        }
        let own = told.number(Key::LineHeight);
        let own = self.vars.number(told.part, Key::LineHeight, own);
        own.unwrap_or_else(|| number(lines.into()))
    }

    /// The colour of letters. Those with anything else in them are cut out of
    /// it.
    fn tint(&mut self, out: &mut Style, node: &Node, style: &TextStyle, told: Told<'_, 'a>) {
        let written = Written {
            part: told.part,
            key: Key::Fill,
            paints: match told.get(Key::Fill) {
                Some(Value::Paints(paints)) => Some(paints),
                _ => None,
            },
        };
        let mut coats = self.coats(node, &style.fills, written);
        match (coats.pop(), coats.is_empty()) {
            (None, _) => out.put("color", "transparent"),
            (Some((Coat::Color(color), _)), true) => out.put("color", color),
            (Some(last), _) => {
                coats.push(last);
                out.put("color", "transparent");
                out.put("background", super::ink::layered(coats).0);
                out.put("background-clip", "text");
            }
        }
    }

    /// How the lines of some words go into their box.
    fn set(&mut self, element: &mut Element, node: &Node, words: &Words, parent: Option<&Node>) {
        let hugs = |this: &mut Self, side| this.extent(parent, node, side) == Extent::Hugs;
        let (is_narrow, is_low) = (hugs(self, Side::Wide), hugs(self, Side::Tall));
        let text = words.text();
        let set = self.artist.set(words, Some(node.rect.w));
        let is_from_right = is_from_right(&text);
        if is_from_right {
            element.put("dir", "rtl");
        }
        let style = &mut element.style;
        let align = match words.align {
            TextAlign::Left => is_from_right.then_some("left"),
            TextAlign::Center => Some("center"),
            TextAlign::Right => Some("right"),
            TextAlign::Justify => Some("justify"),
        };
        // A single line fills a box that is as wide as it likes, unless it ends
        // in spaces.
        let is_full =
            is_narrow && set.lines.len() < 2 && set.lines.iter().all(|line| line.trail <= 0.0);
        if let Some(align) = align.filter(|_| !is_full) {
            style.put("text-align", align);
        }
        // Lines with letters of another font can be taller than its own.
        if let ([run], [first, others @ ..]) = (&words.runs[..], &set.lines[..])
            && run.style.line_height.is_none()
            && others
                .iter()
                .all(|line| (line.height - first.height).abs() < 0.01)
        {
            style.put("line-height", px(first.height.into()));
        }
        let v_align = match words.v_align {
            VAlign::Top => None,
            VAlign::Middle => Some("center"),
            VAlign::Bottom => Some("end"),
        };
        if let Some(align) = v_align.filter(|_| !is_low) {
            style.put("align-content", align);
        }
        // The letters of a browser can be a hair wider than Zoba's.
        let is_close = |line: &Line| f64::from(line.width) > node.rect.w - 0.5;
        let is_unbroken = set.lines.len() == text.split('\n').count();
        if !is_narrow && is_unbroken && set.lines.iter().any(is_close) {
            style.put("white-space", "nowrap");
        }
        if has_spaces(&text, is_narrow) {
            let is_whole = style.get("white-space") == Some("nowrap");
            style.put("white-space", if is_whole { "pre" } else { "pre-wrap" });
        }
        // Only a word that is too long for its line is broken. The last line may
        // have been cut off.
        let is_letter = |letter: Option<char>| letter.is_some_and(char::is_alphanumeric);
        let others = set.lines.split_last().map_or(&[][..], |(_, others)| others);
        let is_broken = others.iter().any(|line| {
            let (before, after) = text.split_at(line.bytes.end.min(text.len()));
            is_letter(before.chars().next_back()) && is_letter(after.chars().next())
        });
        if is_broken {
            style.put("overflow-wrap", "anywhere");
        }
        match words.lines {
            None => {}
            Some(1) => {
                style.put("overflow", "hidden");
                style.put("text-overflow", "ellipsis");
                style.put("white-space", "nowrap");
            }
            Some(lines) => {
                style.put("display", "-webkit-box");
                style.put("-webkit-box-orient", "vertical");
                style.put("-webkit-line-clamp", lines.to_string());
                style.put("overflow", "hidden");
            }
        }
    }

    /// The border around letters.
    fn edge_of_letters(&mut self, style: &mut Style, node: &Node, part: Said<'_, 'a>) {
        let [border] = &node.borders[..] else { return };
        let Some((width, color)) = self.border_of(node, part, 0) else {
            return;
        };
        if border.align == StrokeAlign::Outside {
            // The half that would be on the letters is under them.
            style.put("paint-order", "stroke fill");
            let width = super::paint::times(&width, 2.0);
            style.put("-webkit-text-stroke", format!("{width} {color}"));
        } else {
            style.put("-webkit-text-stroke", format!("{width} {color}"));
        }
    }

    /// The shadows that fall from letters.
    fn shadows_of_letters(&mut self, style: &mut Style, node: &Node, part: Said<'_, 'a>) {
        if style.has("background-clip") {
            // It would lie over what the letters are cut out of.
            self.cast(style, node, part);
            return;
        }
        let mut all = self.outer_shadows(node, part);
        all.reverse();
        let all = all.into_iter().map(|shadow| {
            let [x, y, blur] = &shadow.lengths;
            format!("{x} {y} {blur} {}", shadow.color)
        });
        let all: Vec<String> = all.collect();
        if !all.is_empty() {
            style.put("text-shadow", all.join(", "));
        }
    }
}

/// Where all of the words lead, when they lead to the same place.
fn link_of_all(words: &Words) -> Option<&str> {
    let first = words.runs.first()?.style.link.as_deref()?;
    let mut runs = words.runs.iter();
    let is_whole = runs.all(|run| run.style.link.as_deref() == Some(first));
    address(first).filter(|_| is_whole)
}

/// Words with the ends of their lines.
fn pieces(text: &str) -> Vec<Inside> {
    let mut out = Vec::new();
    for (at, line) in text.split(['\n', '\u{2028}']).enumerate() {
        if at > 0 {
            out.push(Inside::Break);
        }
        if !line.is_empty() {
            out.push(Inside::Words(line.to_owned()));
        }
    }
    out
}

/// What the features of a font come to: how figures look, which has words of
/// its own, and all others.
fn features(style: &TextStyle) -> (String, String) {
    let (mut figures, mut others) = (Vec::new(), Vec::new());
    for (name, value) in style.features.iter().filter_map(|text| font_feature(text)) {
        match (name, value) {
            ("tnum", 1) => figures.push("tabular-nums"),
            ("lnum", 1) => figures.push("lining-nums"),
            ("onum", 1) => figures.push("oldstyle-nums"),
            ("zero", 1) => figures.push("slashed-zero"),
            (name, 1) => others.push(format!("\"{name}\"")),
            (name, value) => others.push(format!("\"{name}\" {value}")),
        }
    }
    let or_normal = |words: String| {
        if words.is_empty() {
            "normal".to_owned()
        } else {
            words
        }
    };
    (or_normal(figures.join(" ")), or_normal(others.join(", ")))
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
