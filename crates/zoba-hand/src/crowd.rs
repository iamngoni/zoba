//
//  Zoba
//  crowd.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The others at work in a design, and the colours to tell them apart.

use std::sync::Arc;

use zoba_file::{Color, Id};

use crate::YOU;

/// Somebody else at work, such as an agent.
#[derive(Clone, Debug, PartialEq)]
pub struct Busy {
    /// Who.
    pub name: Arc<str>,
    /// Their colour.
    pub color: Color,
    /// The layers they are at.
    pub on: Vec<Id>,
}

/// Agents that have a colour of their own.
const KNOWN: [(&str, Color); 3] = [
    ("claude", Color::rgb(0xE0, 0x8A, 0x66)),
    ("codex", Color::rgb(0x58, 0xBD, 0x92)),
    ("opencode", Color::rgb(0xD3, 0xB0, 0x4A)),
];

/// The person at this Mac, in the blue of what they select.
const OWN: Color = Color::rgb(0x3D, 0x7B, 0xFF);

/// Colours that can be told apart, for everybody else.
const CROWD: [Color; 8] = [
    Color::rgb(0xE8, 0x59, 0x0C),
    Color::rgb(0x0C, 0x8C, 0x6A),
    Color::rgb(0xC2, 0x25, 0x5C),
    Color::rgb(0x1C, 0x7E, 0xD6),
    Color::rgb(0x7A, 0x3F, 0xD9),
    Color::rgb(0x5C, 0x94, 0x0D),
    Color::rgb(0xB0, 0x6A, 0x00),
    Color::rgb(0x0B, 0x72, 0x85),
];

/// Words on a colour that is too light for white ones.
const INK: Color = Color::rgb(0x1E, 0x14, 0x10);

impl Busy {
    /// A colour for somebody, which is always the same for the same name.
    #[must_use]
    pub fn color_of(name: &str) -> Color {
        if name == YOU {
            return OWN;
        }
        let spoken = name.to_lowercase();
        if let Some((_, color)) = KNOWN.iter().find(|(own, _)| spoken.starts_with(own)) {
            return *color;
        }
        let sum = name.bytes().fold(7_usize, |sum, letter| {
            sum.wrapping_mul(31).wrapping_add(usize::from(letter))
        });
        CROWD[sum % CROWD.len()]
    }

    /// A colour that words can have on this paper: the colour itself, or so
    /// much darker or lighter that they can be read.
    #[must_use]
    pub fn words_in(color: Color, paper: Color) -> Color {
        let end = if paper.luminance() > 0.4 {
            INK
        } else {
            Color::WHITE
        };
        let steps = (0..=u8::MAX).step_by(16);
        let mut all = steps.map(|step| end.with_alpha(step).over(color));
        all.find(|own| own.contrast(paper) >= 4.5).unwrap_or(end)
    }

    /// The colour of words on a colour: `paper` where that can be read.
    #[must_use]
    pub fn ink_on(color: Color, paper: Color) -> Color {
        if color.contrast(paper) >= 3.0 {
            paper
        } else {
            INK
        }
    }
}

#[cfg(test)]
#[path = "crowd_tests.rs"]
mod tests;
