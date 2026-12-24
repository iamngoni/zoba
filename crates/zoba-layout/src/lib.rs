//
//  Zoba
//  lib.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Works out where every layer goes and how big it is.
//!
//! A [`Node`] arrives knowing what it asks for: a size, a share of the room,
//! or to hug what is inside. [`place`] fills in [`Node::rect`] for it and
//! everything in it. Widths are settled first and heights after them, because
//! how tall text is depends on how wide it is.
//!
//! The rules, where they differ from CSS:
//!
//! - Nothing shrinks. What doesn't fit sticks out.
//! - Layers that fill share what the others leave, and don't count towards a
//!   parent that hugs.
//! - A turned layer takes the space of its turned box.
//! - Padding belongs to a layout. Freely placed layers are measured from the
//!   edges of the frame itself.

mod flow;
mod grid;
mod place;
mod share;
mod space;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

use zoba_doc::{Node, Rect, Words};

pub use grid::Cell;
pub use place::{NOTE_PADDING, cells_of, flows, note_words, place, screen, stretches};
pub use space::{Space, SpaceKind, spaces};

/// How big some text is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextSize {
    /// The width of its longest line.
    pub w: f64,
    /// The height of all its lines.
    pub h: f64,
    /// How far down its first line sits on.
    pub baseline: f64,
}

/// What layout has to ask others about.
pub trait Measure {
    /// How big text is in lines at most `width` wide. Without a width it only
    /// breaks where it says so.
    fn text(&mut self, words: &Words, width: Option<f64>) -> TextSize;

    /// The box around an SVG path, in its own space. `None` when it can't be
    /// read or is empty.
    fn outline(&mut self, data: &str) -> Option<Rect>;

    /// The layers a script draws, now that the size of its node is known.
    /// They are placed freely inside it.
    fn script(&mut self, node: &Node) -> Vec<Node>;
}
