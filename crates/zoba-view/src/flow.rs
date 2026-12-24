//
//  Zoba
//  flow.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Layouts made from where layers are, and places made from layouts.
//!
//! People put things next to each other first and want a layout for them
//! later. Which way layers follow each other, how far apart they are and how
//! far from the sides of their frame says what that layout is.

use serde_json::{Value as Json, json};
use zoba_doc::{At, Draft, EditError, Node, Rect, Shape, Sizing, Why};
use zoba_file::{Align, JsonMap, LayoutMode, Path};

use crate::{
    Axis, Views,
    arrange::{along, gap_between, lined_up, neat, union, usual_gap},
};

/// How far a box may be off and still count as being there.
const CLOSE: f64 = 2.0;

/// Boxes in the rows one sees them in, each from left to right. What is given
/// back are places in `boxes`.
#[must_use]
pub fn rows(boxes: &[Rect]) -> Vec<Vec<usize>> {
    let by = |one: &(f64, f64), other: &(f64, f64)| {
        one.0.total_cmp(&other.0).then(one.1.total_cmp(&other.1))
    };
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    order.sort_by(|one, other| {
        let spot = |at: usize| (boxes[at].y, boxes[at].x);
        by(&spot(*one), &spot(*other))
    });
    let mut rows: Vec<Vec<usize>> = Vec::new();
    for at in order {
        // Beside each other they share at least half of their height.
        let is_beside = |other: &usize| {
            let (one, other) = (&boxes[at], &boxes[*other]);
            let shared = one.bottom().min(other.bottom()) - one.y.max(other.y);
            shared >= one.h.min(other.h) / 2.0
        };
        match rows.last_mut().filter(|row| row.iter().all(is_beside)) {
            Some(row) => row.push(at),
            None => rows.push(vec![at]),
        }
    }
    for row in &mut rows {
        row.sort_by(|one, other| {
            let spot = |at: usize| (boxes[at].x, boxes[at].y);
            by(&spot(*one), &spot(*other))
        });
    }
    rows
}

/// Which way boxes follow each other.
fn way_of(boxes: &[Rect]) -> Axis {
    // How many of them start where the one before has ended.
    let follow = |axis: Axis| {
        let mut spans: Vec<(f64, f64)> = boxes.iter().map(|own| along(own, axis)).collect();
        spans.sort_by(|one, other| one.0.total_cmp(&other.0));
        let pairs = spans.windows(2);
        pairs
            .filter(|pair| pair[1].0 >= pair[0].0 + pair[0].1 - 1.0)
            .count()
    };
    let around = union(boxes.iter().copied());
    match follow(Axis::Across).cmp(&follow(Axis::Down)) {
        std::cmp::Ordering::Greater => Axis::Across,
        std::cmp::Ordering::Equal if around.w > around.h => Axis::Across,
        _ => Axis::Down,
    }
}

/// The space there usually is between boxes beside each other.
fn gap_in(rows: &[Vec<usize>], boxes: &[Rect]) -> f64 {
    let rows: Vec<Vec<Rect>> = rows
        .iter()
        .map(|row| row.iter().map(|at| boxes[*at]).collect())
        .collect();
    usual_gap(rows.iter().map(Vec::as_slice), Axis::Across)
}

/// How wide the columns are that rows of boxes share, when they do.
fn columns_of(rows: &[Vec<usize>], boxes: &[Rect]) -> Option<Vec<f64>> {
    let (last, others) = rows.split_last()?;
    let first = others.first()?;
    let count = first.len();
    let is_full = others.iter().all(|row| row.len() == count) && last.len() <= count;
    let is_lined_up = rows.iter().all(|row| {
        let cells = row.iter().zip(first);
        cells.into_iter().all(|(own, top)| {
            let off = boxes[*own].x - boxes[*top].x;
            off.abs() <= CLOSE
        })
    });
    if count < 2 || !is_full || !is_lined_up {
        return None;
    }
    let widest = |column: usize| {
        let cells = rows.iter().filter_map(|row| row.get(column));
        cells.map(|at| boxes[*at].w).fold(0.0, f64::max)
    };
    Some((0..count).map(widest).collect())
}

/// What a frame leaves before and after its layers, along one axis.
struct Margins {
    before: f64,
    after: f64,
    /// Whether the frame is as big as that makes it.
    hugs: bool,
    /// Where its layers are in the room there is.
    place: &'static str,
}

/// Reads the margins from where layers start and end in a frame. `lined_up`
/// is what they are lined up by, for the axis they don't follow each other
/// along.
fn margins((start, end): (f64, f64), size: f64, lined_up: Option<&'static str>) -> Margins {
    let (before, after) = (start.max(0.0), (size - end).max(0.0));
    let least = before.min(after);
    let off = (before - after).abs();
    let is_even = off <= CLOSE.max(least / 4.0);
    // A little in a lot of room is in the middle of it, and not in a frame
    // that is as big as what is in it.
    let is_roomy = before + after > end - start;
    let is_middle = off <= 1.0 && is_roomy;
    let own = |before, after, hugs, place| Margins {
        before,
        after,
        hugs,
        place,
    };
    if is_middle && lined_up.is_none_or(|place| place == "center") {
        return own(0.0, 0.0, false, "center");
    }
    if is_even && !is_roomy {
        return own(before, after, true, lined_up.unwrap_or("start"));
    }
    let nearest = if before <= after { "start" } else { "end" };
    match lined_up.unwrap_or(nearest) {
        "start" => own(before, least, false, "start"),
        "end" => own(least, after, false, "end"),
        place => own(before, after, false, place),
    }
}

/// The padding of a frame, when it has any.
fn padding(down: &Margins, across: &Margins) -> Option<Json> {
    let sides = [down.before, across.after, down.after, across.before];
    let is_none = sides.iter().all(|side| side.round() == 0.0);
    (!is_none).then(|| sides.iter().map(|side| neat(side.round())).collect())
}

/// The keys that clear some others.
fn without(names: &[&str]) -> JsonMap {
    let names = names.iter().map(|name| ((*name).to_owned(), Json::Null));
    names.collect()
}

/// What says where a layer is, when no layout does.
const PLACE: &[&str] = &["x", "y", "pin", "place"];

impl Views {
    /// Gives a frame the layout its layers seem to have already: a row, a
    /// column or a grid, with the gap and the padding there is. With `axis`
    /// it is a row or a column, whatever they look like.
    ///
    /// # Errors
    ///
    /// Says when it isn't a frame, or belongs to a component.
    pub fn lay_out(
        &self,
        draft: &mut Draft,
        path: &Path,
        axis: Option<Axis>,
    ) -> Result<(), EditError> {
        let found = self.look_up(draft, path)?;
        let frame = own_frame(draft, path, found.node())?;
        let word = |axis: Axis| match axis {
            Axis::Across => "row",
            Axis::Down => "column",
        };
        let mut keys = JsonMap::new();
        if frame.layout.mode != LayoutMode::Free {
            if let Some(axis) = axis {
                keys.insert("layout".into(), word(axis).into());
                draft.update(path, &keys)?;
            }
            return Ok(());
        }
        let mut inside: Vec<&Node> = frame.children.iter().collect();
        take_ground(draft, frame, &mut inside)?;
        let boxes: Vec<Rect> = inside.iter().map(|child| child.bounds()).collect();
        let lines = rows(&boxes);
        let columns = axis.is_none().then(|| columns_of(&lines, &boxes)).flatten();
        let axis = axis.unwrap_or_else(|| way_of(&boxes));
        let order: Vec<usize> = if columns.is_some() {
            lines.iter().flatten().copied().collect()
        } else {
            let mut order: Vec<usize> = (0..boxes.len()).collect();
            let start = |at: usize| along(&boxes[at], axis).0;
            order.sort_by(|one, other| start(*one).total_cmp(&start(*other)));
            order
        };
        let sorted: Vec<Rect> = order.iter().map(|at| boxes[*at]).collect();
        let around = union(boxes.iter().copied());
        let across_span = (around.x, around.right());
        let down_span = (around.y, around.bottom());
        let (mut across, down);
        if let Some(widths) = &columns {
            let rows: Vec<Rect> = lines
                .iter()
                .map(|line| union(line.iter().map(|at| boxes[*at])))
                .collect();
            let gaps = (
                gap_between(&rows, Axis::Down).round(),
                gap_in(&lines, &boxes).round(),
            );
            across = margins(across_span, frame.rect.w, Some("start"));
            down = margins(down_span, frame.rect.h, Some("start"));
            keys.insert("layout".into(), "grid".into());
            keys.insert("gap".into(), json!([neat(gaps.0), neat(gaps.1)]));
            let is_even = widths
                .iter()
                .all(|width| (width - widths[0]).abs() <= CLOSE);
            let widths = widths.iter().map(|width| neat(width.round()));
            let columns = if is_even && !across.hugs {
                json!(widths.len())
            } else {
                widths.collect()
            };
            keys.insert("columns".into(), columns);
        } else {
            // One by itself isn't lined up with anything but the frame.
            let own = (sorted.len() > 1).then(|| lined_up(&sorted, axis));
            let (main, other);
            if axis == Axis::Across {
                across = margins(across_span, frame.rect.w, None);
                down = margins(down_span, frame.rect.h, own);
                (main, other) = (&across, &down);
            } else {
                across = margins(across_span, frame.rect.w, own);
                down = margins(down_span, frame.rect.h, None);
                // What reaches from side to side keeps doing so, in a frame
                // that is as wide as it was.
                let room = frame.rect.w - across.before - across.after;
                let is_whole = |own: &&Node| own.w != Sizing::Hug && own.rect.w >= room - 0.5;
                across.hugs &= frame.w == Sizing::Hug || !inside.iter().any(is_whole);
                (main, other) = (&down, &across);
            }
            keys.insert("layout".into(), word(axis).into());
            let gap = gap_between(&sorted, axis).round();
            if gap > 0.0 {
                keys.insert("gap".into(), neat(gap));
            }
            for (key, place) in [("justify", main.place), ("align", other.place)] {
                if place != "start" {
                    keys.insert(key.into(), place.into());
                }
            }
        }
        if let Some(padding) = padding(&down, &across) {
            keys.insert("padding".into(), padding);
        }
        for (key, size, now, margins) in [
            ("w", frame.w, frame.rect.w, &across),
            ("h", frame.h, frame.rect.h, &down),
        ] {
            // An empty frame has nothing to be as big as.
            if margins.hugs && size != Sizing::Fill && !boxes.is_empty() {
                keys.insert(key.into(), "hug".into());
            } else if size == Sizing::Hug {
                keys.insert(key.into(), neat(now));
            }
        }
        draft.update(path, &keys)?;
        let inner = (
            frame.rect.w - across.before - across.after,
            frame.rect.h - down.before - down.after,
        );
        let is_in_order = order.is_sorted();
        for at in order {
            let child = inside[at];
            if !is_in_order {
                draft.move_to(&child.path, path, At::End)?;
            }
            let mut keys = without(PLACE);
            for (key, size, now, room, is_across, hugs) in [
                ("w", child.w, child.rect.w, inner.0, true, across.hugs),
                ("h", child.h, child.rect.h, inner.1, false, down.hugs),
            ] {
                let crosses = columns.is_none() && (axis == Axis::Down) == is_across;
                let is_whole = crosses && !hugs && (now - room).abs() <= 0.5;
                if is_whole && size != Sizing::Hug {
                    keys.insert(key.into(), "fill".into());
                } else if size == Sizing::Fill {
                    keys.insert(key.into(), neat(now));
                }
            }
            draft.update(&child.path, &keys)?;
        }
        Ok(())
    }

    /// Takes the layout of a frame away. Everything in it stays where it is.
    ///
    /// # Errors
    ///
    /// Says when it isn't a frame, or belongs to a component.
    pub fn lay_free(&self, draft: &mut Draft, path: &Path) -> Result<(), EditError> {
        let found = self.look_up(draft, path)?;
        let frame = own_frame(draft, path, found.node())?;
        let mode = frame.layout.mode;
        if mode == LayoutMode::Free {
            return Ok(());
        }
        let mut keys = without(&[
            "layout", "gap", "padding", "justify", "align", "wrap", "columns",
        ]);
        for (key, size, now) in [("w", frame.w, frame.rect.w), ("h", frame.h, frame.rect.h)] {
            if size == Sizing::Hug {
                keys.insert(key.into(), neat(now));
            }
        }
        draft.update(path, &keys)?;
        let stretches = frame.layout.align == Align::Stretch;
        for child in frame.children.iter().filter(|child| !child.free) {
            let mut keys = without(PLACE);
            keys.insert("span".into(), Json::Null);
            keys.insert("x".into(), neat(child.rect.x + child.origin.0));
            keys.insert("y".into(), neat(child.rect.y + child.origin.1));
            for (key, size, now, crosses) in [
                ("w", child.w, child.rect.w, mode != LayoutMode::Row),
                ("h", child.h, child.rect.h, mode != LayoutMode::Column),
            ] {
                let is_stretched = size == Sizing::Hug && stretches && crosses;
                if size == Sizing::Fill || is_stretched {
                    keys.insert(key.into(), neat(now));
                }
            }
            draft.update(&child.path, &keys)?;
        }
        Ok(())
    }

    /// Puts layers in rows and columns, as far apart as they usually are.
    ///
    /// # Errors
    ///
    /// As [`Self::shift`], and when there is only one of them.
    pub fn tidy(&self, draft: &mut Draft, paths: &[Path]) -> Result<(), EditError> {
        let found = self.look_up_all(draft, paths)?;
        if found.len() < 2 {
            return Err(EditError::new(
                Why::Value,
                "tidying up takes at least 2 layers",
            ));
        }
        let boxes: Vec<Rect> = found.iter().map(|found| found.boxes().1).collect();
        let around = union(boxes.iter().copied());
        let rows = rows(&boxes);
        let mut to: Vec<(f64, f64)> = boxes.iter().map(|own| (own.x, own.y)).collect();
        let is_column = rows.iter().all(|row| row.len() == 1);
        if rows.len() == 1 || is_column {
            let axis = if is_column { Axis::Down } else { Axis::Across };
            let order: Vec<usize> = rows.into_iter().flatten().collect();
            let sorted: Vec<Rect> = order.iter().map(|at| boxes[*at]).collect();
            let gap = gap_between(&sorted, axis).round();
            let share = match lined_up(&sorted, axis) {
                "center" => 0.5,
                "end" => 1.0,
                _ => 0.0,
            };
            let mut at = along(&around, axis).0;
            for index in order {
                let own = &boxes[index];
                let (from, room) = along(&around, axis.other());
                let beside = from + (room - along(own, axis.other()).1) * share;
                to[index] = match axis {
                    Axis::Across => (at, beside),
                    Axis::Down => (beside, at),
                };
                at += along(own, axis).1 + gap;
            }
        } else {
            let bands: Vec<Rect> = rows
                .iter()
                .map(|row| union(row.iter().map(|at| boxes[*at])))
                .collect();
            let gaps = (
                gap_in(&rows, &boxes).round(),
                gap_between(&bands, Axis::Down).round(),
            );
            let mut y = around.y;
            for (row, band) in rows.iter().zip(&bands) {
                let mut x = around.x;
                for (column, at) in row.iter().enumerate() {
                    to[*at] = (x, y);
                    let cells = rows.iter().filter_map(|row| row.get(column));
                    let widest = cells.map(|at| boxes[*at].w).fold(0.0, f64::max);
                    x += widest + gaps.0;
                }
                y += band.h + gaps.1;
            }
        }
        for ((found, own), (x, y)) in found.iter().zip(&boxes).zip(to) {
            found.push(draft, (x - own.x, y - own.y))?;
        }
        Ok(())
    }
}

/// The frame somebody wants to change the layout of.
fn own_frame<'a>(
    draft: &Draft,
    path: &Path,
    node: Option<&'a Node>,
) -> Result<&'a Node, EditError> {
    let is_own = path.as_id().is_some();
    let frame = node.filter(|node| matches!(node.shape, Shape::Frame));
    match frame {
        Some(frame) if is_own && frame.of.is_none() => Ok(frame),
        Some(_) => Err(EditError::new(
            Why::Place,
            format!(
                "{} belongs to a component. Change the component, or detach this use of it",
                draft.called(path)
            ),
        )),
        None => Err(EditError::new(
            Why::Place,
            format!(
                "{} isn't a frame, so it can't have a layout",
                draft.called(path)
            ),
        )),
    }
}

/// Something that lies under everything else in a frame and is as big as the
/// frame isn't one of the layers that follow each other. A plain rectangle
/// becomes the frame's own fill, and anything else stays where it is.
fn take_ground(draft: &mut Draft, frame: &Node, inside: &mut Vec<&Node>) -> Result<(), EditError> {
    let own = Rect::new(0.0, 0.0, frame.rect.w, frame.rect.h);
    let is_ground =
        |first: &Node| first.bounds().grown(1.0).union(&own) == first.bounds().grown(1.0);
    let Some(first) = inside.first().copied().filter(|first| is_ground(first)) else {
        return Ok(());
    };
    if inside.len() < 2 {
        return Ok(());
    }
    inside.remove(0);
    let is_plain = matches!(first.shape, Shape::Rect)
        && first.rotate == 0.0
        && first.opacity >= 1.0
        && !first.mask
        && own.grown(1.0).union(&first.bounds()) == own.grown(1.0)
        && frame.fills.is_empty()
        && frame.borders.is_empty();
    let layer = first.path.as_id().and_then(|id| draft.doc().layer(id));
    let Some(layer) = layer.filter(|_| is_plain).map(|layer| layer.to_json()) else {
        let keys = JsonMap::from_iter([("place".to_owned(), json!("free"))]);
        return draft.update(&first.path, &keys);
    };
    let names = ["fill", "stroke", "radius", "effects"];
    let keys = names
        .iter()
        .filter_map(|name| Some(((*name).to_owned(), layer.get(*name)?.clone())));
    let keys: JsonMap = keys.collect();
    draft.update(&frame.path, &keys)?;
    draft.remove(&first.path, zoba_doc::Users::Refuse)
}

#[cfg(test)]
#[path = "flow_tests.rs"]
mod tests;
