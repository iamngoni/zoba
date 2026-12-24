//
//  Zoba
//  coat.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Changing paint where it is: which way a gradient goes and where its
//! colours are, the points of a mesh, and which part of a picture shows.

mod crop;
mod dye;
mod mesh;
mod ramp;
mod shown;

use std::sync::Arc;

use zoba_doc::{Draft, Fill, FillKind, GradientStop, Node, Shape};
use zoba_draw::Place;
use zoba_file::{Bind, Color, Key, Layer, Paint, PaintKind, Paints, Path, Real, Stop, Value};
use zoba_view::{Affine, View, Views};

pub(crate) use self::dye::Dye;
pub use self::ramp::{mixed, stops_mut};
use self::{
    crop::Cut,
    mesh::net_of,
    ramp::{Ramp, color_at},
};
use crate::{drag::Part, event::Press, frame::Grip, hand::Hand, tool::Tool};

/// How close the pointer has to be to a handle, in points of the canvas.
const REACH: f64 = 8.0;
/// The same for a line.
const CLOSE: f64 = 6.0;
/// How far beside the line the colours of a gradient are.
const BESIDE: f64 = 17.0;
/// How far apart those are that are at the same place.
const APART: f64 = 20.0;
/// How much of an arrow key has to go along the line for it to move a colour.
const LEAST_ALONG: f64 = 0.2;

/// One coat of paint of a layer: of its fill, or of one of its borders.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Coat {
    /// The layer or part.
    pub path: Path,
    /// Which of its borders it is on. `None` is for its fill.
    pub border: Option<usize>,
    /// Which one it is, the lowest first.
    pub at: usize,
}

/// What of a coat of paint can be taken hold of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Knob {
    /// Where a line of colours starts.
    From,
    /// Where it ends, or how far out the last ring is.
    To,
    /// How wide a ring is the other way.
    Side,
    /// The middle of the rings.
    Middle,
    /// One of its colours.
    Stop(usize),
    /// A place on the line, where another colour could go.
    Line(f64),
    /// The handle of a point of a mesh that is on this side of it.
    Bend(usize, usize),
    /// A side or corner of the frame a picture is seen through.
    Frame(Grip),
    /// A corner of all of the picture.
    Corner(Grip),
    /// The picture itself.
    Picture,
}

/// Somebody who changes a coat of paint on the canvas.
#[derive(Clone, Debug)]
pub(crate) struct Painting {
    pub coat: Coat,
    /// Which of its colours is selected.
    pub stop: usize,
    /// What the pointer is over.
    pub over: Option<Knob>,
}

/// A coat of paint as it is now.
pub(crate) struct Swatch {
    pub part: Part,
    pub paint: Paint,
    /// What it looks like in the theme of its layer.
    pub fill: Fill,
}

impl Coat {
    /// A coat of a layer's fill, the lowest first.
    #[must_use]
    pub const fn of_fill(path: Path, at: usize) -> Self {
        Self {
            path,
            border: None,
            at,
        }
    }

    const fn key(&self) -> Key {
        if self.border.is_some() {
            Key::Stroke
        } else {
            Key::Fill
        }
    }

    /// The coats it is one of.
    fn paints<'a>(&self, layer: &'a Layer) -> Option<&'a Paints> {
        match (layer.get(self.key())?, self.border) {
            (Value::Paints(paints), None) => Some(paints),
            (Value::Strokes(borders), Some(at)) => borders.get(at).map(|own| &own.paint),
            _ => None,
        }
    }

    /// What its key has to be for the coat to be another one.
    fn painted(&self, layer: &Layer, paint: Paint) -> Option<Value> {
        let mut all = self.paints(layer)?.0.to_vec();
        *all.get_mut(self.at)? = paint;
        let all = Paints(all.into());
        match (layer.get(self.key())?, self.border) {
            (Value::Strokes(borders), Some(at)) => {
                let mut borders = borders.to_vec();
                borders.get_mut(at)?.paint = all;
                Some(Value::Strokes(borders.into()))
            }
            _ => Some(Value::Paints(all)),
        }
    }

    /// What it looks like on a layer that has been resolved. Coats that are
    /// hidden aren't there.
    fn seen(&self, paints: &Paints, node: &Node) -> Option<Fill> {
        let fills: &[Fill] = match (self.border, &node.shape) {
            (Some(at), _) => &node.borders.get(at)?.fills,
            (None, Shape::Text(words)) => &words.runs.first()?.style.fills,
            (None, _) => &node.fills,
        };
        let mut fills = fills.iter();
        let mut last = None;
        for paint in paints.0.get(..=self.at)? {
            last = None;
            if paint.hidden == Bind::Is(true) {
                continue;
            }
            let next = fills.clone().next();
            // Whether one that follows a variable is hidden shows only in
            // what comes next.
            if next.is_some_and(|fill| paint.hidden == Bind::Is(false) || is_like(paint, fill)) {
                last = fills.next();
            }
        }
        last.cloned()
    }
}

/// Whether a fill could be what a paint looks like.
fn is_like(paint: &Paint, fill: &Fill) -> bool {
    matches!(
        (&paint.kind, &fill.kind),
        (PaintKind::Solid(_), FillKind::Solid(_))
            | (PaintKind::Linear { .. }, FillKind::Linear { .. })
            | (PaintKind::Radial { .. }, FillKind::Radial { .. })
            | (PaintKind::Angular { .. }, FillKind::Angular { .. })
            | (PaintKind::Mesh { .. }, FillKind::Mesh { .. })
            | (
                PaintKind::Image { .. },
                FillKind::Image { .. } | FillKind::Missing(_)
            )
            | (
                PaintKind::Shader { .. },
                FillKind::Shader { .. } | FillKind::Missing(_)
            )
    )
}

/// Whether there is anything about a paint to take hold of on the canvas.
const fn has_knobs(kind: &FillKind) -> bool {
    matches!(
        kind,
        FillKind::Linear { .. }
            | FillKind::Radial { .. }
            | FillKind::Angular { .. }
            | FillKind::Mesh { .. }
            | FillKind::Image { .. }
    )
}

impl Swatch {
    /// From the space of its layer to the page's.
    pub fn way(&self) -> Affine {
        self.part.placed().way
    }

    pub fn size(&self) -> (f64, f64) {
        let node = self.part.node();
        (node.rect.w, node.rect.h)
    }

    pub fn ramp(&self) -> Option<Ramp> {
        Ramp::new(&self.paint.kind, self.size())
    }

    /// How the picture lies in the layer, when it is one.
    pub fn cut(&self) -> Option<Cut> {
        let FillKind::Image { asset, fit, crop } = &self.fill.kind else {
            return None;
        };
        let size = asset.size.map(|(w, h)| (f64::from(w), f64::from(h)))?;
        Cut::new(*fit, crop.map(f64::from), size, self.size())
    }

    /// How big the picture is by itself.
    pub fn picture(&self) -> Option<(f64, f64)> {
        let FillKind::Image { asset, .. } = &self.fill.kind else {
            return None;
        };
        asset.size.map(|(w, h)| (f64::from(w), f64::from(h)))
    }

    /// Its colours, in the order they are written in.
    pub fn colors(&self) -> Vec<Color> {
        match &self.fill.kind {
            FillKind::Linear { stops, .. }
            | FillKind::Radial { stops, .. }
            | FillKind::Angular { stops, .. } => stops.iter().map(|stop| stop.color).collect(),
            FillKind::Mesh { colors, .. } => colors.clone(),
            _ => Vec::new(),
        }
    }

    /// How far along its line its colours are.
    pub fn places(&self) -> Vec<f64> {
        match &self.fill.kind {
            FillKind::Linear { stops, .. }
            | FillKind::Radial { stops, .. }
            | FillKind::Angular { stops, .. } => {
                stops.iter().map(|stop| f64::from(stop.at)).collect()
            }
            _ => Vec::new(),
        }
    }
}

impl Hand {
    /// Starts to change a coat of paint on the canvas: a gradient, a mesh or a
    /// picture. Says whether it is one of those.
    pub fn edit_coat(&mut self, coat: Coat) -> bool {
        self.stop_typing();
        self.cancel();
        let view = Arc::clone(self.view());
        if self.swatch_in(&view, &coat).is_none() {
            return false;
        }
        self.stop_points();
        self.tool = Tool::Move;
        self.picked = vec![coat.path.clone()];
        self.hovered = None;
        self.painting = Some(Painting {
            coat,
            stop: 0,
            over: None,
        });
        true
    }

    /// Goes back to whole layers.
    pub fn stop_coat(&mut self) {
        self.painting = None;
    }

    /// The coat of paint that is being changed on the canvas.
    #[must_use]
    pub fn coat(&self) -> Option<&Coat> {
        self.painting.as_ref().map(|own| &own.coat)
    }

    /// Which colour of the gradient or mesh is selected.
    #[must_use]
    pub fn stop(&self) -> Option<usize> {
        let swatch = self.swatch()?;
        let own = self.painting.as_ref()?;
        (own.stop < swatch.colors().len()).then_some(own.stop)
    }

    /// Selects one of the colours.
    pub fn pick_stop(&mut self, stop: usize) {
        if let Some(own) = &mut self.painting {
            own.stop = stop;
        }
    }

    /// Lets one change which part of a picture shows. Of several pictures it
    /// is the topmost one. Says whether a layer has any.
    pub fn crop(&mut self, path: &Path) -> bool {
        let draft = Draft::new(self.view().doc());
        let Ok(part) = draft.part(path) else {
            return false;
        };
        let Some(Value::Paints(paints)) = part.layer.get(Key::Fill) else {
            return false;
        };
        let is_picture = |paint: &Paint| matches!(paint.kind, PaintKind::Image { .. });
        let at = paints.0.iter().rposition(is_picture);
        at.is_some_and(|at| self.edit_coat(Coat::of_fill(path.clone(), at)))
    }

    /// A coat of paint as a view shows it.
    fn swatch_in(&self, view: &View, coat: &Coat) -> Option<Swatch> {
        let part = Part::new(view, self.page, &coat.path)?;
        let draft = Draft::new(view.doc());
        let own = draft.part(&coat.path).ok()?;
        let paints = coat.paints(&own.layer)?;
        let fill = coat.seen(paints, part.node())?;
        let swatch = Swatch {
            paint: paints.0.get(coat.at)?.clone(),
            part,
            fill,
        };
        let is_there = has_knobs(&swatch.fill.kind) && is_like(&swatch.paint, &swatch.fill);
        let is_picture = matches!(swatch.fill.kind, FillKind::Image { .. });
        (is_there && (!is_picture || swatch.cut().is_some())).then_some(swatch)
    }

    /// The one that is being changed, as it is shown now.
    fn swatch(&self) -> Option<Swatch> {
        let coat = &self.painting.as_ref()?.coat;
        self.swatch_in(self.view(), coat)
    }

    /// Stops when the paint isn't there any more, or something else is
    /// selected.
    pub(crate) fn settle_coat(&mut self) {
        let Some(own) = &self.painting else { return };
        let is_own = self.picked[..] == [own.coat.path.clone()];
        let count = self.swatch().map(|swatch| swatch.colors().len());
        match (count, &mut self.painting) {
            (Some(count), Some(own)) if is_own => own.stop = own.stop.min(count.max(1) - 1),
            _ => self.painting = None,
        }
    }

    /// What can be taken hold of and where on the canvas it is. What is over
    /// others comes first.
    fn knobs(&self, swatch: &Swatch) -> Vec<(Knob, Place)> {
        let way = self.camera.way().after(&swatch.way());
        let on = |(x, y): Place| way.apply(x, y);
        let stop = self.painting.as_ref().map_or(0, |own| own.stop);
        let mut knobs = Vec::new();
        if let Some(ramp) = swatch.ramp() {
            let marks = beside(&ramp, &swatch.places(), &on).into_iter().enumerate();
            knobs.extend(marks.map(|(at, place)| (Knob::Stop(at), place)));
            // The one that is selected is over the others.
            knobs.sort_by_key(|(knob, _)| *knob != Knob::Stop(stop));
            knobs.extend(ramp.knobs().into_iter().map(|(knob, at)| (knob, on(at))));
        } else if let Some(net) = net_of(&swatch.paint.kind) {
            let (w, h) = swatch.size();
            let on = |(x, y): Place| on((x * w, y * h));
            let bends = (0..4).filter_map(|side| Some((side, net.bend(stop, side)?)));
            knobs.extend(bends.map(|(side, at)| (Knob::Bend(stop, side), on(at))));
            let places = net.places().enumerate();
            knobs.extend(places.map(|(at, place)| (Knob::Stop(at), on(place))));
        } else if let Some(cut) = swatch.cut() {
            let grips = Grip::CORNERS.into_iter();
            let corner = |rect: &zoba_doc::Rect, grip: Grip| {
                let (x, y) = grip.of(rect.w, rect.h);
                on((rect.x + x, rect.y + y))
            };
            knobs.extend(
                grips
                    .clone()
                    .map(|grip| (Knob::Frame(grip), corner(&cut.frame, grip))),
            );
            knobs.extend(grips.map(|grip| (Knob::Corner(grip), corner(&cut.whole, grip))));
        }
        knobs
    }

    /// What of the paint is at a point of the canvas.
    fn knob_at(&self, swatch: &Swatch, at: Place) -> Option<Knob> {
        let away = |place: &Place| (place.0 - at.0).hypot(place.1 - at.1);
        let knobs = self.knobs(swatch);
        let near = knobs.iter().filter(|(_, place)| away(place) <= REACH);
        let near = near.min_by(|one, other| away(&one.1).total_cmp(&away(&other.1)));
        if let Some((knob, _)) = near {
            return Some(*knob);
        }
        let way = self.camera.way().after(&swatch.way());
        let (x, y) = way.back()?.apply(at.0, at.1);
        let close = CLOSE / way.scale().max(1e-9);
        if let Some(ramp) = swatch.ramp() {
            let near = ramp.line().nearest((x, y), close)?;
            return Some(Knob::Line(ramp.along(near.at)));
        }
        let cut = swatch.cut()?;
        let (frame, whole) = (&cut.frame, &cut.whole);
        let is_by = |place: f64, side: f64| (place - side).abs() <= close;
        let is_level = y >= frame.y && y <= frame.bottom();
        let is_upright = x >= frame.x && x <= frame.right();
        let side = if is_level && is_by(x, frame.x) {
            Some(Grip::new(-1, 0))
        } else if is_level && is_by(x, frame.right()) {
            Some(Grip::new(1, 0))
        } else if is_upright && is_by(y, frame.y) {
            Some(Grip::new(0, -1))
        } else if is_upright && is_by(y, frame.bottom()) {
            Some(Grip::new(0, 1))
        } else {
            None
        };
        side.map(Knob::Frame)
            .or_else(|| whole.holds(x, y).then_some(Knob::Picture))
    }

    /// The pointer moves over the canvas without a button. Says whether it is
    /// on the paint.
    pub(crate) fn point_coat(&mut self, at: Place) -> bool {
        let over = self.swatch().and_then(|swatch| self.knob_at(&swatch, at));
        if let Some(own) = &mut self.painting {
            own.over = over;
        }
        over.is_some()
    }

    /// A button goes down while paint is being changed. Says whether it was
    /// for the paint.
    pub(crate) fn press_coat(&mut self, press: Press) -> bool {
        let Some(swatch) = self.swatch() else {
            return false;
        };
        let Some(knob) = self.knob_at(&swatch, press.at) else {
            return false;
        };
        if press.clicks > 1 {
            match knob {
                Knob::Picture => self.stop_coat(),
                Knob::Stop(at) => self.smooth_again(&swatch, at, None),
                Knob::Bend(at, side) => self.smooth_again(&swatch, at, Some(side)),
                _ => {}
            }
            return true;
        }
        let dye = Dye::new(self, swatch, knob, press.at);
        self.drag = Some(crate::drag::Drag::Dye(std::boxed::Box::new(dye)));
        true
    }

    /// Writes another paint in the place of the one that is being changed.
    /// Changes of one `kind` in a row are taken back as one.
    fn repaint(
        &mut self,
        swatch: &Swatch,
        what: &str,
        paint: PaintKind,
        kind: Option<&'static str>,
    ) -> bool {
        let Some(coat) = self.coat().cloned() else {
            return false;
        };
        let paint = Paint {
            kind: paint,
            ..swatch.paint.clone()
        };
        let what = format!("{what} {}", self.called(std::slice::from_ref(&coat.path)));
        let write = |draft: &mut Draft, _: &Views| dye::write(draft, &coat, &paint);
        match kind {
            Some(kind) => self.change_again(kind, what, write),
            None => self.change(what, write),
        }
    }

    /// Takes the handles of a point of a mesh back.
    fn smooth_again(&mut self, swatch: &Swatch, at: usize, side: Option<usize>) {
        let mut kind = swatch.paint.kind.clone();
        mesh::let_go(&mut kind, at, side);
        if kind != swatch.paint.kind {
            self.repaint(swatch, "Smoothed the mesh of", kind, None);
        }
    }

    /// Takes the selected colour out of a gradient. Says whether there is a
    /// colour to take out. A picture has none, so that the whole layer goes.
    pub(crate) fn remove_stop(&mut self) -> bool {
        let Some(swatch) = self.swatch() else {
            return false;
        };
        let at = self.painting.as_ref().map_or(0, |own| own.stop);
        let mut kind = swatch.paint.kind.clone();
        let Some(stops) = stops_mut(&mut kind) else {
            let is_mesh = matches!(kind, PaintKind::Mesh { .. });
            if is_mesh {
                self.cannot("The colours of a mesh go in whole rows and columns");
            }
            return is_mesh;
        };
        if stops.len() < 3 {
            self.cannot("A gradient needs at least two colours");
            return true;
        }
        if at < stops.len() {
            stops.remove(at);
        }
        if let Some(own) = &mut self.painting {
            own.stop = at.saturating_sub(1);
        }
        self.repaint(&swatch, "Removed a colour of", kind, None);
        true
    }

    /// Selects the next colour along the line, or the one before.
    pub(crate) fn step_stops(&mut self, by: isize) {
        let Some(swatch) = self.swatch() else { return };
        let places = swatch.places();
        let mut order: Vec<usize> = (0..swatch.colors().len()).collect();
        if !places.is_empty() {
            order.sort_by(|one, other| places[*one].total_cmp(&places[*other]));
        }
        let now = self.painting.as_ref().map_or(0, |own| own.stop);
        let at = order.iter().position(|own| *own == now);
        if let Some(next) = crate::acts::onward(&order, at, by) {
            self.pick_stop(*next);
        }
    }

    /// Moves the selected colour, or the picture in its frame, the way the
    /// arrow keys do. On a line it goes by hundredths. Says whether there is
    /// any paint to change.
    pub(crate) fn nudge_paint(&mut self, by: (f64, f64)) -> bool {
        let Some(swatch) = self.swatch() else {
            return false;
        };
        let at = self.painting.as_ref().map_or(0, |own| own.stop);
        let own = swatch.way();
        let back = own.back().unwrap_or_default();
        let (start, end) = (back.apply(0.0, 0.0), back.apply(by.0, by.1));
        let step = (end.0 - start.0, end.1 - start.1);
        let (w, h) = swatch.size();
        let mut kind = swatch.paint.kind.clone();
        let what = if let Some(ramp) = swatch.ramp() {
            let along = swatch.places().get(at).copied().unwrap_or_default();
            let way = direction(&ramp, along, &|(x, y)| own.apply(x, y));
            let much = by.0.hypot(by.1);
            let far = by.0 * way.0 + by.1 * way.1;
            if far.abs() < much * LEAST_ALONG {
                // Across the line there is nowhere to go.
                return true;
            }
            let now = along + much.copysign(far) / 100.0;
            if let Some(stop) = stops_mut(&mut kind).and_then(|stops| stops.get_mut(at)) {
                stop.at = Bind::Is(ramp::real(now.clamp(0.0, 1.0)));
            }
            "Moved a colour of"
        } else if let Some(net) = net_of(&kind) {
            if let Some((x, y)) = net.places().nth(at) {
                let share = |step: f64, side: f64| step / side.max(1e-9);
                mesh::move_point(&mut kind, at, (x + share(step.0, w), y + share(step.1, h)));
            }
            "Changed the mesh of"
        } else {
            if let (Some(cut), PaintKind::Image { fit, crop, .. }) = (swatch.cut(), &mut kind) {
                let now = cut.moved(step);
                if now == cut {
                    return true;
                }
                *crop = now.crop();
                *fit = now.fit(swatch.picture().unwrap_or((cut.whole.w, cut.whole.h)));
            }
            "Cropped"
        };
        if kind != swatch.paint.kind {
            self.repaint(&swatch, what, kind, Some("nudge paint"));
        }
        true
    }
}

/// Which way the colours of a gradient go somewhere on its line, on the
/// canvas or wherever `on` leads to. It is as long as one unit.
fn direction(ramp: &Ramp, along: f64, on: &impl Fn(Place) -> Place) -> Place {
    const STEP: f64 = 0.002;
    let (before, after) = (on(ramp.place(along - STEP)), on(ramp.place(along + STEP)));
    let (x, y) = (after.0 - before.0, after.1 - before.1);
    let far = x.hypot(y);
    if far > 1e-6 {
        (x / far, y / far)
    } else {
        (1.0, 0.0)
    }
}

/// Where the marks of colours are on the canvas: beside the line, so that both
/// can be seen. One that would be over another is farther out.
fn beside(ramp: &Ramp, places: &[f64], on: &impl Fn(Place) -> Place) -> Vec<Place> {
    let mut marks: Vec<Place> = Vec::with_capacity(places.len());
    for along in places {
        let at = on(ramp.place(*along));
        let (x, y) = direction(ramp, *along, on);
        let out = |far: f64| (at.0 + y * far, at.1 - x * far);
        let is_free = |place: &Place| {
            let is_near = |other: &Place| {
                (other.0 - place.0).abs().max((other.1 - place.1).abs()) < APART * 0.75
            };
            !marks.iter().any(is_near)
        };
        let steps = std::iter::successors(Some(BESIDE), |far| Some(far + APART));
        let found = steps.take(places.len()).map(out).find(is_free);
        marks.push(found.unwrap_or_else(|| out(BESIDE)));
    }
    marks
}

/// What the colours of a gradient come to.
const fn seen_stops(fill: &FillKind) -> Option<&Vec<GradientStop>> {
    match fill {
        FillKind::Linear { stops, .. }
        | FillKind::Radial { stops, .. }
        | FillKind::Angular { stops, .. } => Some(stops),
        _ => None,
    }
}

/// The colour a gradient has this far along, from 0 to 1. `None` for any other
/// paint.
#[must_use]
pub fn color_along(fill: &FillKind, along: f64) -> Option<Color> {
    seen_stops(fill).map(|stops| color_at(stops, along))
}

/// A gradient with one more colour, and which one that is. `fill` is what the
/// gradient comes to. The new one has the colour that is there already, so
/// nothing looks different yet.
#[must_use]
pub fn with_stop(paint: &PaintKind, fill: &FillKind, along: f64) -> Option<(PaintKind, usize)> {
    let mut kind = paint.clone();
    let seen = seen_stops(fill)?;
    let stops = stops_mut(&mut kind)?;
    let at = seen.iter().position(|stop| f64::from(stop.at) > along);
    let at = at.unwrap_or(stops.len());
    stops.insert(
        at,
        Stop {
            color: Bind::Is(color_at(seen, along)),
            at: Bind::Is(Real::fraction(along).unwrap_or(Real::ZERO)),
        },
    );
    Some((kind, at))
}

#[cfg(test)]
#[path = "coat_tests.rs"]
mod tests;
