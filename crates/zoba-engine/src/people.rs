//
//  Zoba
//  people.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Who is in a design, and what they are looking at.

use std::sync::Arc;

use zoba_file::{Id, Path};

use crate::{Author, Design};

/// The part of a page that is in view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// Its left edge.
    pub x: f64,
    /// Its top edge.
    pub y: f64,
    /// How wide it is.
    pub w: f64,
    /// How tall it is.
    pub h: f64,
    /// How large it is drawn. At 2, a unit is two points.
    pub zoom: f64,
}

/// What the user has selected, and what they are looking at.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Selection {
    /// The page they are on.
    pub page: Option<Id>,
    /// The layers they have selected, or the parts of uses.
    pub layers: Vec<Path>,
    /// What they see of the page.
    pub view: Option<View>,
}

/// Somebody who is working on something right now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Worker {
    /// Who.
    pub who: Author,
    /// The layers they are working in, by the one directly on a page.
    pub on: Vec<Id>,
    /// What they are doing, in a few words.
    pub what: Arc<str>,
    /// When they last did something, in milliseconds since 1970.
    pub at: i64,
}

/// How long after a change somebody still counts as working.
const BUSY: i64 = 3 * 60_000;

impl Worker {
    /// Whether they are likely to go on.
    #[must_use]
    pub const fn is_busy(&self, now: i64) -> bool {
        now - self.at < BUSY
    }
}

/// Something that happened.
#[derive(Clone, Debug)]
pub enum Event {
    /// A design was opened.
    Opened(Design),
    /// A design was closed.
    Closed(Design),
    /// Somebody changed it.
    Changed {
        /// The design.
        design: Design,
        /// The version it is now.
        revision: u64,
        /// Who.
        by: Author,
    },
    /// A library it uses is there now, or looks different.
    Linked(Design),
    /// Its file has everything.
    Saved(Design),
    /// Its file is somewhere else now.
    Moved(Design),
    /// Something went wrong with it, or is fine again.
    Trouble(Design),
    /// Somebody started or stopped working on something in it.
    Working(Design),
    /// The user selected something else, or looks at something else.
    Selected(Design),
    /// An agent connected.
    Joined(Author),
    /// An agent is gone.
    Left(Author),
}
