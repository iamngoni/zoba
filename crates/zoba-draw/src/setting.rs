//
//  Zoba
//  setting.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Says where the words of a text layer are, for whoever has to judge them.

use std::ops::Range;

use zoba_doc::{Node, Rect, Shape};
use zoba_layout::TextSize;

use crate::{num::from_sk, scene::Artist, text::TextBox};

/// How the words of a layer are set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Setting {
    /// How big they are, which can be more than the layer.
    pub size: TextSize,
    /// The bytes of the text in each line.
    pub lines: Vec<Range<usize>>,
    /// The words, in stretches that share a line and a style.
    pub stretches: Vec<Stretch>,
}

/// Some words in one line that share a style.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    /// The line they are in, counted from the top.
    pub line: usize,
    /// Which of the words' runs they are from.
    pub run: usize,
    /// Where they are in the layer's own space. As tall as the line is.
    pub place: Rect,
    /// How far down the layer the letters stand.
    pub baseline: f64,
}

impl Artist {
    /// How the words of a text layer are set. Nothing for other layers.
    #[must_use]
    pub fn setting(&mut self, node: &Node) -> Setting {
        let Shape::Text(words) = &node.shape else {
            return Setting::default();
        };
        let all = words.text();
        let is_space = |at: usize| {
            let letter = all.get(at..).and_then(|rest| rest.chars().next());
            letter.is_none_or(char::is_whitespace)
        };
        let text = self.setter.set(words, Some(node.rect.w));
        let frame = TextBox::new(words, node.rect.w, node.rect.h);
        let mut stretches: Vec<Stretch> = Vec::new();
        for glyphs in &text.glyphs {
            // Spaces at either end can't be seen.
            let inks = || glyphs.starts.iter().map(|start| !is_space(*start));
            let (Some(first), Some(last)) =
                (inks().position(|ink| ink), inks().rposition(|ink| ink))
            else {
                continue;
            };
            let Some(line) = text.lines.get(glyphs.line) else {
                continue;
            };
            let shift = text.shift(glyphs.line, frame);
            let start = glyphs.at[first].x;
            let end = glyphs.at.get(last + 1).map_or(glyphs.end, |next| next.x);
            let place = skia_safe::Rect::new(
                start,
                line.top,
                end.min(line.width).max(start),
                line.top + line.height,
            );
            let place = from_sk(&place.with_offset(shift));
            // Letters of another font are in glyphs of their own.
            match stretches.last_mut() {
                Some(last) if (last.line, last.run) == (glyphs.line, glyphs.run) => {
                    last.place = last.place.union(&place);
                }
                _ => stretches.push(Stretch {
                    line: glyphs.line,
                    run: glyphs.run,
                    place,
                    baseline: f64::from(line.baseline + shift.y),
                }),
            }
        }
        Setting {
            size: text.size,
            lines: text.lines.iter().map(|line| line.bytes.clone()).collect(),
            stretches,
        }
    }
}

#[cfg(test)]
#[path = "setting_tests.rs"]
mod tests;
