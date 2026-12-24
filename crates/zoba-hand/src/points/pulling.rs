//
//  Zoba
//  pulling.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Points, handles and lines that follow the pointer, and the pen.
//!
//! ⌥ moves one handle without the other, ⌘ bends a line or pulls handles out
//! of a point, ⇧ keeps to eighths of a turn, and ⌃ keeps points from catching
//! on anything.

use serde_json::{Value as Json, json};
use zoba_doc::{Draft, EditError, Rect, Why};
use zoba_draw::{Bond, Curve, Knot, Place, Spot, Strand};
use zoba_file::Path;
use zoba_view::Affine;

use super::{Over, Points, Sheet, between, settle, shift};
use crate::{
    drag::{CATCH, Drag, around, neat, round},
    event::Press,
    hand::{Base, Hand, STILL},
    landing::{Cargo, Landing},
    snap::{Caught, Spots, snap},
    tool::{Shape, Tool},
};

/// What follows the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pull {
    /// The selected points. This one is what somebody has hold of.
    Knots(Spot),
    /// One handle, and how the other one goes with it.
    Handle(Spot, bool, Bond),
    /// Both handles of a point, away from each other.
    Out(Spot),
    /// Only the handle before a point, where a line was joined to it.
    In(Spot),
    /// The line after a point, held so far along it.
    Piece(Spot, f64),
    /// The handles of the point the pen has put down first.
    First,
    /// The handle that bends the line the pen draws next.
    Next,
}

/// What a click without moving does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Click {
    Nothing,
    /// Only this point is selected.
    Pick(Spot),
    /// It isn't selected any more.
    Drop(Spot),
    /// It becomes round, or sharp.
    Switch(Spot),
}

/// Where the lines are written down.
enum Target {
    /// Nowhere yet.
    Nothing,
    /// In a layer that is there.
    Layer(Sheet),
    /// In a new one.
    New(Landing),
}

/// Points that are being moved, or put down.
pub(crate) struct Pulling {
    base: Base,
    target: Target,
    /// The lines at the start, with the point that is new.
    curve: Curve,
    /// The lines that are shown, once there are other ones.
    now: Option<Curve>,
    pull: Pull,
    click: Click,
    /// Where the button went down on the canvas.
    down: Place,
    is_moved: bool,
    what: &'static str,
    /// How everything was before.
    before: (Points, Vec<Path>),
}

impl Pulling {
    fn way(&self) -> Affine {
        match &self.target {
            Target::Nothing => Affine::HERE,
            Target::Layer(sheet) => sheet.way(),
            Target::New(landing) => landing.way,
        }
    }

    pub fn moved(&mut self, hand: &mut Hand, to: Place) {
        let far = (to.0 - self.down.0).hypot(to.1 - self.down.1);
        self.is_moved |= far >= STILL;
        if !self.is_moved {
            return;
        }
        let way = self.way();
        let back = way.back().unwrap_or_default();
        let own = |(x, y): Place| back.apply(x, y);
        let on_page = |(x, y): Place| way.apply(x, y);
        let pointer = hand.camera.page(to);
        let from = hand.camera.page(self.down);
        // What is held stays as far from the pointer as it was.
        let held = |place: Place| {
            let place = on_page(place);
            (
                place,
                (place.0 + pointer.0 - from.0, place.1 + pointer.1 - from.1),
            )
        };
        let keys = hand.keys;
        let mut curve = self.curve.clone();
        match self.pull {
            Pull::Knots(spot) => {
                let Some(knot) = curve.knot(spot) else { return };
                let (start, mut aim) = held(knot.at);
                if keys.shift {
                    if (aim.0 - start.0).abs() < (aim.1 - start.1).abs() {
                        aim.0 = start.0;
                    } else {
                        aim.1 = start.1;
                    }
                }
                let picked = hand
                    .points
                    .as_ref()
                    .map_or_default(|own| own.picked.clone());
                let others = curve.spots().filter(|(spot, _)| !picked.contains(spot));
                let others = others.map(|(_, knot)| on_page(knot.at)).collect();
                let (aim, marks) = self.aimed(hand, aim, others, keys.shift);
                hand.shows.caught = marks;
                let (start, end) = (own(start), own(aim));
                shift(&mut curve, &picked, (end.0 - start.0, end.1 - start.1));
            }
            Pull::Handle(spot, is_after, bond) => {
                let Some(knot) = curve.knot_mut(spot) else {
                    return;
                };
                let handle = if is_after { knot.after } else { knot.before };
                let (_, mut aim) = held(handle.unwrap_or(knot.at));
                if keys.shift {
                    aim = eighth(on_page(knot.at), aim);
                }
                let bond = if keys.alt { Bond::Loose } else { bond };
                knot.pull(is_after, own(aim), bond);
            }
            Pull::Out(spot) | Pull::In(spot) => {
                let Some(knot) = curve.knot_mut(spot) else {
                    return;
                };
                let at = on_page(knot.at);
                let aim = if keys.shift {
                    eighth(at, pointer)
                } else {
                    pointer
                };
                let pulled = Knot::pulled(knot.at, own(aim));
                if self.pull == Pull::Out(spot) {
                    knot.after = pulled.after;
                }
                if !keys.alt || self.pull == Pull::In(spot) {
                    knot.before = pulled.before;
                }
            }
            Pull::Piece(spot, along) => {
                let Some(strand) = curve.strands.get_mut(spot.strand) else {
                    return;
                };
                let Some(piece) = strand.piece(spot.knot) else {
                    return;
                };
                let bent = piece.bent(along, own(pointer));
                strand.bend(spot.knot, bent.handles);
            }
            Pull::First => {
                let Some(first) = hand.points.as_mut().and_then(|own| own.first.as_mut()) else {
                    return;
                };
                let aim = if keys.shift {
                    eighth(first.at, pointer)
                } else {
                    pointer
                };
                *first = Knot::pulled(first.at, aim);
                return;
            }
            Pull::Next => {
                let sheet = hand.lines();
                let start = hand.pen_start(sheet.as_ref());
                if let (Some(start), Some(points)) = (start, &mut hand.points) {
                    let aim = if keys.shift {
                        eighth(start.at, pointer)
                    } else {
                        pointer
                    };
                    points.next = Some(aim);
                }
                return;
            }
        }
        self.show(hand, curve);
    }

    /// Where a point goes, once it has caught on what is around it.
    fn aimed(
        &self,
        hand: &Hand,
        aim: Place,
        others: Vec<Place>,
        is_straight: bool,
    ) -> (Place, Vec<Caught>) {
        let catches = !is_straight;
        let sheet = match &self.target {
            Target::Layer(sheet) => Some(sheet),
            Target::New(_) | Target::Nothing => None,
        };
        hand.aim_point(sheet, aim, others, catches)
    }

    /// Shows the design with these lines.
    fn show(&mut self, hand: &mut Hand, curve: Curve) {
        let made = hand.attempt(&self.base, |draft, _| self.write(draft, &curve));
        if let Ok(path) = made {
            hand.picked = vec![path.clone()];
            if let Some(points) = &mut hand.points {
                points.path = Some(path);
            }
            self.now = Some(curve);
        }
    }

    fn write(&self, draft: &mut Draft, curve: &Curve) -> Result<Path, EditError> {
        match &self.target {
            Target::Layer(sheet) => {
                settle(draft, &sheet.part, curve, sheet.is_odd)?;
                Ok(sheet.part.path.clone())
            }
            Target::New(landing) => insert(draft, landing, curve, &Shape::Line.layer()),
            Target::Nothing => Err(EditError::new(Why::NotFound, "nothing is drawn yet")),
        }
    }

    pub fn end(self, hand: &mut Hand) {
        if let Some(now) = &self.now {
            let what = match &self.target {
                Target::Layer(sheet) => {
                    let called = hand.called(std::slice::from_ref(&sheet.part.path));
                    self.what.replace("{}", &called)
                }
                Target::New(_) | Target::Nothing => "Drew a line".to_owned(),
            };
            hand.keep(what, None);
            if let Pull::Out(spot) = self.pull
                && let Some(points) = &mut hand.points
                && points.from == Some(spot)
            {
                // The line has no place yet for what bends its next piece.
                let way = self.way();
                let after = now.knot(spot).and_then(|knot| knot.after);
                points.next = after.map(|(x, y)| way.apply(x, y));
            }
            return;
        }
        if self.is_moved {
            return;
        }
        match self.click {
            Click::Nothing => {}
            Click::Pick(spot) => {
                if let Some(points) = &mut hand.points {
                    points.picked = vec![spot];
                }
            }
            Click::Drop(spot) => {
                if let Some(points) = &mut hand.points {
                    points.picked.retain(|own| *own != spot);
                }
            }
            Click::Switch(spot) => hand.switch_point(spot),
        }
    }

    pub fn undone(self, hand: &mut Hand) {
        (hand.points, hand.picked) = (Some(self.before.0), self.before.1);
    }
}

/// Makes a new layer of some lines. They are in the space of what it goes
/// into.
pub(super) fn insert(
    draft: &mut Draft,
    landing: &Landing,
    curve: &Curve,
    look: &zoba_file::JsonMap,
) -> Result<Path, EditError> {
    let bounds = curve.bounds().unwrap_or_default();
    let own = curve.map(|(x, y)| (x - bounds.x, y - bounds.y));
    let mut layer = look.clone();
    layer.shift_remove("name");
    layer.insert("d".into(), json!(own.svg()));
    layer.insert("w".into(), neat(bounds.w));
    layer.insert("h".into(), neat(bounds.h));
    if !landing.flows {
        layer.insert("x".into(), neat(bounds.x));
        layer.insert("y".into(), neat(bounds.y));
    }
    let id = draft.insert_json(&landing.into, landing.at, &Json::Object(layer))?;
    Ok(id.into())
}

/// The place this far from another in the closest eighth of a turn.
fn eighth(from: Place, to: Place) -> Place {
    let step = std::f64::consts::FRAC_PI_4;
    let (x, y) = (to.0 - from.0, to.1 - from.1);
    let turn = (y.atan2(x) / step).round() * step;
    let far = x.hypot(y);
    (
        round(from.0 + far * turn.cos()),
        round(from.1 + far * turn.sin()),
    )
}

impl Hand {
    /// Where a point that is put down or moved goes: where it catches on
    /// something, or else on a whole unit.
    fn aim_point(
        &self,
        sheet: Option<&Sheet>,
        aim: Place,
        others: Vec<Place>,
        catches: bool,
    ) -> (Place, Vec<Caught>) {
        let keys = self.keys;
        if keys.control {
            return (aim, Vec::new());
        }
        let view = self.view();
        // Whole units count from the corner of what it is in.
        let (outside, into, own) = if let Some(Sheet { part, .. }) = sheet {
            (part.outside, part.parent.clone(), Some(&part.path))
        } else {
            let landing = Landing::at(view, self.page, aim, &Cargo::default());
            (landing.way, landing.into, None)
        };
        let into = Some(into).filter(|into| into.as_id() != Some(self.page));
        let mut by = (0.0, 0.0);
        let mut is_caught = (false, false);
        let mut marks = Vec::new();
        if catches {
            let mut around = around(self, view, into.as_ref(), |path| Some(path) == own);
            let others = others.into_iter().map(|(x, y)| Rect::new(x, y, 0.0, 0.0));
            around.boxes.extend(others);
            let spot = Rect::new(aim.0, aim.1, 0.0, 0.0);
            let snapped = snap(&spot, &Spots::START, &around, CATCH / self.camera.zoom);
            (by, is_caught, marks) = (snapped.by, snapped.is_caught, snapped.marks);
        }
        let (x, y) = (aim.0 + by.0, aim.1 + by.1);
        let back = outside.back().unwrap_or_default();
        let (x, y) = back.apply(x, y);
        let whole = |at: f64, is_caught: bool| if is_caught { at } else { at.round() };
        let (x, y) = (whole(x, is_caught.0), whole(y, is_caught.1));
        (outside.apply(x, y), marks)
    }

    /// Where the pen would put a point down.
    pub(super) fn aim_pen(&self, sheet: Option<&Sheet>, at: Place) -> (Place, Vec<Caught>) {
        let aim = self.camera.page(at);
        let last = self.pen_start(sheet).map(|knot| knot.at);
        if self.keys.shift
            && let Some(last) = last
        {
            return (eighth(last, aim), Vec::new());
        }
        let knots = sheet.into_iter().flat_map(|sheet| {
            let knots = sheet.curve.spots();
            knots.map(|(_, knot)| sheet.on_page(knot.at))
        });
        let first = self.points.as_ref().and_then(|own| own.first);
        let others = knots.chain(first.map(|first| first.at)).collect();
        self.aim_point(sheet, aim, others, true)
    }

    /// The point the pen goes on from, on the page.
    pub(super) fn pen_start(&self, sheet: Option<&Sheet>) -> Option<Knot> {
        let points = self.points.as_ref()?;
        if points.first.is_some() {
            return points.first;
        }
        let (sheet, from) = (sheet?, points.from?);
        Some(Knot {
            at: sheet.on_page(sheet.curve.knot(from)?.at),
            before: None,
            after: points.next,
        })
    }

    /// A button goes down with the pen, or on a path whose points are being
    /// changed.
    pub(crate) fn press_points(&mut self, press: Press) {
        if self.tool == Tool::Pen {
            self.press_pen(press);
            return;
        }
        let Some(sheet) = self.lines() else { return };
        let over = self.over(Some(&sheet), press.at);
        let keys = press.keys;
        let Some(points) = &mut self.points else {
            return;
        };
        let is_again = press.clicks > 1;
        let (pull, click, what) = match over {
            None | Some(Over::First) => {
                if is_again {
                    self.stop_points();
                    return;
                }
                if !keys.shift {
                    points.picked.clear();
                }
                let before = points.picked.clone();
                let from = self.camera.page(press.at);
                self.drag = Some(Drag::Rope { from, before });
                return;
            }
            Some(Over::Knot(spot)) if is_again => {
                self.switch_point(spot);
                return;
            }
            Some(Over::Knot(spot)) if keys.command => {
                points.picked = vec![spot];
                (Pull::Out(spot), Click::Switch(spot), "Bent {}")
            }
            Some(Over::Knot(spot)) => {
                let is_picked = points.picked.contains(&spot);
                let click = match (keys.shift, is_picked) {
                    (true, true) => Click::Drop(spot),
                    (true, false) => {
                        points.picked.push(spot);
                        Click::Nothing
                    }
                    (false, true) => Click::Pick(spot),
                    (false, false) => {
                        points.picked = vec![spot];
                        Click::Nothing
                    }
                };
                (Pull::Knots(spot), click, "Moved a point of {}")
            }
            Some(Over::Handle(spot, is_after)) => {
                let bond = sheet.curve.knot(spot).map_or(Bond::Loose, Knot::bond);
                (
                    Pull::Handle(spot, is_after, bond),
                    Click::Pick(spot),
                    "Bent {}",
                )
            }
            Some(Over::Piece(near)) if keys.command => (
                Pull::Piece(near.spot, near.along),
                Click::Pick(near.spot),
                "Bent {}",
            ),
            Some(Over::Piece(near)) => {
                let count = sheet.curve.strands[near.spot.strand].knots.len();
                let next = Spot::new(near.spot.strand, (near.spot.knot + 1) % count);
                if !keys.shift && !points.picked.contains(&near.spot) {
                    points.picked.clear();
                }
                for spot in [near.spot, next] {
                    if !points.picked.contains(&spot) {
                        points.picked.push(spot);
                    }
                }
                let held = if near.along < 0.5 { near.spot } else { next };
                // A click leaves both selected.
                (Pull::Knots(held), Click::Nothing, "Moved a line of {}")
            }
        };
        let curve = sheet.curve.clone();
        self.pull(press.at, Target::Layer(sheet), curve, pull, click, what);
    }

    fn pull(
        &mut self,
        down: Place,
        target: Target,
        curve: Curve,
        pull: Pull,
        click: Click,
        what: &'static str,
    ) {
        let before = (self.points.clone().unwrap_or_default(), self.picked.clone());
        self.drag = Some(Drag::Pull(Box::new(Pulling {
            base: self.base(),
            target,
            curve,
            now: None,
            pull,
            click,
            down,
            is_moved: false,
            what,
            before,
        })));
    }

    /// A button goes down with the pen.
    fn press_pen(&mut self, press: Press) {
        self.points.get_or_insert_default();
        self.go_on(press.at);
        let sheet = self.lines();
        let over = self.over(sheet.as_ref(), press.at);
        let (aim, _) = self.aim_pen(sheet.as_ref(), press.at);
        let before = (self.points.clone().unwrap_or_default(), self.picked.clone());
        let start = self.points.as_ref();
        let (from, first) = start.map_or((None, None), |own| (own.from, own.first));
        let is_drawing = from.is_some() || first.is_some();
        match (over, sheet) {
            // On the point it goes on from, the line ends.
            (Some(Over::First), _) => self.escape_points(),
            (Some(Over::Knot(spot)), _) if from == Some(spot) => self.escape_points(),
            (Some(Over::Knot(spot)), Some(sheet)) if press.keys.alt && !is_drawing => {
                if let Some(points) = &mut self.points {
                    points.picked = vec![spot];
                }
                drop(sheet);
                self.remove_points();
            }
            (Some(Over::Knot(spot)), Some(sheet)) if sheet.curve.is_end(spot) => {
                self.press_end(press.at, sheet, spot, before);
            }
            (Some(Over::Knot(spot)), Some(sheet)) if !is_drawing => {
                if let Some(points) = &mut self.points {
                    points.picked = vec![spot];
                }
                let curve = sheet.curve.clone();
                self.pull(
                    press.at,
                    Target::Layer(sheet),
                    curve,
                    Pull::Knots(spot),
                    Click::Pick(spot),
                    "Moved a point of {}",
                );
            }
            (Some(Over::Piece(near)), Some(sheet)) if !is_drawing => {
                let mut curve = sheet.curve.clone();
                let strand = &mut curve.strands[near.spot.strand];
                let Some(knot) = strand.cut(near.spot.knot, near.along) else {
                    return;
                };
                let spot = Spot::new(near.spot.strand, knot);
                self.put_knot(press.at, Target::Layer(sheet), curve, spot, before);
                if let Some(Drag::Pull(own)) = &mut self.drag {
                    // It can be moved right away, and stays on the line
                    // otherwise.
                    own.pull = Pull::Knots(spot);
                }
            }
            (_, sheet) => self.press_free(press.at, aim, sheet, before),
        }
    }

    /// The pen takes up a line that is selected where it is pressed on one of
    /// its ends.
    fn go_on(&mut self, at: Place) {
        let is_new = self
            .points
            .as_ref()
            .is_some_and(|own| own.path.is_none() && own.first.is_none());
        let [only] = &self.picked[..] else { return };
        let only = only.clone();
        if !is_new {
            return;
        }
        let Some(sheet) = self.lines_of(&only) else {
            return;
        };
        if let Some(Over::Knot(spot)) = self.over(Some(&sheet), at)
            && sheet.curve.is_end(spot)
        {
            self.points = Some(Points {
                path: Some(only),
                ..Points::default()
            });
        }
    }

    /// The pen is pressed on the end of a line.
    fn press_end(&mut self, at: Place, sheet: Sheet, spot: Spot, before: (Points, Vec<Path>)) {
        let Some(points) = &mut self.points else {
            return;
        };
        let mut curve = sheet.curve.clone();
        let back = sheet.way().back().unwrap_or_default();
        let own = |(x, y): Place| back.apply(x, y);
        let joined = if let Some(first) = points.first.take() {
            // What was put down first is where the line comes from.
            Some(lead(&mut curve, spot, first.map(own)))
        } else if let Some(from) = points.from {
            close(&mut curve, from, points.next.map(own), spot)
        } else {
            points.from = Some(spot);
            points.next = None;
            points.picked = vec![spot];
            self.pull(
                at,
                Target::Nothing,
                Curve::default(),
                Pull::Next,
                Click::Nothing,
                "",
            );
            return;
        };
        let Some(spot) = joined else { return };
        points.rest();
        self.put_knot(at, Target::Layer(sheet), curve, spot, before);
        if let Some(Drag::Pull(own)) = &mut self.drag {
            own.pull = Pull::In(spot);
            own.what = "Joined lines of {}";
        }
    }

    /// The pen is pressed where nothing is.
    fn press_free(
        &mut self,
        at: Place,
        aim: Place,
        sheet: Option<Sheet>,
        before: (Points, Vec<Path>),
    ) {
        let Some(points) = &mut self.points else {
            return;
        };
        let new = Knot::new(aim);
        let from = points.from;
        let Some(first) = points.first.take() else {
            if let (Some(from), Some(sheet)) = (from, sheet) {
                let back = sheet.way().back().unwrap_or_default();
                let mut curve = sheet.curve.clone();
                let own = |(x, y): Place| back.apply(x, y);
                let spot = extend(&mut curve, from, points.next.map(own), new.map(own));
                points.from = Some(spot);
                points.next = None;
                self.put_knot(at, Target::Layer(sheet), curve, spot, before);
                return;
            }
            // Nothing is drawn before there is a second one.
            points.first = Some(new);
            points.picked.clear();
            if points.path.is_none() {
                self.picked.clear();
            }
            self.pull(
                at,
                Target::Nothing,
                Curve::default(),
                Pull::First,
                Click::Nothing,
                "",
            );
            return;
        };
        let (target, mut curve, way) = if let Some(sheet) = sheet {
            let (curve, way) = (sheet.curve.clone(), sheet.way());
            (Target::Layer(sheet), curve, way)
        } else {
            // It goes where it was started.
            let landing = Landing::at(self.view(), self.page, first.at, &Cargo::default());
            let way = landing.way;
            (Target::New(landing), Curve::default(), way)
        };
        let back = way.back().unwrap_or_default();
        let knots = [first, new].map(|knot| knot.map(|(x, y)| back.apply(x, y)));
        curve.strands.push(Strand {
            knots: knots.to_vec(),
            is_closed: false,
        });
        let spot = Spot::new(curve.strands.len() - 1, 1);
        if let Some(points) = &mut self.points {
            points.from = Some(spot);
        }
        self.put_knot(at, target, curve, spot, before);
    }

    /// Shows lines with a point that is new, whose handles can still be
    /// pulled out.
    fn put_knot(
        &mut self,
        at: Place,
        target: Target,
        curve: Curve,
        spot: Spot,
        before: (Points, Vec<Path>),
    ) {
        if let Some(points) = &mut self.points {
            points.picked = vec![spot];
        }
        self.pull(
            at,
            target,
            curve,
            Pull::Out(spot),
            Click::Nothing,
            "Added a point to {}",
        );
        if let Some(Drag::Pull(mut own)) = self.drag.take() {
            own.before = before;
            let curve = own.curve.clone();
            own.show(self, curve);
            self.drag = Some(Drag::Pull(own));
        }
    }

    /// Selects the points in a box.
    pub(crate) fn rope_points(&mut self, from: Place, before: &[Spot], to: Place) {
        let Some(sheet) = self.lines() else { return };
        let area = between(from, self.camera.page(to));
        let inside = sheet.curve.spots().filter(|(_, knot)| {
            let (x, y) = sheet.on_page(knot.at);
            area.holds(x, y)
        });
        let mut picked = before.to_vec();
        for (spot, _) in inside {
            if !picked.contains(&spot) {
                picked.push(spot);
            }
        }
        if let Some(points) = &mut self.points {
            points.picked = picked;
        }
        self.shows.select = Some(area);
    }
}

/// Puts one more point after the end of a line. `bends` is what bends the
/// line between the two at that end. Gives back which point it is.
fn extend(curve: &mut Curve, from: Spot, bends: Option<Place>, knot: Knot) -> Spot {
    let Some(strand) = curve.strands.get_mut(from.strand) else {
        return from;
    };
    if from.knot == 0 {
        strand.turn_round();
    }
    if let Some(last) = strand.knots.last_mut() {
        last.after = bends;
    }
    strand.knots.push(knot);
    Spot::new(from.strand, strand.knots.len() - 1)
}

/// Puts a point before the end of a line, so that it comes from there. Gives
/// back where that end is now.
fn lead(curve: &mut Curve, end: Spot, first: Knot) -> Spot {
    if let Some(strand) = curve.strands.get_mut(end.strand) {
        if end.knot != 0 {
            strand.turn_round();
        }
        strand.knots.insert(0, first);
    }
    Spot::new(end.strand, 1)
}

/// Draws a line from one end to another. Gives back where the second one is
/// now, with the new line before it.
fn close(curve: &mut Curve, from: Spot, bends: Option<Place>, to: Spot) -> Option<Spot> {
    let strand = curve.strands.get_mut(from.strand)?;
    let (mut from, mut to) = (from, to);
    if from.knot == 0 {
        strand.turn_round();
        let last = strand.knots.len() - 1;
        if to.strand == from.strand {
            to.knot = last - to.knot;
        }
        from.knot = last;
    }
    strand.knots[from.knot].after = bends;
    let is_round = from.strand == to.strand;
    let to = curve.join(from, to)?;
    if is_round && let Some(knot) = curve.knot_mut(to) {
        // It comes back as smoothly as it left.
        let pulled = knot.after.map(|after| Knot::pulled(knot.at, after));
        knot.before = pulled.and_then(|own| own.before);
    }
    Some(to)
}
