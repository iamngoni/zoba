//
//  Zoba
//  testing.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Text that is easy to measure in your head.

use zoba_doc::{Node, Rect, Words};

use crate::{Measure, TextSize};

/// Letters half as wide as they are tall, on lines a quarter taller than
/// that. Lines break at spaces.
///
/// An outline is written as its box: `"x y w h"`. A script draws `drawn`.
#[derive(Debug, Default)]
pub struct Plain {
    /// What scripts draw.
    pub drawn: Vec<Node>,
    /// How many times text was measured.
    pub measured: usize,
}

impl Measure for Plain {
    fn text(&mut self, words: &Words, width: Option<f64>) -> TextSize {
        self.measured += 1;
        let style = &words.runs[0].style;
        let size = f64::from(style.size);
        let letter = size / 2.0;
        #[expect(clippy::cast_precision_loss, reason = "short texts")]
        let wide = |text: &str| text.chars().count() as f64 * letter;
        let mut lines: Vec<f64> = Vec::new();
        for line in words.text().split('\n') {
            let mut current: Option<f64> = None;
            for word in line.split(' ') {
                current = Some(match current {
                    Some(so_far)
                        if width.is_some_and(|width| so_far + letter + wide(word) > width) =>
                    {
                        lines.push(so_far);
                        wide(word)
                    }
                    Some(so_far) => so_far + letter + wide(word),
                    None => wide(word),
                });
            }
            lines.extend(current);
        }
        lines.truncate(words.lines.unwrap_or(usize::MAX));
        let line = size * style.line_height.map_or(1.25, f64::from);
        #[expect(clippy::cast_precision_loss, reason = "few lines")]
        let h = lines.len() as f64 * line;
        TextSize {
            w: lines.iter().copied().fold(0.0, f64::max),
            h,
            baseline: size,
        }
    }

    fn outline(&mut self, data: &str) -> Option<Rect> {
        let mut sides = data.split(' ').map(str::parse);
        let mut side = || sides.next()?.ok();
        Some(Rect::new(side()?, side()?, side()?, side()?))
    }

    fn script(&mut self, _: &Node) -> Vec<Node> {
        self.drawn.clone()
    }
}
