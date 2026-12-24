//
//  Zoba
//  points.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Changing a path point by point.
//!
//! The pen puts points down one after the other, and the tool that selects
//! moves those that are there. Every point is a change of its own, so taking
//! one back leaves the others.

mod pulling;
mod shown;
mod sketch;

use std::sync::Arc;

use serde_json::{Value as Json, json};
use skia_safe::PathFillType;
use zoba_doc::{Draft, EditError, Node, Rect, Shape};
use zoba_draw::{Curve, Knot, Near, Place, Spot};
use zoba_file::{JsonMap, Path};
use zoba_view::{Affine, View};

pub(crate) use self::{pulling::Pulling, sketch::Sketch};
use crate::{
    drag::{Part, between, round},
    hand::Hand,
    tool::Tool,
};

/// How close the pointer has to be to a point or a handle, in points of the
/// canvas.
const REACH: f64 = 7.0;
/// The same for a line.
const CLOSE: f64 = 5.0;

/// What somebody is doing to the points of a path.
#[derive(Clone, Debug, Default)]
pub(crate) struct Points {
    /// The layer. The pen has none until it has put down two points.
    pub path: Option<Path>,
    /// Which points are selected.
    pub picked: Vec<Spot>,
    /// The end that the pen goes on from.
    pub from: Option<Spot>,
    /// The handle that will bend the line after that end, on the page. The
    /// path itself has no place for it before there is such a line.
    pub next: Option<Place>,
    /// A point the pen has put down that nothing is joined to yet, on the
    /// page.
    pub first: Option<Knot>,
    /// What the pointer is over.
    pub over: Option<Over>,
    /// Where the pen would put a point down, on the page.
    pub aim: Option<Place>,
}

/// What of a path is under the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Over {
    /// The point the pen put down first.
    First,
    Knot(Spot),
    /// A handle: the one before a point, or the one after it.
    Handle(Spot, bool),
    /// The line between two points.
    Piece(Near),
}

/// A path as it is now.
pub(crate) struct Sheet {
    pub part: Part,
    /// Its lines, in its own space.
    pub curve: Curve,
    /// Whether a place inside two of them is outside of it, as with a ring.
    pub is_odd: bool,
}

impl Points {
    /// The pen lets go of the line it was drawing.
    fn rest(&mut self) {
        self.from = None;
        self.next = None;
        self.first = None;
    }
}

impl Sheet {
    /// From its own space to the page's.
    pub fn way(&self) -> Affine {
        self.part.placed().way
    }

    /// Where a place of it is on the page.
    pub fn on_page(&self, (x, y): Place) -> Place {
        self.way().apply(x, y)
    }
}

/// Whether two lengths are as good as the same.
fn is_close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.003
}

/// Writes down how a path goes now. What didn't change stays where it is on
/// the page, although the box around it may be another.
pub(crate) fn settle(
    draft: &mut Draft,
    part: &Part,
    curve: &Curve,
    is_odd: bool,
) -> Result<(), EditError> {
    let Some(bounds) = curve.bounds() else {
        return Ok(());
    };
    let node = part.node();
    let own = curve.map(|(x, y)| (x - bounds.x, y - bounds.y));
    let mut keys = JsonMap::new();
    if !matches!(node.shape, Shape::Path { .. }) {
        // From now on it is whatever its points say.
        keys.insert("type".into(), json!("path"));
        if is_odd {
            keys.insert("rule".into(), json!("evenodd"));
        }
    }
    if matches!(node.shape, Shape::Path { view: Some(_), .. }) {
        keys.insert("box".into(), Json::Null);
    }
    keys.insert("d".into(), json!(own.svg()));
    draft.update(&part.path, &keys)?;
    let to = around(node, &bounds);
    let resizes = (
        !is_close(to.w, node.rect.w) || (to.w - node.rect.w).abs() > 1e-9,
        !is_close(to.h, node.rect.h) || (to.h - node.rect.h).abs() > 1e-9,
    );
    part.put(draft, &to, resizes)
}

/// The box around a part of a layer, in what the layer is in. It lies there
/// the way the layer does, but turns about its own middle.
pub(crate) fn around(node: &Node, part: &Rect) -> Rect {
    let (x, y) = part.center();
    let (x, y) = Affine::of(node).apply(x, y);
    Rect::new(
        x - part.w / 2.0,
        y - part.h / 2.0,
        round(part.w),
        round(part.h),
    )
}

impl Hand {
    /// Whether the points of a path are being changed one by one.
    #[must_use]
    pub fn is_in_points(&self) -> bool {
        self.points.as_ref().is_some_and(|own| own.path.is_some())
    }

    /// How many points are selected.
    #[must_use]
    pub fn picked_points(&self) -> usize {
        self.points.as_ref().map_or(0, |own| own.picked.len())
    }

    /// Starts to change the points of a path, or of a shape that can be one.
    /// Says whether it is such a layer.
    pub fn edit_points(&mut self, path: &Path) -> bool {
        self.stop_typing();
        self.cancel();
        if self.lines_of(path).is_none() {
            return false;
        }
        self.picked = vec![path.clone()];
        self.hovered = None;
        self.points = Some(Points {
            path: Some(path.clone()),
            ..Points::default()
        });
        true
    }

    /// Goes back to whole layers.
    pub fn stop_points(&mut self) {
        if self.points.take().is_some() && self.tool == Tool::Pen {
            self.tool = Tool::Move;
        }
    }

    /// The lines of a layer that has points, as a view shows it.
    fn lines_in(&mut self, view: &View, path: &Path) -> Option<Sheet> {
        let part = Part::new(view, self.page, path)?;
        let node = part.node();
        let is_path = match &node.shape {
            Shape::Path { .. } => true,
            // What is a part of a component can't become something else.
            Shape::Rect | Shape::Ellipse { .. } | Shape::Polygon { .. } => {
                path.as_id()?;
                false
            }
            _ => return None,
        };
        let outline = self.artist.silhouette(node)?;
        let as_written = match &node.shape {
            Shape::Path {
                data, view: None, ..
            } => Curve::read(data),
            _ => None,
        };
        // As it was written, as long as that is how big it is.
        let is_own_size = |own: &Curve| {
            own.bounds().is_some_and(|bounds| {
                is_close(bounds.x, 0.0)
                    && is_close(bounds.y, 0.0)
                    && is_close(bounds.w, node.rect.w)
                    && is_close(bounds.h, node.rect.h)
            })
        };
        let curve = as_written.filter(is_own_size);
        Some(Sheet {
            curve: curve.unwrap_or_else(|| Curve::from(&outline)),
            is_odd: !is_path && outline.fill_type() == PathFillType::EvenOdd,
            part,
        })
    }

    fn lines_of(&mut self, path: &Path) -> Option<Sheet> {
        let view = Arc::clone(self.view());
        self.lines_in(&view, path)
    }

    /// The path whose points are being changed, as it is shown now.
    fn lines(&mut self) -> Option<Sheet> {
        let path = self.points.as_ref()?.path.clone()?;
        self.lines_of(&path)
    }

    /// Lets go of points that aren't there any more, and stops when somebody
    /// selected something else.
    pub(crate) fn settle_points(&mut self) {
        let Some(path) = self.points.as_ref().and_then(|own| own.path.clone()) else {
            return;
        };
        let is_own = self.picked[..] == [path];
        let sheet = if is_own { self.lines() } else { None };
        let (Some(sheet), Some(points)) = (sheet, &mut self.points) else {
            self.points = (self.tool == Tool::Pen).then(Points::default);
            return;
        };
        let curve = &sheet.curve;
        points.picked.retain(|spot| curve.knot(*spot).is_some());
        let Some(from) = points.from.filter(|spot| !curve.is_end(*spot)) else {
            return;
        };
        // When its last point was taken back, the pen goes on from the one
        // before that, as smoothly as the line came there.
        points.from = None;
        points.next = None;
        if let Some(strand) = curve.strands.get(from.strand)
            && !strand.is_closed
            && from.knot >= strand.knots.len()
            && let Some(last) = strand.knots.last()
        {
            let way = sheet.way();
            let on_page = last.map(|(x, y)| way.apply(x, y));
            let spot = Spot::new(from.strand, strand.knots.len() - 1);
            points.from = Some(spot);
            points.picked = vec![spot];
            let pulled = on_page
                .before
                .map(|before| Knot::pulled(on_page.at, before));
            points.next = pulled.and_then(|own| own.before);
        }
    }

    /// What of the path is at a point of the canvas.
    fn over(&self, sheet: Option<&Sheet>, at: Place) -> Option<Over> {
        let points = self.points.as_ref()?;
        let camera = self.camera;
        let away = |place: Place| {
            let (x, y) = camera.canvas(place);
            (x - at.0).hypot(y - at.1)
        };
        if let Some(first) = &points.first
            && away(first.at) <= REACH
        {
            return Some(Over::First);
        }
        let sheet = sheet?;
        let mut best: Option<(f64, Over)> = None;
        let mut offer = |away: f64, over: Over| {
            if away <= REACH && best.is_none_or(|(least, _)| away < least) {
                best = Some((away, over));
            }
        };
        for (spot, knot) in sheet.curve.spots() {
            offer(away(sheet.on_page(knot.at)), Over::Knot(spot));
        }
        if self.tool != Tool::Pen {
            for (spot, is_after, place) in handles(&sheet.curve, &points.picked) {
                offer(away(sheet.on_page(place)), Over::Handle(spot, is_after));
            }
        }
        if let Some((_, over)) = best {
            return Some(over);
        }
        let (x, y) = camera.page(at);
        let place = sheet.way().back()?.apply(x, y);
        let scale = sheet.way().scale() * camera.zoom;
        let near = sheet.curve.nearest(place, CLOSE / scale.max(1e-9))?;
        Some(Over::Piece(near))
    }

    /// The pointer moves over a path without a button.
    pub(crate) fn point_points(&mut self, at: Place) {
        let sheet = self.lines();
        let over = self.over(sheet.as_ref(), at);
        let is_pen = self.tool == Tool::Pen;
        let (aim, marks) = if is_pen {
            let (aim, marks) = self.aim_pen(sheet.as_ref(), at);
            (Some(aim), marks)
        } else {
            (None, Vec::new())
        };
        // What it would catch on is only of interest where a point would go.
        self.shows.caught = if over.is_none() { marks } else { Vec::new() };
        if let Some(points) = &mut self.points {
            points.over = over;
            points.aim = aim;
        }
    }

    /// Gives up one thing at a time: the line the pen is drawing, and then
    /// the points.
    pub(crate) fn escape_points(&mut self) {
        let Some(points) = &mut self.points else {
            return;
        };
        if points.from.is_some() || points.first.is_some() {
            points.rest();
        } else {
            self.stop_points();
        }
    }

    pub(crate) fn select_points(&mut self) {
        let Some(sheet) = self.lines() else { return };
        if let Some(points) = &mut self.points {
            points.picked = sheet.curve.spots().map(|(spot, _)| spot).collect();
        }
    }

    /// Goes to the next point, or the one before.
    pub(crate) fn step_points(&mut self, by: isize) {
        let Some(sheet) = self.lines() else { return };
        let all: Vec<Spot> = sheet.curve.spots().map(|(spot, _)| spot).collect();
        let Some(points) = &mut self.points else {
            return;
        };
        let last = points.picked.last();
        let at = last.and_then(|last| all.iter().position(|own| own == last));
        if let Some(next) = crate::acts::onward(&all, at, by) {
            points.picked = vec![*next];
        }
    }

    /// Changes the selected points, or all of them when none is.
    fn change_points(
        &mut self,
        what: &str,
        change: impl Fn(&mut Curve, &[Spot]),
        kind: Option<&'static str>,
    ) -> bool {
        let Some(sheet) = self.lines() else {
            return false;
        };
        let picked = match &self.points {
            Some(points) if !points.picked.is_empty() => points.picked.clone(),
            _ => sheet.curve.spots().map(|(spot, _)| spot).collect(),
        };
        let mut curve = sheet.curve.clone();
        change(&mut curve, &picked);
        let what = what.replace("{}", &self.called(std::slice::from_ref(&sheet.part.path)));
        let write = |draft: &mut Draft| settle(draft, &sheet.part, &curve, sheet.is_odd);
        match kind {
            Some(kind) => self.change_again(kind, what, |draft, _| write(draft)),
            None => self.change(what, |draft, _| write(draft)),
        }
    }

    /// Moves the selected points with the arrow keys. Says whether there are
    /// any.
    pub(crate) fn nudge_points(&mut self, by: (f64, f64)) -> bool {
        if self.picked_points() == 0 {
            return false;
        }
        let Some(sheet) = self.lines() else {
            return false;
        };
        let back = sheet.way().back().unwrap_or_default();
        let (start, end) = (back.apply(0.0, 0.0), back.apply(by.0, by.1));
        let by = (end.0 - start.0, end.1 - start.1);
        self.change_points(
            "Moved points of {}",
            |curve, picked| shift(curve, picked, by),
            Some("points"),
        )
    }

    /// Takes the selected points out of the path. Says whether there are any.
    pub(crate) fn remove_points(&mut self) -> bool {
        let count = self.picked_points();
        if count == 0 {
            return false;
        }
        let Some(sheet) = self.lines() else {
            return false;
        };
        let picked = self
            .points
            .as_ref()
            .map_or_default(|own| own.picked.clone());
        let mut left = sheet.curve.clone();
        left.remove(&picked);
        if left.strands.is_empty() {
            // Without points there is nothing left of it.
            self.stop_points();
            self.act(crate::Act::Remove);
            return true;
        }
        let what = if count == 1 {
            "Removed a point of {}"
        } else {
            "Removed points of {}"
        };
        self.change_points(what, Curve::remove, None);
        if let Some(points) = &mut self.points {
            points.picked.clear();
            points.rest();
        }
        true
    }

    /// Makes the selected points round, or sharp.
    pub(crate) fn round_points(&mut self, is_round: bool) {
        let what = if is_round {
            "Rounded points of {}"
        } else {
            "Sharpened points of {}"
        };
        let change = |curve: &mut Curve, picked: &[Spot]| {
            for spot in picked {
                bend(curve, *spot, is_round);
            }
        };
        self.change_points(what, change, None);
    }

    /// Makes a sharp point round, and a round one sharp.
    fn switch_point(&mut self, spot: Spot) {
        let Some(sheet) = self.lines() else { return };
        let Some(knot) = sheet.curve.knot(spot) else {
            return;
        };
        let is_sharp = knot.before.is_none() && knot.after.is_none();
        if let Some(points) = &mut self.points {
            points.picked = vec![spot];
        }
        self.round_points(is_sharp);
    }
}

/// Makes a point round, or sharp.
fn bend(curve: &mut Curve, spot: Spot, is_round: bool) {
    if is_round {
        if let Some(strand) = curve.strands.get_mut(spot.strand) {
            strand.smooth(spot.knot);
        }
    } else if let Some(knot) = curve.knot_mut(spot) {
        (knot.before, knot.after) = (None, None);
    }
}

/// Moves some points, and their handles with them.
fn shift(curve: &mut Curve, picked: &[Spot], by: (f64, f64)) {
    for spot in picked {
        if let Some(knot) = curve.knot_mut(*spot) {
            *knot = knot.map(|(x, y)| (x + by.0, y + by.1));
        }
    }
}

/// The handles there are to take hold of: those of the selected points, and
/// those of their neighbours that bend the same lines.
fn handles(curve: &Curve, picked: &[Spot]) -> Vec<(Spot, bool, Place)> {
    let mut all: Vec<(Spot, bool, Place)> = Vec::new();
    let mut add = |spot: Spot, is_after: bool| {
        let handle = curve
            .knot(spot)
            .and_then(|knot| if is_after { knot.after } else { knot.before });
        if let Some(place) = handle
            && !all
                .iter()
                .any(|(own, after, _)| (*own, *after) == (spot, is_after))
        {
            all.push((spot, is_after, place));
        }
    };
    for spot in picked {
        let Some(strand) = curve.strands.get(spot.strand) else {
            continue;
        };
        add(*spot, false);
        add(*spot, true);
        let count = strand.knots.len();
        let beside = |knot: usize| Spot::new(spot.strand, knot % count);
        if spot.knot > 0 || strand.is_closed {
            add(beside(spot.knot + count - 1), true);
        }
        if spot.knot + 1 < count || strand.is_closed {
            add(beside(spot.knot + 1), false);
        }
    }
    all
}

#[cfg(test)]
#[path = "points_tests.rs"]
mod tests;
