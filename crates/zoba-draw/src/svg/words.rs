//
//  Zoba
//  words.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Text in an SVG: as the outlines of its letters, or as words.

use std::ops::Range;

use skia_safe::{Paint, Rect as SkRect};
use zoba_doc::{Fill, TextStyle, Words};
use zoba_file::TextAlign;

use super::{
    Letters, Pen,
    ink::Ink,
    line::{Fine, data},
    tag::Tag,
};
use crate::{
    num::px,
    shape::Outline,
    text::{Glyphs, SetText, TextBox, font_feature},
};

/// The most letters of a text that are written beside its outlines.
const SAID: usize = 200;

impl Pen<'_, '_> {
    /// Words in a box.
    pub fn words(&mut self, words: &Words, w: f64, h: f64) -> Vec<Tag> {
        let text = self.artist.setter.set(words, Some(w));
        let frame = TextBox::new(words, w, h);
        let area = SkRect::from_wh(px(w), px(h));
        match self.letters {
            Letters::Outlines => self.outlined(&text, words, frame, area),
            Letters::Words => self.written(&text, words, frame, area),
        }
    }

    fn outlined(
        &mut self,
        text: &SetText,
        words: &Words,
        frame: TextBox,
        area: SkRect,
    ) -> Vec<Tag> {
        let mut all = Vec::new();
        for (at, run) in words.runs.iter().enumerate() {
            let own = |glyphs: &&Glyphs| glyphs.run == at;
            let mut tags = Vec::new();
            let path = text.path_of(words, frame, at);
            if !path.is_empty() {
                let shape = Tag::new("path").with("d", data(&path, Fine::Enough));
                let mut shape = shape;
                let said: String = run.text.trim().chars().take(SAID).collect();
                if !said.is_empty() {
                    shape.put("aria-label", said);
                }
                let outline = Outline::from(path);
                tags.extend(self.painted(&shape, &run.style.fills, area, &outline));
            }
            // Emoji are pictures, which have no outline.
            for glyphs in text.glyphs.iter().filter(own) {
                if glyphs.are_pictures() && !run.style.fills.is_empty() {
                    let place = glyphs.bounds().with_offset(text.shift(glyphs.line, frame));
                    let shift = text.shift(glyphs.line, frame);
                    tags.extend(self.picture(place, &mut |_, canvas| {
                        glyphs.draw(canvas, shift, &Paint::default());
                    }));
                }
            }
            match &run.style.link {
                Some(to) if !tags.is_empty() => {
                    all.push(Tag::new("a").with("href", &**to).holding(tags));
                }
                _ => all.extend(tags),
            }
        }
        all
    }

    fn written(&mut self, text: &SetText, words: &Words, frame: TextBox, area: SkRect) -> Vec<Tag> {
        let outline = Outline::from(text.path(words, frame));
        let pieces = pieces(text, words);
        // Most text has one fill. With more, all of it is written once for
        // each of them.
        let coats = words.runs.iter().map(|run| run.style.fills.len()).max();
        let mut all = Vec::new();
        for coat in 0..coats.unwrap_or_default() {
            let mut lines = Vec::new();
            for piece in &pieces {
                let style = &words.runs[piece.run].style;
                let Some(ink) = self.ink(&style.fills, coat, area, &outline) else {
                    continue;
                };
                let shift = text.shift(piece.line, frame);
                let line = &text.lines[piece.line];
                let mut tag = Tag::new("tspan")
                    .at("x", piece.left + shift.x)
                    .at("y", line.baseline + shift.y - style.raise);
                if words.align == TextAlign::Justify && piece.is_stretched {
                    tag = tag.at("textLength", piece.right - piece.left);
                }
                let tag = styled(ink.fill(tag), style).saying(&piece.words);
                lines.push(match &style.link {
                    Some(to) => Tag::new("a").with("href", &**to).holding(vec![tag]),
                    None => tag,
                });
            }
            if !lines.is_empty() {
                all.push(together(lines));
            }
        }
        all
    }

    /// The same shape once for each fill, the first at the bottom.
    pub fn painted(
        &mut self,
        shape: &Tag,
        fills: &[Fill],
        area: SkRect,
        outline: &Outline,
    ) -> Vec<Tag> {
        let inks = self.inks(fills, area, outline).into_iter();
        inks.map(|ink| ink.fill(shape.clone())).collect()
    }

    /// What there is to see of some fills.
    pub fn inks(&mut self, fills: &[Fill], area: SkRect, outline: &Outline) -> Vec<Ink> {
        (0..fills.len())
            .filter_map(|at| self.ink(fills, at, area, outline))
            .collect()
    }
}

/// Words in one style on one line.
struct Piece {
    line: usize,
    run: usize,
    left: f32,
    right: f32,
    words: String,
    /// Whether its line was stretched to reach both sides.
    is_stretched: bool,
}

fn pieces(text: &SetText, words: &Words) -> Vec<Piece> {
    let whole = words.text();
    let mut start = 0;
    let runs: Vec<Range<usize>> = words
        .runs
        .iter()
        .map(|run| {
            let range = start..start + run.text.len();
            start = range.end;
            range
        })
        .collect();
    let mut pieces: Vec<Piece> = Vec::new();
    for glyphs in &text.glyphs {
        let (Some(first), Some(line)) = (glyphs.at.first(), text.lines.get(glyphs.line)) else {
            continue;
        };
        let right = glyphs.end.min(line.width.max(first.x));
        // One font may fill in for another in the middle of a run.
        if let Some(last) = pieces.last_mut()
            && (last.line, last.run) == (glyphs.line, glyphs.run)
        {
            last.left = last.left.min(first.x);
            last.right = last.right.max(right);
            continue;
        }
        let own = &runs[glyphs.run];
        let from = line.bytes.start.max(own.start);
        let to = line.bytes.end.min(own.end);
        let said = whole.get(from..to).unwrap_or_default();
        pieces.push(Piece {
            line: glyphs.line,
            run: glyphs.run,
            left: first.x,
            right,
            words: said.trim_end_matches(['\n', '\r']).to_owned(),
            is_stretched: glyphs.line + 1 < text.lines.len() && !whole[..to].ends_with('\n'),
        });
    }
    // Spaces at the end of a line would count when something is lined up.
    for at in 0..pieces.len() {
        let is_last = pieces
            .get(at + 1)
            .is_none_or(|next| next.line != pieces[at].line);
        if is_last {
            let words = pieces[at].words.trim_end().to_owned();
            pieces[at].words = words;
        }
    }
    pieces.retain(|piece| !piece.words.is_empty());
    pieces
}

/// The look of some letters.
fn styled(tag: Tag, style: &TextStyle) -> Tag {
    let mut tag = tag
        .with("font-family", &*style.font)
        .at("font-size", style.size)
        .unless(400.0, "font-weight", style.weight)
        .unless(0.0, "letter-spacing", style.tracking);
    if style.italic {
        tag.put("font-style", "italic");
    }
    let lines = [
        (style.underline, "underline"),
        (style.strike, "line-through"),
    ];
    let lines: Vec<_> = lines.iter().filter(|(is_on, _)| *is_on).collect();
    if !lines.is_empty() {
        let lines: Vec<&str> = lines.iter().map(|(_, name)| *name).collect();
        tag.put("text-decoration", lines.join(" "));
    }
    let mut more = Vec::new();
    let features = style.features.iter().filter_map(|text| font_feature(text));
    let features = features.map(|(name, value)| format!("'{name}' {value}"));
    let features: Vec<String> = features.collect();
    if !features.is_empty() {
        more.push(format!("font-feature-settings:{}", features.join(",")));
    }
    if !style.axes.is_empty() {
        let axes = style.axes.iter();
        let axes: Vec<String> = axes
            .map(|(name, value)| format!("'{name}' {value}"))
            .collect();
        more.push(format!("font-variation-settings:{}", axes.join(",")));
    }
    if !more.is_empty() {
        let before = tag.get("style").map(str::to_owned);
        let all: Vec<String> = before.into_iter().chain(more).collect();
        tag.put("style", all.join(";"));
    }
    tag
}

/// Lines of text as one element. What is the same for all of them is said
/// once.
fn together(mut lines: Vec<Tag>) -> Tag {
    let mut text = Tag::new("text");
    if let [only] = &mut lines[..]
        && only.name == "tspan"
    {
        only.name = "text";
        let only = std::mem::take(only);
        return kept(only);
    }
    let shared: Vec<(&'static str, String)> = lines[0]
        .attrs
        .iter()
        .filter(|(name, value)| {
            !matches!(*name, "x" | "y" | "textLength" | "href")
                && lines.iter().all(|line| line.get(name) == Some(value))
        })
        .cloned()
        .collect();
    for line in &mut lines {
        line.attrs
            .retain(|(name, _)| !shared.iter().any(|(known, _)| known == name));
    }
    text.attrs = shared;
    kept(text.holding(lines))
}

/// Spaces in text stay as they are.
fn kept(mut text: Tag) -> Tag {
    let before = text.get("style").map(|style| format!("{style};"));
    text.put(
        "style",
        format!("{}white-space:pre", before.unwrap_or_default()),
    );
    text.with("xml:space", "preserve")
}

#[cfg(test)]
#[path = "words_tests.rs"]
mod tests;
