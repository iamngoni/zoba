//
//  Zoba
//  arrange.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Changes that depend on where layers ended up: wrapping them in a frame,
//! taking one away, lining them up and spacing them out.

use std::sync::Arc;

use serde_json::{Value as Json, json};
use zoba_doc::{At, Draft, EditError, Node, Rect, Shape, Sizing, Why};
use zoba_file::{Id, JsonMap, Key, LayoutMode, Path, Pin, PinX, PinY, Value};

use crate::{Affine, Laid, Views};

/// Across or down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// From left to right.
    Across,
    /// From top to bottom.
    Down,
}

/// Where along an axis layers are lined up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineUp {
    /// Their left or top sides.
    Start,
    /// Their middles.
    Middle,
    /// Their right or bottom sides.
    End,
}

impl Axis {
    /// The other one.
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::Across => Self::Down,
            Self::Down => Self::Across,
        }
    }
}

/// A layer, as it was laid out.
pub(crate) struct Found {
    path: Path,
    id: Id,
    laid: Arc<Laid>,
    /// From the space it is placed in to the page's.
    outside: Affine,
    /// Whether the layout of what it is in decides where it goes.
    flows: bool,
    /// How big what it is in is. `None` on a page, which has no end.
    room: Option<(f64, f64)>,
}

impl Found {
    pub(crate) fn node(&self) -> Option<&Node> {
        self.laid.find(&self.path).map(|placed| placed.node)
    }

    /// What it is in, unless that is the page itself.
    pub(crate) fn parent(&self) -> Option<&Node> {
        self.laid.find(&self.path).and_then(|placed| placed.parent)
    }

    /// The box around it where it is placed, and on the page.
    pub(crate) fn boxes(&self) -> (Rect, Rect) {
        self.laid.find(&self.path).map_or_default(|placed| {
            let around = Affine::of(placed.node).around(&placed.own());
            (around, placed.bounds())
        })
    }

    /// Moves it, in the space it is placed in.
    fn shift(&self, draft: &mut Draft, by: (f64, f64)) -> Result<(), EditError> {
        if self.flows {
            return Err(EditError::new(
                Why::Place,
                format!(
                    "{} is placed by the layout of what it is in. Change that layout, or give the layer `place: \"free\"`",
                    draft.called(&self.path)
                ),
            ));
        }
        let Some(node) = self.node() else {
            return Ok(());
        };
        let keys = shifted(node, by);
        if keys.is_empty() {
            return Ok(());
        }
        draft.update(&self.path, &keys)
    }

    /// Moves it along the page, whichever way it is turned itself.
    pub(crate) fn push(&self, draft: &mut Draft, (x, y): (f64, f64)) -> Result<(), EditError> {
        let back = self.outside.back().unwrap_or_default();
        let (from, to) = (back.apply(0.0, 0.0), back.apply(x, y));
        self.shift(draft, (to.0 - from.0, to.1 - from.1))
    }
}

pub(crate) fn union(boxes: impl IntoIterator<Item = Rect>) -> Rect {
    let all = boxes.into_iter().reduce(|all, one| all.union(&one));
    all.unwrap_or_default()
}

/// A length without the noise that sums leave in it.
pub(crate) fn neat(length: f64) -> Json {
    json!((length * 1000.0).round() / 1000.0 + 0.0)
}

/// How many times as long something becomes.
#[must_use]
pub fn share(to: f64, from: f64) -> f64 {
    if from.abs() < 1e-6 { 1.0 } else { to / from }
}

/// The keys that move a layer from where it is, in the space it is placed in,
/// whatever side it is placed from.
#[must_use]
pub fn shifted(node: &Node, (dx, dy): (f64, f64)) -> JsonMap {
    let mut keys = JsonMap::new();
    if dx != 0.0 {
        // One that fills has the same margin on both sides, and now it can't.
        let start = if node.w == Sizing::Fill {
            keys.insert("w".into(), neat(node.rect.w));
            if node.pin.x == PinX::Center {
                0.0
            } else {
                node.x
            }
        } else {
            node.x
        };
        let x = match node.pin.x {
            PinX::Right => start - dx,
            PinX::Left | PinX::Center => start + dx,
        };
        keys.insert("x".into(), neat(x));
    }
    if dy != 0.0 {
        let start = if node.h == Sizing::Fill {
            keys.insert("h".into(), neat(node.rect.h));
            if node.pin.y == PinY::Middle {
                0.0
            } else {
                node.y
            }
        } else {
            node.y
        };
        let y = match node.pin.y {
            PinY::Bottom => start - dy,
            PinY::Top | PinY::Middle => start + dy,
        };
        keys.insert("y".into(), neat(y));
    }
    keys
}

impl Views {
    pub(crate) fn look_up(&self, draft: &Draft, path: &Path) -> Result<Found, EditError> {
        let doc = draft.doc();
        let id = path.last();
        let view = self.of(doc);
        let is_nowhere = || {
            let what = format!("{} is hidden, so it isn't anywhere", draft.called(path));
            EditError::new(Why::Place, what)
        };
        let laid = view.holder(path).ok_or_else(is_nowhere)?;
        let placed = laid.find(path).ok_or_else(is_nowhere)?;
        let back = Affine::of(placed.node).back().unwrap_or_default();
        let outside = placed.way.after(&back);
        let flows = placed
            .parent
            .is_some_and(|parent| parent.layout.mode != LayoutMode::Free && !placed.node.free);
        let room = placed.parent.map(|parent| (parent.rect.w, parent.rect.h));
        Ok(Found {
            path: path.clone(),
            id,
            outside,
            flows,
            room,
            laid,
        })
    }

    /// Moves a layer from where it is now, whatever side it is placed from.
    ///
    /// # Errors
    ///
    /// Says when it is hidden, or when a layout decides where it goes.
    pub fn shift(
        &self,
        draft: &mut Draft,
        path: &Path,
        (dx, dy): (f64, f64),
    ) -> Result<(), EditError> {
        self.look_up(draft, path)?.shift(draft, (dx, dy))
    }

    /// Lines layers up with each other, or a single one with what it is in.
    ///
    /// # Errors
    ///
    /// As [`Self::shift`].
    pub fn align(
        &self,
        draft: &mut Draft,
        paths: &[Path],
        axis: Axis,
        to: LineUp,
    ) -> Result<(), EditError> {
        let found = self.look_up_all(draft, paths)?;
        let boxes: Vec<Rect> = found.iter().map(|found| found.boxes().1).collect();
        let around = match &found[..] {
            [only] => {
                let Some((w, h)) = only.room else {
                    return Err(EditError::new(
                        Why::Place,
                        "one layer on a page has nothing to line up with. Give two or more",
                    ));
                };
                only.outside.around(&Rect::new(0.0, 0.0, w, h))
            }
            _ => union(boxes.iter().copied()),
        };
        let spot = |rect: &Rect| {
            let (start, size) = along(rect, axis);
            match to {
                LineUp::Start => start,
                LineUp::Middle => start + size / 2.0,
                LineUp::End => start + size,
            }
        };
        for (found, own) in found.iter().zip(&boxes) {
            found.push(draft, on(axis, spot(&around) - spot(own)))?;
        }
        Ok(())
    }

    /// Puts the same space between layers. Without `gap` the outer two stay
    /// where they are, and with it only the first one does.
    ///
    /// # Errors
    ///
    /// As [`Self::shift`], and when there are too few of them.
    pub fn space_out(
        &self,
        draft: &mut Draft,
        paths: &[Path],
        axis: Axis,
        gap: Option<f64>,
    ) -> Result<(), EditError> {
        let least = if gap.is_some() { 2 } else { 3 };
        if paths.len() < least {
            return Err(EditError::new(
                Why::Value,
                format!("spacing layers out takes at least {least} of them"),
            ));
        }
        let mut found: Vec<(Found, (f64, f64))> = self
            .look_up_all(draft, paths)?
            .into_iter()
            .map(|found| {
                let span = along(&found.boxes().1, axis);
                (found, span)
            })
            .collect();
        found.sort_by(|(_, one), (_, other)| {
            let middle = |(start, size): &(f64, f64)| start + size / 2.0;
            middle(one).total_cmp(&middle(other))
        });
        let start = found.first().map_or(0.0, |(_, span)| span.0);
        let end = found
            .iter()
            .map(|(_, (start, size))| start + size)
            .fold(start, f64::max);
        let sizes: f64 = found.iter().map(|(_, span)| span.1).sum();
        #[expect(clippy::cast_precision_loss, reason = "nobody has that many layers")]
        let between = (found.len() - 1) as f64;
        let gap = gap.unwrap_or((end - start - sizes) / between);
        let mut at = start;
        for (found, (now, size)) in &found {
            found.push(draft, on(axis, at - now))?;
            at += size + gap;
        }
        Ok(())
    }

    pub(crate) fn look_up_all(
        &self,
        draft: &Draft,
        paths: &[Path],
    ) -> Result<Vec<Found>, EditError> {
        if paths.is_empty() {
            return Err(EditError::new(Why::Value, "there are no layers to move"));
        }
        paths.iter().map(|path| self.look_up(draft, path)).collect()
    }

    /// Mirrors layers as they are seen, all of them about their middle.
    ///
    /// # Errors
    ///
    /// Says when one is hidden.
    pub fn mirror(&self, draft: &mut Draft, paths: &[Path], axis: Axis) -> Result<(), EditError> {
        let found = self.look_up_all(draft, paths)?;
        let middle = union(found.iter().map(|found| found.boxes().1)).center();
        let mirror = Affine::mirrored(axis, middle);
        for found in &found {
            let Some(placed) = found.laid.find(&found.path) else {
                continue;
            };
            let node = placed.node;
            let back = found.outside.back().unwrap_or_default();
            let own = back.after(&mirror.after(&placed.way));
            let (rotate, flip) = own.turned(node.flip);
            let mut keys = JsonMap::from_iter([
                ("rotate".to_owned(), neat(rotate)),
                (
                    "flip".to_owned(),
                    flip.map_or(Json::Null, |flip| flip.word().into()),
                ),
            ]);
            if !found.flows {
                let (x, y) = own.apply(node.rect.w / 2.0, node.rect.h / 2.0);
                let from = node.rect.center();
                let by = (settle(x - from.0), settle(y - from.1));
                keys.extend(shifted(node, by));
            }
            draft.update(&found.path, &keys)?;
        }
        Ok(())
    }

    /// Puts layers in a new frame or group, where they are now. `layer` says
    /// what it is like. When it has a layout, the layers follow each other in
    /// the order they are seen in, as far apart as they are now.
    ///
    /// # Errors
    ///
    /// Says when they aren't in the same place, or can't be moved.
    pub fn wrap(
        &self,
        draft: &mut Draft,
        paths: &[Path],
        layer: &JsonMap,
    ) -> Result<Id, EditError> {
        let mut found = self.look_up_all(draft, paths)?;
        let parent = |found: &Found| {
            let layer = draft.doc().layer(found.id);
            layer
                .filter(|_| found.path.as_id().is_some())
                .map(|layer| layer.parent.clone())
        };
        let into = parent(&found[0]).ok_or_else(|| {
            EditError::new(
                Why::Place,
                format!(
                    "{} is part of a component. Change the component, or detach this use of it",
                    found[0].path
                ),
            )
        })?;
        if let Some(other) = found
            .iter()
            .find(|found| parent(found).as_ref() != Some(&into))
        {
            return Err(EditError::new(
                Why::Place,
                format!(
                    "{} and {} aren't in the same frame, so they can't be wrapped together",
                    draft.called(&found[0].path),
                    draft.called(&other.path)
                ),
            ));
        }
        found.sort_by_key(|found| place_in(draft, &into, found.id));
        found.dedup_by_key(|found| found.id);
        let flows = found.iter().any(|found| found.flows);
        let around = union(found.iter().map(|found| found.boxes().0));
        let mut layer = layer.clone();
        layer.entry("type").or_insert_with(|| json!("frame"));
        let mode = layer.get("layout").cloned();
        let axis = match mode.as_ref().and_then(Json::as_str) {
            Some("row" | "horizontal" | "wrap") => Some(Axis::Across),
            Some("column" | "col" | "vertical") => Some(Axis::Down),
            _ => None,
        };
        // How the layers stand now is how the frame should place them.
        if let Some(axis) = axis {
            if !flows {
                found.sort_by(|one, other| {
                    let start = |found: &Found| along(&found.boxes().0, axis).0;
                    start(one).total_cmp(&start(other))
                });
            }
            let boxes: Vec<Rect> = found.iter().map(|found| found.boxes().0).collect();
            if !layer.contains_key("gap") {
                layer.insert("gap".into(), neat(gap_between(&boxes, axis)));
            }
            if !layer.contains_key("align") {
                layer.insert("align".into(), json!(lined_up(&boxes, axis)));
            }
        }
        let mut own_pin = None;
        let at = if flows {
            // What stretched before still does.
            for (key, fills) in [
                (
                    "w",
                    (|node: &Node| node.w == Sizing::Fill) as fn(&Node) -> bool,
                ),
                ("h", |node| node.h == Sizing::Fill),
            ] {
                if found.iter().filter_map(Found::node).any(fills) {
                    layer.entry(key).or_insert_with(|| json!("fill"));
                }
            }
            At::Before(found[0].id)
        } else {
            let (pin, x, y) = place_of(&found, &around);
            layer.entry("x").or_insert_with(|| neat(x));
            layer.entry("y").or_insert_with(|| neat(y));
            own_pin = Some(pin).filter(|pin| *pin != Pin::TOP_LEFT && !layer.contains_key("pin"));
            let last = found
                .iter()
                .max_by_key(|found| place_in(draft, &into, found.id));
            last.map_or(At::End, |last| At::After(last.id))
        };
        let new = draft.insert_json(&into, at, &Json::Object(layer))?;
        if let Some(pin) = own_pin {
            draft.set(&new.into(), Key::Pin, Some(Value::Pin(pin)))?;
        }
        let is_free = draft.doc().layer(new).is_none_or(|layer| {
            matches!(
                layer.get(Key::Layout),
                None | Some(Value::Layout(LayoutMode::Free))
            )
        });
        for found in &found {
            draft.move_to(&found.path, &new.into(), At::End)?;
            let Some(node) = found.node() else { continue };
            let was_free = node.free;
            if !is_free {
                let keys = JsonMap::from_iter([
                    ("x".to_owned(), Json::Null),
                    ("y".to_owned(), Json::Null),
                    ("pin".to_owned(), Json::Null),
                    ("place".to_owned(), Json::Null),
                ]);
                draft.update(&found.path, &keys)?;
                continue;
            }
            let mut keys = JsonMap::from_iter([
                ("x".to_owned(), neat(node.rect.x + node.origin.0 - around.x)),
                ("y".to_owned(), neat(node.rect.y + node.origin.1 - around.y)),
                ("pin".to_owned(), Json::Null),
            ]);
            if was_free {
                keys.insert("place".into(), Json::Null);
            }
            // In a frame that is only as big as they are there is nothing
            // left to fill.
            for (key, size, now) in [("w", node.w, node.rect.w), ("h", node.h, node.rect.h)] {
                if size == Sizing::Fill {
                    keys.insert(key.into(), neat(now));
                }
            }
            draft.update(&found.path, &keys)?;
        }
        Ok(new)
    }

    /// Turns a group into a frame around the same layers.
    ///
    /// # Errors
    ///
    /// Says when it isn't a group, or can't be changed.
    pub fn enframe(&self, draft: &mut Draft, path: &Path) -> Result<(), EditError> {
        let found = self.look_up(draft, path)?;
        let group = found
            .node()
            .filter(|node| matches!(node.shape, Shape::Group { .. }));
        let Some(group) = group else {
            return Err(EditError::new(
                Why::Place,
                format!("{} isn't a group", draft.called(path)),
            ));
        };
        let mut keys = JsonMap::from_iter([
            ("type".to_owned(), json!("frame")),
            ("combine".to_owned(), Json::Null),
            ("w".to_owned(), neat(group.rect.w)),
            ("h".to_owned(), neat(group.rect.h)),
        ]);
        // A group is where its layers are measured from, and a frame where it
        // starts.
        if !found.flows {
            if group.pin.x == PinX::Left {
                keys.insert("x".into(), neat(group.rect.x));
            }
            if group.pin.y == PinY::Top {
                keys.insert("y".into(), neat(group.rect.y));
            }
        }
        draft.update(path, &keys)?;
        for child in &group.children {
            let keys = JsonMap::from_iter([
                ("x".to_owned(), neat(child.x + group.origin.0)),
                ("y".to_owned(), neat(child.y + group.origin.1)),
            ]);
            draft.update(&child.path, &keys)?;
        }
        Ok(())
    }

    /// Takes a frame or group away, and leaves what was in it where it is.
    ///
    /// # Errors
    ///
    /// Says when it can't go, or when what is in it couldn't stay as it is.
    pub fn unwrap(&self, draft: &mut Draft, path: &Path) -> Result<Vec<Id>, EditError> {
        let found = self.look_up(draft, path)?;
        let name = draft.called(path);
        let Some((frame, layer)) = found
            .node()
            .zip(path.as_id().and_then(|id| draft.doc().layer(id)).cloned())
        else {
            return Err(EditError::new(
                Why::Place,
                format!(
                    "{path} is part of a component. Change the component, or detach this use of it"
                ),
            ));
        };
        if frame.of.is_some() {
            return Err(EditError::new(
                Why::Place,
                format!("{name} shows a component. Use `detach` to turn it into plain layers"),
            ));
        }
        if frame.flip.is_some() {
            return Err(EditError::new(
                Why::Place,
                format!(
                    "{name} is mirrored, so what is in it would change. Clear its `flip` first"
                ),
            ));
        }
        let children = draft.doc().children(path).to_vec();
        let way = Affine::of(frame);
        let mut last = found.id;
        for id in &children {
            let own = Path::from(*id);
            let node = frame.children.iter().find(|child| child.path == own);
            draft.move_to(&own, &layer.parent, At::After(last))?;
            last = *id;
            // One that isn't shown has no place to keep.
            let Some(node) = node else { continue };
            let mut keys = JsonMap::new();
            if found.flows {
                for key in ["x", "y", "pin", "place"] {
                    keys.insert(key.into(), Json::Null);
                }
            } else {
                let (half_w, half_h) = (node.rect.w / 2.0, node.rect.h / 2.0);
                let (x, y) = way.apply(node.rect.x + half_w, node.rect.y + half_h);
                keys.insert("x".into(), neat(x - half_w + node.origin.0));
                keys.insert("y".into(), neat(y - half_h + node.origin.1));
                keys.insert("pin".into(), Json::Null);
                keys.insert("place".into(), Json::Null);
                for (key, size, now) in [("w", node.w, node.rect.w), ("h", node.h, node.rect.h)] {
                    if size == Sizing::Fill {
                        keys.insert(key.into(), neat(now));
                    }
                }
                if frame.free {
                    keys.insert("place".into(), json!("free"));
                }
            }
            if frame.rotate != 0.0 {
                let turned = (node.rotate + frame.rotate).rem_euclid(360.0);
                keys.insert("rotate".into(), neat(turned));
            }
            draft.update(&own, &keys)?;
        }
        draft.remove(path, zoba_doc::Users::Refuse)?;
        Ok(children)
    }
}

/// A step along an axis.
pub(crate) const fn on(axis: Axis, by: f64) -> (f64, f64) {
    match axis {
        Axis::Across => (by, 0.0),
        Axis::Down => (0.0, by),
    }
}

/// Nothing, when it is only the noise that turning leaves.
fn settle(length: f64) -> f64 {
    if length.abs() < 1e-6 { 0.0 } else { length }
}

/// Where a box starts along an axis, and how long it is.
pub(crate) const fn along(rect: &Rect, axis: Axis) -> (f64, f64) {
    match axis {
        Axis::Across => (rect.x, rect.w),
        Axis::Down => (rect.y, rect.h),
    }
}

fn place_in(draft: &Draft, parent: &Path, id: Id) -> usize {
    let children = draft.doc().children(parent);
    children
        .iter()
        .position(|child| *child == id)
        .unwrap_or(usize::MAX)
}

/// The space there usually is between boxes that follow each other.
pub(crate) fn gap_between(boxes: &[Rect], axis: Axis) -> f64 {
    usual_gap([boxes], axis)
}

/// The same, over several lines of them.
pub(crate) fn usual_gap<'a>(lines: impl IntoIterator<Item = &'a [Rect]>, axis: Axis) -> f64 {
    let pairs = lines.into_iter().flat_map(|line| line.windows(2));
    let mut gaps: Vec<f64> = pairs
        .map(|pair| {
            let ((start, size), (next, _)) = (along(&pair[0], axis), along(&pair[1], axis));
            (next - start - size).max(0.0)
        })
        .collect();
    gaps.sort_by(f64::total_cmp);
    gaps.get(gaps.len() / 2).copied().unwrap_or(0.0)
}

/// What boxes that follow each other are lined up by, across that.
pub(crate) fn lined_up(boxes: &[Rect], axis: Axis) -> &'static str {
    let across = axis.other();
    let spread = |share: f64| {
        let spots = boxes.iter().map(|rect| {
            let (start, size) = along(rect, across);
            start + size * share
        });
        let (least, most) = spots.fold((f64::MAX, f64::MIN), |(least, most), spot| {
            (least.min(spot), most.max(spot))
        });
        most - least
    };
    // Close to a line is meant to be on it.
    if spread(0.0) <= 1.0 {
        "start"
    } else if spread(0.5) <= 1.0 {
        "center"
    } else if spread(1.0) <= 1.0 {
        "end"
    } else {
        "start"
    }
}

/// Where a frame around layers goes, from the sides that all of them are
/// placed from.
fn place_of(found: &[Found], around: &Rect) -> (Pin, f64, f64) {
    let pins = || found.iter().filter_map(Found::node).map(|node| node.pin);
    let mut pin = pins().next().unwrap_or(Pin::TOP_LEFT);
    if pins().any(|own| own.x != pin.x) {
        pin.x = PinX::Left;
    }
    if pins().any(|own| own.y != pin.y) {
        pin.y = PinY::Top;
    }
    let Some((w, h)) = found.first().and_then(|found| found.room) else {
        return (Pin::TOP_LEFT, around.x, around.y);
    };
    let x = match pin.x {
        PinX::Left => around.x,
        PinX::Right => w - around.right(),
        PinX::Center => around.x + (around.w - w) / 2.0,
    };
    let y = match pin.y {
        PinY::Top => around.y,
        PinY::Bottom => h - around.bottom(),
        PinY::Middle => around.y + (around.h - h) / 2.0,
    };
    (pin, x, y)
}

#[cfg(test)]
#[path = "arrange_tests.rs"]
mod tests;
