//
//  Zoba
//  ramp.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Where the colours of a gradient go: along a line, outwards in rings, or
//! round a point.

use skia_safe::{Matrix, PathBuilder, Rect as Box};
use zoba_doc::GradientStop;
use zoba_draw::{Curve, Knot, Place, Strand};
use zoba_file::{Color, PaintKind, Point, Real, Stop};

use super::Knob;
use crate::easel::{point, px};

/// How far round a point that has no ring of its own its colours are shown,
/// as a part of the layer's shorter side.
const NEAR: f64 = 0.4;

/// A gradient in the space of its layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ramp {
    form: Form,
    /// How big the layer is where the gradient is worked out.
    room: (f64, f64),
    /// How many times as big it is in its own space.
    scale: (f64, f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Form {
    /// From one point to another.
    Line { from: Place, to: Place },
    /// Outwards from the middle. The first radius is the way the colours are
    /// lined up, and the other one is across it.
    Rings(Ring),
    /// Clockwise round the middle, from the top.
    Round {
        ring: Ring,
        /// Whether it has no size of its own.
        is_circle: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Ring {
    middle: Place,
    radii: (f64, f64),
    /// Degrees clockwise.
    angle: f64,
}

fn turned((x, y): Place, angle: f64) -> Place {
    let (sin, cos) = angle.to_radians().sin_cos();
    (cos * x - sin * y, sin * x + cos * y)
}

/// A part of a side. A side without a length has none.
fn part(length: f64, of: f64) -> f64 {
    if of.abs() < 1e-9 { 0.0 } else { length / of }
}

pub(super) fn real(value: f64) -> Real {
    Real::fraction(value).unwrap_or(Real::ZERO)
}

fn pair(place: Place, room: (f64, f64)) -> Point {
    [real(part(place.0, room.0)), real(part(place.1, room.1))]
}

impl Ring {
    /// A place of its own space, where the ring is a circle around 0, 0 with
    /// a radius of one, in the space it is in.
    fn place(&self, (x, y): Place) -> Place {
        let (x, y) = turned((x * self.radii.0, y * self.radii.1), self.angle);
        (self.middle.0 + x, self.middle.1 + y)
    }

    /// The other way round, without the radii.
    fn local(&self, (x, y): Place) -> Place {
        turned((x - self.middle.0, y - self.middle.1), -self.angle)
    }
}

impl Ramp {
    /// The gradient of a layer this big. `None` for any other paint.
    pub fn new(paint: &PaintKind, (w, h): (f64, f64)) -> Option<Self> {
        let (PaintKind::Linear { stretch, .. }
        | PaintKind::Radial { stretch, .. }
        | PaintKind::Angular { stretch, .. }) = paint
        else {
            return None;
        };
        let (room, scale) = if *stretch {
            ((1.0, 1.0), (w.max(1e-3), h.max(1e-3)))
        } else {
            ((w, h), (1.0, 1.0))
        };
        let at = |point: &Point| (point[0].get() * room.0, point[1].get() * room.1);
        let half = |size: &Point| {
            let (w, h) = at(size);
            (w / 2.0, h / 2.0)
        };
        let form = match paint {
            PaintKind::Linear { from, to, .. } => Form::Line {
                from: at(from),
                to: at(to),
            },
            PaintKind::Radial {
                at: middle,
                size,
                angle,
                ..
            } => Form::Rings(Ring {
                middle: at(middle),
                radii: half(size),
                angle: angle.get(),
            }),
            PaintKind::Angular {
                at: middle,
                size,
                angle,
                ..
            } => {
                let near = room.0.min(room.1) * NEAR;
                Form::Round {
                    ring: Ring {
                        middle: at(middle),
                        radii: size.as_ref().map_or((near, near), half),
                        angle: angle.get(),
                    },
                    is_circle: size.is_none(),
                }
            }
            _ => return None,
        };
        Some(Self { form, room, scale })
    }

    /// To the space of the layer.
    fn out(&self, (x, y): Place) -> Place {
        (x * self.scale.0, y * self.scale.1)
    }

    /// From there to where the gradient is worked out.
    fn back(&self, (x, y): Place) -> Place {
        (x / self.scale.0, y / self.scale.1)
    }

    /// Where a colour this far along is.
    pub fn place(&self, along: f64) -> Place {
        self.out(match &self.form {
            Form::Line { from, to } => (
                from.0 + (to.0 - from.0) * along,
                from.1 + (to.1 - from.1) * along,
            ),
            Form::Rings(ring) => ring.place((along, 0.0)),
            Form::Round { ring, .. } => {
                let (sin, cos) = (along * 360.0 - 90.0).to_radians().sin_cos();
                ring.place((cos, sin))
            }
        })
    }

    /// How far along a place is, from 0 to 1.
    pub fn along(&self, place: Place) -> f64 {
        let place = self.back(place);
        match &self.form {
            Form::Line { from, to } => {
                let (x, y) = (to.0 - from.0, to.1 - from.1);
                let done = (place.0 - from.0) * x + (place.1 - from.1) * y;
                part(done, x * x + y * y).clamp(0.0, 1.0)
            }
            Form::Rings(ring) => {
                let (x, _) = ring.local(place);
                part(x, ring.radii.0).clamp(0.0, 1.0)
            }
            Form::Round { ring, .. } => {
                let (x, y) = ring.local(place);
                let (x, y) = (part(x, ring.radii.0), part(y, ring.radii.1));
                ((y.atan2(x).to_degrees() + 90.0) / 360.0).rem_euclid(1.0)
            }
        }
    }

    /// What there is to take hold of, and where.
    pub fn knobs(&self) -> Vec<(Knob, Place)> {
        let knobs = match &self.form {
            Form::Line { from, to } => vec![(Knob::From, *from), (Knob::To, *to)],
            Form::Rings(ring) => vec![
                (Knob::Middle, ring.middle),
                (Knob::To, ring.place((1.0, 0.0))),
                (Knob::Side, ring.place((0.0, 1.0))),
            ],
            Form::Round { ring, is_circle } => {
                let mut knobs = vec![
                    (Knob::Middle, ring.middle),
                    (Knob::To, ring.place((0.0, -1.0))),
                ];
                if !is_circle {
                    knobs.push((Knob::Side, ring.place((1.0, 0.0))));
                }
                knobs
            }
        };
        let out = |(knob, place)| (knob, self.out(place));
        knobs.into_iter().map(out).collect()
    }

    /// The line that its colours are along.
    pub fn line(&self) -> Curve {
        if let Form::Round { ring, .. } = &self.form {
            return self.round(ring);
        }
        Curve {
            strands: vec![Strand {
                knots: vec![Knot::new(self.place(0.0)), Knot::new(self.place(1.0))],
                is_closed: false,
            }],
        }
    }

    /// The last ring, when it goes outwards.
    pub fn edge(&self) -> Option<Curve> {
        match &self.form {
            Form::Rings(ring) => Some(self.round(ring)),
            _ => None,
        }
    }

    fn round(&self, ring: &Ring) -> Curve {
        let mut path = PathBuilder::new();
        path.add_oval(Box::new(-1.0, -1.0, 1.0, 1.0), None, None);
        let mut way = Matrix::scale((px(self.scale.0), px(self.scale.1)));
        way.pre_translate(point(ring.middle))
            .pre_rotate(px(ring.angle), None)
            .pre_scale((px(ring.radii.0), px(ring.radii.1)), None);
        Curve::from(&path.detach().with_transform(&way))
    }

    /// Which way it goes, in degrees clockwise.
    pub fn angle(&self) -> f64 {
        match &self.form {
            Form::Line { from, to } => {
                let (from, to) = (self.out(*from), self.out(*to));
                (to.1 - from.1).atan2(to.0 - from.0).to_degrees()
            }
            Form::Rings(ring) | Form::Round { ring, .. } => ring.angle,
        }
    }

    /// The same with one of its handles somewhere else. `steps` says in which
    /// steps it may turn, in degrees.
    pub fn moved(&self, knob: Knob, to: Place, steps: Option<f64>) -> Self {
        let mut now = *self;
        let whole = |angle: f64| steps.map_or(angle, |by| (angle / by).round() * by);
        // Turning is even in the space of the layer, not in a square that is
        // stretched over it.
        let straight = |from: Place, to: Place| {
            let from = self.out(from);
            let (x, y) = (to.0 - from.0, to.1 - from.1);
            let angle = whole(y.atan2(x).to_degrees());
            let far = x.hypot(y);
            let (x, y) = turned((far, 0.0), angle);
            self.back((from.0 + x, from.1 + y))
        };
        let place = self.back(to);
        match &mut now.form {
            Form::Line { from, to: end } => match knob {
                Knob::From if steps.is_some() => *from = straight(*end, to),
                Knob::From => *from = place,
                Knob::To if steps.is_some() => *end = straight(*from, to),
                Knob::To => *end = place,
                _ => {}
            },
            Form::Rings(ring) => match knob {
                Knob::Middle => ring.middle = place,
                Knob::To => {
                    let (x, y) = (place.0 - ring.middle.0, place.1 - ring.middle.1);
                    ring.turn(whole(y.atan2(x).to_degrees()), x.hypot(y), true);
                }
                Knob::Side => ring.radii.1 = ring.local(place).1.abs(),
                _ => {}
            },
            Form::Round { ring, .. } => match knob {
                Knob::Middle => ring.middle = place,
                Knob::To => {
                    let (x, y) = (place.0 - ring.middle.0, place.1 - ring.middle.1);
                    let angle = whole(y.atan2(x).to_degrees() + 90.0);
                    ring.turn(angle.rem_euclid(360.0), x.hypot(y), false);
                }
                Knob::Side => ring.radii.0 = ring.local(place).0.abs(),
                _ => {}
            },
        }
        now
    }

    /// Writes down where it goes now.
    pub fn write(&self, paint: &mut PaintKind) {
        let size = |radii: (f64, f64)| pair((radii.0 * 2.0, radii.1 * 2.0), self.room);
        match (&self.form, paint) {
            (
                Form::Line { from, to },
                PaintKind::Linear {
                    from: own_from,
                    to: own_to,
                    ..
                },
            ) => {
                *own_from = pair(*from, self.room);
                *own_to = pair(*to, self.room);
            }
            (
                Form::Rings(ring),
                PaintKind::Radial {
                    at,
                    size: own,
                    angle,
                    ..
                },
            ) => {
                *at = pair(ring.middle, self.room);
                *own = size(ring.radii);
                *angle = Real::clamped(ring.angle);
            }
            (
                Form::Round { ring, is_circle },
                PaintKind::Angular {
                    at,
                    size: own,
                    angle,
                    ..
                },
            ) => {
                *at = pair(ring.middle, self.room);
                *own = (!is_circle).then(|| size(ring.radii));
                *angle = Real::clamped(ring.angle);
            }
            _ => {}
        }
    }
}

impl Ring {
    /// Turns it and changes how far out one side is. The other side stays in
    /// proportion.
    fn turn(&mut self, angle: f64, far: f64, is_first: bool) {
        let own = if is_first { self.radii.0 } else { self.radii.1 };
        self.angle = angle;
        if own > 1e-9 {
            let by = far / own;
            self.radii = (self.radii.0 * by, self.radii.1 * by);
        } else if is_first {
            self.radii.0 = far;
        } else {
            self.radii.1 = far;
        }
    }
}

/// The stops of a gradient.
#[must_use]
pub const fn stops_mut(paint: &mut PaintKind) -> Option<&mut Vec<Stop>> {
    match paint {
        PaintKind::Linear { stops, .. }
        | PaintKind::Radial { stops, .. }
        | PaintKind::Angular { stops, .. } => Some(stops),
        _ => None,
    }
}

/// The colour a gradient has this far along.
pub(super) fn color_at(stops: &[GradientStop], along: f64) -> Color {
    let mut stops = stops.to_vec();
    stops.sort_by(|one, other| one.at.total_cmp(&other.at));
    let next = stops.iter().position(|stop| f64::from(stop.at) >= along);
    let (Some(first), Some(last)) = (stops.first(), stops.last()) else {
        return Color::BLACK;
    };
    let (before, after) = match next {
        None => return last.color,
        Some(0) => return first.color,
        Some(next) => (&stops[next - 1], &stops[next]),
    };
    let far = f64::from(after.at) - f64::from(before.at);
    let share = part(along - f64::from(before.at), far);
    mixed(before.color, after.color, share)
}

/// The colour on the way from one to another, `share` being how much of that
/// is done.
#[must_use]
pub fn mixed(from: Color, to: Color, share: f64) -> Color {
    // What can be seen through counts less, as it does when it is drawn.
    let alpha = |color: Color| f64::from(color.a) / 255.0;
    let mixed = |from: f64, to: f64| from + (to - from) * share;
    let a = mixed(alpha(from), alpha(to));
    let byte = |value: f64| {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to a byte"
        )]
        let byte = value.round().clamp(0.0, 255.0) as u8;
        byte
    };
    let one = |own: fn(Color) -> u8| {
        let sum = mixed(
            f64::from(own(from)) * alpha(from),
            f64::from(own(to)) * alpha(to),
        );
        byte(part(sum, a))
    };
    Color::rgb(one(|own| own.r), one(|own| own.g), one(|own| own.b)).with_alpha(byte(a * 255.0))
}

#[cfg(test)]
#[path = "ramp_tests.rs"]
mod tests;
