//
//  Zoba
//  dye.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Paint that changes with the pointer.
//!
//! ⇧ turns a gradient in even steps and keeps the shape of what a picture is
//! seen through, ⌥ moves one side of something by itself or from the middle,
//! and ⌃ keeps things from catching on the sides and the middle of the layer.

use zoba_doc::{Draft, EditError, Rect, Why};
use zoba_draw::Place;
use zoba_file::{Bind, Paint, PaintKind};

use super::{
    Coat, Knob, Painting, Swatch,
    crop::Cut,
    mesh,
    ramp::{Ramp, real, stops_mut},
    with_stop,
};
use crate::{
    easel::number,
    event::Keys,
    hand::{Base, Hand, STILL},
    points::around,
    snap::Caught,
};

/// How close to the sides or the middle of the layer something catches, in
/// points of the canvas.
const CATCH: f64 = 7.0;

/// In which steps a gradient turns with ⇧, in degrees.
const STEPS: f64 = 15.0;

/// A handle of a coat of paint that somebody drags.
pub(crate) struct Dye {
    base: Base,
    coat: Coat,
    swatch: Swatch,
    pub knob: Knob,
    /// How the picture lies in the layer, when it is one.
    cut: Option<Cut>,
    /// Where the pointer went down on the canvas.
    start: Place,
    /// How far that was from the middle of the handle.
    off: Place,
    before: Painting,
    is_moved: bool,
    /// Whether it is a colour that wasn't there before.
    is_new: bool,
}

/// Puts a paint in the place of another one.
pub(super) fn write(draft: &mut Draft, coat: &Coat, paint: &Paint) -> Result<(), EditError> {
    let value = coat.painted(&draft.part(&coat.path)?.layer, paint.clone());
    let Some(value) = value else {
        return Err(EditError::new(Why::NotFound, "that paint isn't there"));
    };
    draft.set(&coat.path, coat.key(), Some(value))
}

/// How far along a line, in whole hundredths, which are easier to read.
fn neat(along: f64, keys: Keys) -> f64 {
    if keys.control {
        along
    } else {
        (along * 100.0).round() / 100.0
    }
}

impl Dye {
    pub fn new(hand: &mut Hand, swatch: Swatch, knob: Knob, at: Place) -> Self {
        let way = hand.camera.way().after(&swatch.way());
        let place = match (knob, swatch.ramp(), swatch.cut()) {
            // The mark of a colour is beside the line, but moves along it.
            (Knob::Stop(stop), Some(ramp), _) => {
                let along = swatch.places().get(stop).copied().unwrap_or_default();
                Some(ramp.place(along))
            }
            (Knob::Frame(grip), _, Some(cut)) => {
                let (x, y) = way.back().unwrap_or_default().apply(at.0, at.1);
                let (side, level) = grip.of(cut.frame.w, cut.frame.h);
                Some((
                    if grip.across == 0 { x } else { side },
                    if grip.down == 0 { y } else { level },
                ))
            }
            _ => None,
        };
        let place = place.map(|(x, y)| way.apply(x, y)).or_else(|| {
            let mut knobs = hand.knobs(&swatch).into_iter();
            knobs.find_map(|(own, place)| (own == knob).then_some(place))
        });
        let off = place.map_or((0.0, 0.0), |place| (at.0 - place.0, at.1 - place.1));
        let own = hand.painting.clone();
        let before = own.unwrap_or_else(|| Painting {
            coat: Coat::of_fill(swatch.part.path.clone(), 0),
            stop: 0,
            over: None,
        });
        if let (Knob::Stop(stop), Some(painting)) = (knob, &mut hand.painting) {
            painting.stop = stop;
        }
        let mut own = Self {
            base: hand.base(),
            coat: before.coat.clone(),
            cut: swatch.cut(),
            swatch,
            knob,
            start: at,
            off,
            before,
            is_moved: false,
            is_new: false,
        };
        // On the line there is a new colour at once.
        if let Knob::Line(along) = knob
            && let Some((kind, stop)) = {
                let Swatch { paint, fill, .. } = &own.swatch;
                with_stop(&paint.kind, &fill.kind, neat(along, hand.keys))
            }
        {
            own.swatch.paint.kind = kind.clone();
            own.knob = Knob::Stop(stop);
            own.is_moved = true;
            own.is_new = true;
            own.show(hand, kind, None);
            if let Some(painting) = &mut hand.painting {
                painting.stop = stop;
            }
        }
        own
    }

    /// Shows the layer with this paint, and with another frame if there is
    /// one.
    fn show(&self, hand: &mut Hand, kind: PaintKind, frame: Option<Rect>) {
        let paint = Paint {
            kind,
            ..self.swatch.paint.clone()
        };
        let part = &self.swatch.part;
        // What doesn't fit is told by the paint staying the same.
        let _ = hand.attempt_with(&self.base, std::slice::from_ref(&part.path), |draft, _| {
            write(draft, &self.coat, &paint)?;
            frame.map_or(Ok(()), |frame| {
                let node = part.node();
                let is_other = |one: f64, other: f64| (one - other).abs() > 1e-9;
                let resizes = (
                    is_other(frame.w, node.rect.w),
                    is_other(frame.h, node.rect.h),
                );
                part.put(draft, &around(node, &frame), resizes)
            })
        });
    }

    pub fn moved(&mut self, hand: &mut Hand, to: Place) {
        let far = (to.0 - self.start.0).hypot(to.1 - self.start.1);
        if !self.is_moved && far < STILL {
            return;
        }
        self.is_moved = true;
        let way = hand.camera.way().after(&self.swatch.way());
        let back = way.back().unwrap_or_default();
        let to = back.apply(to.0 - self.off.0, to.1 - self.off.1);
        let mut kind = self.swatch.paint.kind.clone();
        let mut frame = None;
        if let Some(ramp) = self.swatch.ramp() {
            self.pull(hand, &ramp, &mut kind, to);
        } else if let Some(cut) = self.cut {
            let from = back.apply(self.start.0 - self.off.0, self.start.1 - self.off.1);
            let now = self.cropped(hand, cut, from, to);
            let picture = (cut.whole.w, cut.whole.h);
            if let PaintKind::Image { fit, crop, .. } = &mut kind {
                *crop = now.crop();
                *fit = now.fit(self.swatch.picture().unwrap_or(picture));
            }
            frame = (now.frame != cut.frame).then_some(now.frame);
        } else {
            self.bend(hand, &mut kind, to);
        }
        self.show(hand, kind, frame);
    }

    /// Changes a gradient.
    fn pull(&self, hand: &mut Hand, ramp: &Ramp, kind: &mut PaintKind, to: Place) {
        let keys = hand.keys;
        if let Knob::Stop(stop) = self.knob {
            let along = neat(ramp.along(to), keys);
            if let Some(own) = stops_mut(kind).and_then(|stops| stops.get_mut(stop)) {
                own.at = Bind::Is(real(along));
            }
            hand.shows.says = Some(format!("{}%", number(along * 100.0)));
            return;
        }
        let steps = keys.shift.then_some(STEPS);
        let to = if steps.is_some() {
            to
        } else {
            self.caught(hand, to)
        };
        let now = ramp.moved(self.knob, to, steps);
        now.write(kind);
        if matches!(self.knob, Knob::From | Knob::To) {
            hand.shows.says = Some(format!("{}°", number(now.angle().round())));
        }
    }

    /// Moves a point of a mesh, or a handle of one.
    fn bend(&self, hand: &mut Hand, kind: &mut PaintKind, to: Place) {
        let (w, h) = self.swatch.size();
        let share = |(x, y): Place| (x / w.max(1e-9), y / h.max(1e-9));
        match self.knob {
            Knob::Stop(index) => {
                let to = self.caught(hand, to);
                mesh::move_point(kind, index, share(to));
            }
            Knob::Bend(index, side) => {
                mesh::move_bend(kind, index, side, share(to), hand.keys.alt);
            }
            _ => {}
        }
    }

    /// Moves a picture, or the frame it is seen through.
    fn cropped(&self, hand: &Hand, cut: Cut, from: Place, to: Place) -> Cut {
        let keys = hand.keys;
        match self.knob {
            Knob::Picture => cut.moved((to.0 - from.0, to.1 - from.1)),
            Knob::Corner(grip) => cut.sized(grip, to),
            Knob::Frame(grip) => {
                let to = if keys.control {
                    to
                } else {
                    (to.0.round(), to.1.round())
                };
                cut.framed(grip, to, keys.shift, keys.alt)
            }
            _ => cut,
        }
    }

    /// The same place, or one on the sides or the middle of the layer when
    /// that is close.
    fn caught(&self, hand: &mut Hand, to: Place) -> Place {
        if hand.keys.control {
            return to;
        }
        let (w, h) = self.swatch.size();
        let way = self.swatch.way();
        let near = CATCH / (hand.camera.zoom * way.scale()).max(1e-9);
        let snap = |at: f64, length: f64| {
            let sides = [0.0, length / 2.0, length].into_iter();
            sides
                .filter(|side| (at - side).abs() <= near)
                .min_by(|one, other| (at - one).abs().total_cmp(&(at - other).abs()))
        };
        let (x, y) = (snap(to.0, w), snap(to.1, h));
        let on = |(x, y): Place| way.apply(x, y);
        let lines = [x.map(|x| [(x, 0.0), (x, h)]), y.map(|y| [(0.0, y), (w, y)])];
        hand.shows.caught = lines
            .into_iter()
            .flatten()
            .map(|[from, to]| Caught::Line {
                from: on(from),
                to: on(to),
            })
            .collect();
        (x.unwrap_or(to.0), y.unwrap_or(to.1))
    }

    pub fn end(self, hand: &mut Hand) {
        if !self.is_moved {
            return;
        }
        let what = match &self.swatch.paint.kind {
            PaintKind::Image { .. } => "Cropped",
            PaintKind::Mesh { .. } => "Changed the mesh of",
            _ if self.is_new => "Added a colour to",
            _ => "Changed the gradient of",
        };
        let called = hand.called(std::slice::from_ref(&self.coat.path));
        hand.keep(format!("{what} {called}"), None);
    }

    pub fn undone(self, hand: &mut Hand) {
        hand.painting = Some(self.before);
    }
}
