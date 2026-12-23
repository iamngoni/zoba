//
//  Zoba
//  measure.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tells layout how big text and paths are.

use zoba_doc::{Node, Rect, Words};
use zoba_layout::{Measure, TextSize};

use crate::{num::from_sk, scene::Artist};

/// An artist measures what it is going to draw. It knows no scripts: whoever
/// runs those wraps it.
impl Measure for Artist {
    fn text(&mut self, words: &Words, width: Option<f64>) -> TextSize {
        self.setter.set(words, width).size
    }

    fn outline(&mut self, data: &str) -> Option<Rect> {
        self.shapes.bounds(data).map(|bounds| from_sk(&bounds))
    }

    fn script(&mut self, _: &Node) -> Vec<Node> {
        Vec::new()
    }
}
