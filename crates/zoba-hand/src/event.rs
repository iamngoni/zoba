//
//  Zoba
//  event.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What the mouse and the keyboard do.

/// The keys that change what others do, and whether they are held down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "each is a key of its own")]
pub struct Keys {
    /// ⇧
    pub shift: bool,
    /// ⌥
    pub alt: bool,
    /// ⌘
    pub command: bool,
    /// ⌃
    pub control: bool,
    /// The space bar.
    pub space: bool,
}

/// A button of the mouse.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Button {
    /// The one that does things.
    #[default]
    Left,
    /// The one that opens menus.
    Right,
    /// The wheel, which moves the page.
    Middle,
}

/// A button that goes down.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Press {
    /// Where on the canvas, in points.
    pub at: (f64, f64),
    /// Which one.
    pub button: Button,
    /// How many times in a row, counting this one.
    pub clicks: usize,
    /// The keys that are held.
    pub keys: Keys,
}
