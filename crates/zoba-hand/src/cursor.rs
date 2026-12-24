//
//  Zoba
//  cursor.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What the pointer looks like, which tells what a press would do.

use zoba_view::Affine;

use crate::{
    coat::Knob,
    drag::Drag,
    frame::{Grip, Hold, way_of},
    hand::Hand,
    spacing::goes_across,
    tool::Tool,
};

/// What the pointer looks like.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Cursor {
    /// An arrow, to select and move things.
    #[default]
    Arrow,
    /// An open hand: the page can be moved.
    Open,
    /// A closed hand: something is being moved.
    Closed,
    /// A finger, for what opens when it is clicked.
    Finger,
    /// A cross, to draw with.
    Cross,
    /// A bar, to write or select words with.
    Words,
    /// An arrow with a plus: what is moved is a copy.
    Copy,
    /// An arrow to both sides, along a line this many degrees clockwise from
    /// one that lies flat. It is from 0 up to 180.
    Size(f64),
    /// An arrow around a corner, which is this many degrees clockwise from the
    /// right, from 0 up to 360.
    Turn(f64),
}

impl Cursor {
    /// The arrow for a side or corner of something that lies this way on the
    /// canvas.
    fn sizing(way: &Affine, grip: Grip) -> Self {
        Self::Size(way_of(way, grip).rem_euclid(180.0) % 180.0)
    }

    fn turning(angle: f64) -> Self {
        Self::Turn(angle.rem_euclid(360.0) % 360.0)
    }
}

impl Hand {
    /// What the pointer should look like where it is now.
    #[must_use]
    pub fn cursor(&self) -> Cursor {
        match (&self.drag, self.pointer) {
            (Some(drag), _) => self.while_dragging(drag),
            (None, Some(at)) => self.while_pointing(at),
            (None, None) => Cursor::Arrow,
        }
    }

    fn while_dragging(&self, drag: &Drag) -> Cursor {
        let way = self.frame().map_or_else(Affine::default, |own| own.way);
        match drag {
            Drag::Pan { .. } => Cursor::Closed,
            Drag::Move(_) if self.keys.alt => Cursor::Copy,
            Drag::Size(own) => Cursor::sizing(&way, own.grip),
            Drag::Turn(own) => Cursor::turning(own.corner(self)),
            Drag::Draw(_) | Drag::Sketch(_) => Cursor::Cross,
            Drag::Mark(_) => Cursor::Words,
            Drag::Dye(own) => self.on_paint(own.knob, true),
            Drag::Space(own) => space(&way, goes_across(own.kind)),
            Drag::Guide(own) => space(&Affine::default(), own.is_upright),
            _ => Cursor::Arrow,
        }
    }

    fn while_pointing(&self, at: (f64, f64)) -> Cursor {
        if let Some(is_upright) = self.ruler_at(at) {
            return space(&Affine::default(), is_upright);
        }
        if self.is_under_ruler(at) {
            return Cursor::Arrow;
        }
        if self.typing.is_some() {
            let page = self.camera.page(at);
            let is_in = self.frame().is_some_and(|own| own.holds(page));
            return if is_in { Cursor::Words } else { Cursor::Arrow };
        }
        if self.keys.space || self.tool == Tool::Hand {
            return Cursor::Open;
        }
        if self.tool != Tool::Move {
            return Cursor::Cross;
        }
        if self.points.is_some() {
            return Cursor::Arrow;
        }
        if let Some(painting) = &self.painting {
            let on_paint = |knob| self.on_paint(knob, false);
            return painting.over.map_or(Cursor::Arrow, on_paint);
        }
        let way = self.frame().map_or_else(Affine::default, |own| own.way);
        match self.hold_at(at) {
            Some(Hold::Size(grip)) => return Cursor::sizing(&way, grip),
            Some(Hold::Turn(grip)) => return Cursor::turning(way_of(&way, grip)),
            Some(Hold::Round(_)) => return Cursor::Arrow,
            None => {}
        }
        if self.comment_at(at).is_some() {
            Cursor::Finger
        } else if let Some(bar) = self.bar_at(at) {
            space(&way, goes_across(bar.kind))
        } else if let Some(guide) = self.guide_at(at) {
            space(&Affine::default(), guide.is_upright)
        } else {
            Cursor::Arrow
        }
    }

    /// The pointer over a handle of some paint.
    fn on_paint(&self, knob: Knob, is_held: bool) -> Cursor {
        let way = self.frame().map_or_else(Affine::default, |own| own.way);
        match knob {
            Knob::Frame(grip) | Knob::Corner(grip) => Cursor::sizing(&way, grip),
            Knob::Picture if is_held => Cursor::Closed,
            Knob::Picture => Cursor::Open,
            _ => Cursor::Arrow,
        }
    }
}

/// The arrow for something that is dragged across or down.
fn space(way: &Affine, is_across: bool) -> Cursor {
    let grip = if is_across {
        Grip::new(1, 0)
    } else {
        Grip::new(0, 1)
    };
    Cursor::sizing(way, grip)
}

#[cfg(test)]
#[path = "cursor_tests.rs"]
mod tests;
