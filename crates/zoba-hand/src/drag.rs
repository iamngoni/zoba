//
//  Zoba
//  drag.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What a button that goes down on the canvas starts, and what becomes of it.

mod drawing;
mod moving;
mod part;
mod sizing;
mod turning;

use std::sync::Arc;

use zoba_doc::Rect;
use zoba_draw::Spot;
use zoba_file::Path;
use zoba_view::{Laid, Placed};

use self::{
    drawing::Drawing,
    moving::Moving,
    sizing::Sizing,
    turning::{Rounding, Turning},
};
pub(crate) use self::{
    moving::{CATCH, around, settled, upright},
    part::Part,
    turning::turned,
};
use crate::{
    coat::Dye,
    event::{Button, Press},
    frame::{Grip, Hold},
    guiding::Guiding,
    hand::{Deed, Hand, STILL},
    pick::{self, is_screen},
    points::{Pulling, Sketch},
    snap::Caught,
    spacing::Spacing,
    tool::Tool,
    typing::{Marking, words_in},
};

/// What is going on while a button is down.
pub(crate) enum Drag {
    /// There is nothing here that can move.
    Nothing,
    /// The page moves with the pointer.
    Pan {
        last: (f64, f64),
    },
    /// Nothing yet: it could still be a click.
    Wait(Wait),
    /// Layers are selected with a box around them.
    Select(Select),
    Move(Box<Moving>),
    Size(Box<Sizing>),
    Turn(Box<Turning>),
    Round(Box<Rounding>),
    Draw(Box<Drawing>),
    /// Words of a text are selected.
    Mark(Marking),
    /// Points of a path are moved, or put down.
    Pull(Box<Pulling>),
    /// Points of a path are selected with a box around them.
    Rope {
        /// Where it started on the page.
        from: (f64, f64),
        /// What was selected before.
        before: Vec<Spot>,
    },
    /// The pencil draws.
    Sketch(Box<Sketch>),
    /// A gradient, a mesh or a picture is changed where it is.
    Dye(Box<Dye>),
    /// A gap or some padding of a layout gets larger or smaller.
    Space(Box<Spacing>),
    /// A guide is moved, or pulled out of a ruler.
    Guide(Box<Guiding>),
}

/// What there is to see of a drag, besides the change itself.
#[derive(Default)]
pub(crate) struct Shows {
    /// What it has caught on.
    pub caught: Vec<Caught>,
    /// Where it would go between others.
    pub line: Option<[(f64, f64); 2]>,
    /// The frame it would go into.
    pub into: Option<Path>,
    /// The box layers are selected with.
    pub select: Option<Rect>,
    /// Layers that follow the pointer.
    pub ghosts: Vec<Ghost>,
    /// Where the pencil has been, on the page.
    pub trace: Vec<(f64, f64)>,
    /// A few words beside the pointer.
    pub says: Option<String>,
}

/// A layer that follows the pointer while the design shows where it would go.
pub(crate) struct Ghost {
    pub laid: Arc<Laid>,
    pub path: Path,
    /// How far it is from where it was, on the page.
    pub by: (f64, f64),
}

/// A button that is down but hasn't moved.
pub(crate) struct Wait {
    /// Where it went down on the canvas.
    at: (f64, f64),
    then: Then,
    click: Click,
}

/// What starts once the pointer moves.
enum Then {
    Move,
    /// Selecting, among what is in a screen or on the page.
    Select(Option<Path>),
}

/// What happens if it never does.
enum Click {
    Nothing,
    /// Only this is selected.
    Pick(Path),
    /// This is too, or not any more.
    Switch(Path),
}

pub(crate) struct Select {
    /// Where it started on the page.
    from: (f64, f64),
    /// What was selected before.
    before: Vec<Path>,
    inside: Option<Path>,
}

impl Drag {
    /// The pointer moved.
    pub fn moved(self, hand: &mut Hand, to: (f64, f64)) -> Self {
        match self {
            Self::Nothing => Self::Nothing,
            Self::Pan { last } => {
                hand.camera = hand.camera.panned((last.0 - to.0, last.1 - to.1));
                Self::Pan { last: to }
            }
            Self::Wait(wait) => {
                if (to.0 - wait.at.0).hypot(to.1 - wait.at.1) < STILL {
                    return Self::Wait(wait);
                }
                wait.starts(hand)
                    .map_or(Self::Nothing, |drag| drag.moved(hand, to))
            }
            Self::Select(select) => {
                select.moved(hand, to);
                Self::Select(select)
            }
            Self::Move(mut own) => {
                own.moved(hand, to);
                Self::Move(own)
            }
            Self::Size(own) => {
                own.moved(hand, to);
                Self::Size(own)
            }
            Self::Turn(own) => {
                own.moved(hand, to);
                Self::Turn(own)
            }
            Self::Round(own) => {
                own.moved(hand, to);
                Self::Round(own)
            }
            Self::Draw(mut own) => {
                own.moved(hand, to);
                Self::Draw(own)
            }
            Self::Mark(marking) => {
                hand.mark_text(&marking, to);
                Self::Mark(marking)
            }
            Self::Pull(mut own) => {
                own.moved(hand, to);
                Self::Pull(own)
            }
            Self::Rope { from, before } => {
                hand.rope_points(from, &before, to);
                Self::Rope { from, before }
            }
            Self::Sketch(mut own) => {
                own.moved(hand, to);
                Self::Sketch(own)
            }
            Self::Dye(mut own) => {
                own.moved(hand, to);
                Self::Dye(own)
            }
            Self::Space(mut own) => {
                own.moved(hand, to);
                Self::Space(own)
            }
            Self::Guide(mut own) => {
                own.moved(hand, to);
                Self::Guide(own)
            }
        }
    }

    /// The button came up.
    pub fn end(self, hand: &mut Hand) {
        match self {
            Self::Nothing
            | Self::Pan { .. }
            | Self::Select(_)
            | Self::Mark(_)
            | Self::Rope { .. } => {}
            Self::Wait(wait) => match wait.click {
                Click::Nothing => {}
                Click::Pick(path) => hand.picked = vec![path],
                Click::Switch(path) => {
                    let had = hand.picked.len();
                    hand.picked.retain(|own| *own != path);
                    if hand.picked.len() == had {
                        hand.picked.push(path);
                    }
                }
            },
            Self::Move(own) => own.end(hand),
            Self::Size(own) => own.end(hand),
            Self::Turn(own) => own.end(hand),
            Self::Round(own) => own.end(hand),
            Self::Draw(own) => own.end(hand),
            Self::Pull(own) => own.end(hand),
            Self::Sketch(own) => own.end(hand),
            Self::Dye(own) => own.end(hand),
            Self::Space(own) => own.end(hand),
            Self::Guide(own) => own.end(hand),
        }
    }

    /// Somebody thought better of it.
    pub fn undone(self, hand: &mut Hand) {
        match self {
            Self::Select(select) => hand.picked = select.before,
            Self::Move(own) => own.undone(hand),
            Self::Pull(own) => own.undone(hand),
            Self::Dye(own) => own.undone(hand),
            Self::Guide(own) => own.undone(hand),
            Self::Rope { before, .. } => {
                if let Some(points) = &mut hand.points {
                    points.picked = before;
                }
            }
            _ => {}
        }
    }
}

impl Wait {
    fn starts(self, hand: &mut Hand) -> Option<Drag> {
        match self.then {
            Then::Move => Moving::new(hand, self.at).map(|own| Drag::Move(Box::new(own))),
            Then::Select(inside) => Some(Drag::Select(Select {
                from: hand.camera.page(self.at),
                before: hand.picked.clone(),
                inside,
            })),
        }
    }
}

impl Select {
    fn moved(&self, hand: &mut Hand, to: (f64, f64)) {
        let to = hand.camera.page(to);
        let area = between(self.from, to);
        let mut picked = self.before.clone();
        let mut look = |placed: Placed<'_>, has_to_fit: bool| {
            let bounds = placed.bounds();
            let is_in = if has_to_fit {
                bounds.union(&area) == area
            } else {
                touches(&bounds, &area)
            };
            let path = &placed.node.path;
            if is_in && !placed.node.locked && !picked.contains(path) {
                picked.push(path.clone());
            }
        };
        let view = Arc::clone(hand.view());
        match &self.inside {
            None => {
                for laid in view.page(hand.page) {
                    look(laid.placed(), is_screen(&laid));
                }
            }
            Some(inside) => {
                if let Some(laid) = view.holder(inside)
                    && let Some(placed) = laid.find(inside)
                {
                    placed.children().for_each(|child| look(child, false));
                }
            }
        }
        hand.picked = picked;
        hand.shows.select = Some(area);
    }
}

impl Hand {
    /// A button goes down with the tool that selects.
    pub(crate) fn press_layer(&mut self, press: Press) {
        let is_left = press.button == Button::Left;
        let title = self.title_at(press.at);
        // The name of a screen is where one would turn it otherwise.
        let hold = self
            .hold_at(press.at)
            .filter(|hold| title.is_none() || !matches!(hold, Hold::Turn(_)));
        if is_left && let Some(hold) = hold {
            self.take_hold(hold, press);
            return;
        }
        if is_left && let Some(comment) = self.comment_at(press.at) {
            self.tell(Deed::Read(comment));
            return;
        }
        let is_plain = is_left && title.is_none() && press.clicks < 2 && !press.keys.command;
        if is_plain && let Some(bar) = self.bar_at(press.at) {
            let own = Spacing::new(self, bar.kind, press.at);
            self.drag = own.map(|own| Drag::Space(Box::new(own)));
            return;
        }
        if is_plain && let Some(guide) = self.guide_at(press.at) {
            self.pick_guide(guide);
            let own = Guiding::new(self, guide.is_upright, Some(guide.at), press.at);
            self.drag = Some(Drag::Guide(Box::new(own)));
            return;
        }
        let view = Arc::clone(self.view());
        let keys = press.keys;
        if is_left && let Some(title) = title {
            self.press_title(title, press);
            return;
        }
        let chain = title.map_or_else(|| self.chain(press.at), |title| vec![title]);
        let is_double = press.clicks > 1 && !keys.shift && !keys.command;
        let target = if is_double {
            pick::deeper(&view, &chain, &self.picked)
        } else {
            pick::meant(&view, &chain, &self.picked, keys.command)
        };
        if !is_left {
            if let Some(target) = target.filter(|own| !self.picked.contains(own)) {
                self.picked = vec![target];
            }
            return;
        }
        // A double click on something that is selected already is for what is
        // in it: which part of a picture shows, or the points of a shape.
        if is_double
            && let Some(target) = target.clone()
            && self.picked.contains(&target)
            && (self.crop(&target) || self.edit_points(&target))
        {
            return;
        }
        // The same on words is for writing.
        if is_double
            && let Some(target) = &target
            && self.picked.contains(target)
            && view
                .holder(target)
                .and_then(|laid| words_in(laid.find(target)?.node))
                .is_some()
        {
            let target = target.clone();
            self.write_in(&target);
            return;
        }
        let at = self.camera.page(press.at);
        let is_over_picked = self.frame().is_some_and(|frame| frame.holds(at));
        let is_ground = |target: &Path| {
            let laid = view.holder(target);
            laid.is_some_and(|laid| laid.node.path == *target && is_screen(&laid))
        };
        let (then, click) = match target {
            None => {
                if !keys.shift {
                    self.picked.clear();
                }
                (Then::Select(None), Click::Nothing)
            }
            Some(target) if self.picked.contains(&target) => {
                let click = if keys.shift {
                    Click::Switch(target)
                } else {
                    Click::Pick(target)
                };
                (Then::Move, click)
            }
            // Something else lies over what is selected. Dragging moves what
            // is selected, and only a click means the other.
            Some(target) if is_over_picked && !keys.shift && !keys.command && !is_double => {
                (Then::Move, Click::Pick(target))
            }
            // On the ground of a screen one selects what is on it.
            Some(target) if is_ground(&target) => {
                let click = if keys.shift {
                    Click::Switch(target.clone())
                } else {
                    self.picked.clear();
                    Click::Pick(target.clone())
                };
                (Then::Select(Some(target)), click)
            }
            Some(target) => {
                if !keys.shift {
                    self.picked.clear();
                }
                self.picked.push(target);
                (Then::Move, Click::Nothing)
            }
        };
        self.drag = Some(Drag::Wait(Wait {
            at: press.at,
            then,
            click,
        }));
    }

    /// A button goes down on the name of a screen, which stands for all of it.
    fn press_title(&mut self, title: Path, press: Press) {
        if press.clicks > 1 {
            self.tell(Deed::Name(title.last()));
            return;
        }
        let is_picked = self.picked.contains(&title);
        let click = match (is_picked, press.keys.shift) {
            (true, true) => Click::Switch(title),
            (true, false) => Click::Pick(title),
            (false, is_more) => {
                if !is_more {
                    self.picked.clear();
                }
                self.picked.push(title);
                Click::Nothing
            }
        };
        self.drag = Some(Drag::Wait(Wait {
            at: press.at,
            then: Then::Move,
            click,
        }));
    }

    /// A button goes down on a handle.
    fn take_hold(&mut self, hold: Hold, press: Press) {
        let Some(frame) = self.frame() else { return };
        self.drag = match hold {
            Hold::Size(grip) if press.clicks > 1 => {
                self.hug(grip);
                None
            }
            Hold::Size(grip) => Some(Drag::Size(Box::new(Sizing::new(
                self, frame, grip, press.at,
            )))),
            Hold::Turn(grip) => {
                let own = Turning::new(self, &frame, grip, press.at);
                Some(Drag::Turn(Box::new(own)))
            }
            Hold::Round(grip) => {
                Rounding::new(self, frame, grip).map(|own| Drag::Round(Box::new(own)))
            }
        };
    }

    /// Makes what is selected as small as what is in it.
    fn hug(&mut self, grip: Grip) {
        let picked = self.picked.clone();
        let what = format!("Fitted {} to what is in it", self.called(&picked));
        self.change(what, |draft, _| {
            for path in &picked {
                let mut keys = zoba_file::JsonMap::new();
                if grip.across != 0 {
                    keys.insert("w".into(), "hug".into());
                }
                if grip.down != 0 {
                    keys.insert("h".into(), "hug".into());
                }
                draft.update(path, &keys)?;
            }
            Ok(())
        });
    }

    /// A button goes down with a tool that makes something.
    pub(crate) fn press_tool(&mut self, press: Press) {
        match self.tool.clone() {
            Tool::Move | Tool::Hand | Tool::Pen => {}
            Tool::Pencil => {
                self.picked.clear();
                self.drag = Some(Drag::Sketch(Box::new(Sketch::new(self, press.at))));
            }
            Tool::Comment => {
                let at = self.camera.page(press.at);
                let chain = self.chain(press.at);
                let deed = chain
                    .last()
                    .and_then(|path| {
                        // Comments are on layers of the design, not on the
                        // parts of a use.
                        let own = zoba_file::Path::from(path.first());
                        let laid = self.view().holder(&own)?;
                        let (x, y) = laid.find(&own)?.way.back()?.apply(at.0, at.1);
                        Some(Deed::Comment {
                            on: own.first(),
                            x,
                            y,
                        })
                    })
                    .unwrap_or(Deed::Comment {
                        on: self.page,
                        x: at.0,
                        y: at.1,
                    });
                self.tell(deed);
                self.tool = Tool::Move;
            }
            Tool::Draw(_) | Tool::Put(_) => {
                let drawing = Drawing::new(self, press.at);
                self.drag = Some(Drag::Draw(Box::new(drawing)));
            }
        }
    }
}

/// The box with these two corners.
pub(crate) fn between(a: (f64, f64), b: (f64, f64)) -> Rect {
    Rect::new(
        a.0.min(b.0),
        a.1.min(b.1),
        (a.0 - b.0).abs(),
        (a.1 - b.1).abs(),
    )
}

/// Whether two boxes meet. A line has no area, but can still be touched.
fn touches(a: &Rect, b: &Rect) -> bool {
    a.x <= b.right() && b.x <= a.right() && a.y <= b.bottom() && b.y <= a.bottom()
}

/// A length without the noise that sums leave in it.
pub(crate) fn round(length: f64) -> f64 {
    (length * 1000.0).round() / 1000.0 + 0.0
}

/// The same, for a file.
pub(crate) fn neat(length: f64) -> serde_json::Value {
    serde_json::json!(round(length))
}
