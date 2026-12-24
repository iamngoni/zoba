//
//  Zoba
//  place.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Where layers are: over or under each other, moved by the arrow keys, lined
//! up, spaced out and turned.

use zoba_doc::{At, Draft, EditError, Node, Rect, Shape};
use zoba_file::{Id, JsonMap, LayoutMode, Path};
use zoba_view::{Affine, Axis, LineUp, shifted};

use crate::{
    drag::{Part, neat, turned, upright},
    frame::Frame,
    hand::Hand,
};

/// Where among what is beside it a layer goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Order {
    Forward,
    Backward,
    Front,
    Back,
}

/// Changes the order of layers with the same parent.
fn shuffle(draft: &mut Draft, parent: &Path, own: &[Id], order: Order) -> Result<(), EditError> {
    let children = draft.doc().children(parent).to_vec();
    let is_own = |id: &Id| own.contains(id);
    // One step goes past something that can be seen.
    let hidden: Vec<Id> = children
        .iter()
        .copied()
        .filter(|id| {
            let layer = draft.doc().layer(*id);
            layer.is_some_and(|layer| layer.is_on(zoba_file::Key::Hidden))
        })
        .collect();
    let mut next = None;
    let mut go = |id: Id, at: Option<At>| match at {
        Some(at) => draft.move_to(&id.into(), parent, at),
        None => Ok(()),
    };
    match order {
        Order::Front => {
            for id in children.iter().filter(|id| is_own(id)) {
                go(*id, Some(At::End))?;
            }
        }
        Order::Back => {
            for id in children.iter().rev().filter(|id| is_own(id)) {
                go(*id, Some(At::Start))?;
            }
        }
        Order::Forward => {
            for id in children.iter().rev() {
                if is_own(id) {
                    go(*id, next.map(At::After))?;
                } else if !hidden.contains(id) {
                    next = Some(*id);
                }
            }
        }
        Order::Backward => {
            for id in &children {
                if is_own(id) {
                    go(*id, next.map(At::Before))?;
                } else if !hidden.contains(id) {
                    next = Some(*id);
                }
            }
        }
    }
    Ok(())
}

/// Moves layers of a layout so many places further on in it.
fn step_on(draft: &mut Draft, parent: &Node, own: &[Id], steps: isize) -> Result<(), EditError> {
    let flowing: Vec<Id> = parent
        .children
        .iter()
        .filter(|child| !child.free)
        .map(|child| child.path.last())
        .collect();
    let own: Vec<Id> = flowing
        .iter()
        .copied()
        .filter(|id| own.contains(id))
        .collect();
    let place = |id: Option<&Id>| flowing.iter().position(|other| Some(other) == id);
    let (Some(first), Some(last)) = (place(own.first()), place(own.last())) else {
        return Ok(());
    };
    let from = if steps > 0 { last } else { first };
    let to = from.saturating_add_signed(steps).min(flowing.len() - 1);
    if to == from {
        return Ok(());
    }
    let mut at = if steps > 0 {
        At::After(flowing[to])
    } else {
        At::Before(flowing[to])
    };
    for id in own {
        draft.move_to(&id.into(), &parent.path, at)?;
        at = At::After(id);
    }
    Ok(())
}

/// How many places an arrow key moves a layer of a layout.
fn steps(parent: &Node, by: (f64, f64)) -> isize {
    let way = |by: f64| match by {
        by if by > 0.0 => 1,
        by if by < 0.0 => -1,
        _ => 0,
    };
    match parent.layout.mode {
        LayoutMode::Column => way(by.1),
        LayoutMode::Grid if by.0 == 0.0 => {
            let columns = isize::try_from(parent.layout.columns.0.len()).unwrap_or(1);
            way(by.1) * columns
        }
        LayoutMode::Row | LayoutMode::Grid => way(by.0),
        LayoutMode::Free => 0,
    }
}

impl Hand {
    /// The selected layers that are shown, without those inside others.
    pub(super) fn parts(&self) -> Vec<Part> {
        Part::all(self.view(), self.page, &self.outer())
    }

    /// Changes which layers are over which.
    pub(super) fn reorder(&mut self, order: Order) {
        let picked = self.outer();
        let called = self.called(&picked);
        let what = match order {
            Order::Forward => format!("Brought {called} forward"),
            Order::Backward => format!("Sent {called} backward"),
            Order::Front => format!("Brought {called} to the front"),
            Order::Back => format!("Sent {called} to the back"),
        };
        self.change(what, |draft, _| {
            let mut parents: Vec<(Path, Vec<Id>)> = Vec::new();
            for path in &picked {
                let layer = path.as_id().and_then(|id| draft.doc().layer(id));
                let Some(layer) = layer else {
                    // It says why the parts of a use keep their order.
                    return draft.move_to(path, path, At::End);
                };
                match parents.iter_mut().find(|(own, _)| *own == layer.parent) {
                    Some((_, own)) => own.push(layer.id),
                    None => parents.push((layer.parent.clone(), vec![layer.id])),
                }
            }
            parents
                .iter()
                .try_for_each(|(parent, own)| shuffle(draft, parent, own, order))
        });
    }

    /// Moves what is selected a little, the way the arrow keys do. In a
    /// layout it changes places with what is beside it.
    pub fn nudge(&mut self, by: (f64, f64)) {
        let is_inside = self.is_in_points() && self.nudge_points(by);
        if is_inside || self.nudge_guide(by) || self.nudge_paint(by) {
            return;
        }
        let parts = self.parts();
        if parts.is_empty() {
            return;
        }
        let paths: Vec<Path> = parts.iter().map(|part| part.path.clone()).collect();
        let what = format!("Moved {}", self.called(&paths));
        self.change_again("nudge", what, |draft, _| {
            let (flowing, free): (Vec<_>, Vec<_>) = parts.iter().partition(|part| part.flows);
            for part in free {
                let keys = shifted(part.node(), part.step(by));
                if !keys.is_empty() {
                    draft.update(&part.path, &keys)?;
                }
            }
            let mut parents: Vec<&Path> = Vec::new();
            for part in &flowing {
                if parents.contains(&&part.parent) {
                    continue;
                }
                parents.push(&part.parent);
                let Some(parent) = part.laid.find(&part.parent) else {
                    continue;
                };
                let own = flowing.iter().filter(|other| other.parent == part.parent);
                let own: Vec<Id> = own.map(|part| part.path.last()).collect();
                if part.path.as_id().is_none() {
                    return draft.move_to(&part.path, &part.parent, At::End);
                }
                step_on(draft, parent.node, &own, steps(parent.node, by))?;
            }
            Ok(())
        });
    }

    /// Makes what is selected a little larger or smaller, from its top left.
    pub fn grow(&mut self, by: (f64, f64)) {
        let parts = self.parts();
        if parts.is_empty() {
            return;
        }
        let paths: Vec<Path> = parts.iter().map(|part| part.path.clone()).collect();
        let what = format!("Resized {}", self.called(&paths));
        self.change_again("grow", what, |draft, _| {
            for part in &parts {
                let node = part.node();
                let mut by = by;
                if matches!(node.shape, Shape::Icon(_)) {
                    let most = if by.0 == 0.0 { by.1 } else { by.0 };
                    by = (most, most);
                }
                let Rect { w, h, .. } = node.rect;
                // A line has no height, but nothing else vanishes.
                let sized = |was: f64, by: f64| (was + by).max(was.min(1.0));
                let (now_w, now_h) = (sized(w, by.0), sized(h, by.1));
                let (x, y) = Affine::of(node).apply(now_w / 2.0, now_h / 2.0);
                let to = Rect::new(x - now_w / 2.0, y - now_h / 2.0, now_w, now_h);
                part.put(draft, &to, (by.0 != 0.0, by.1 != 0.0))?;
            }
            Ok(())
        });
    }

    /// Says so when a layout decides where one of these is.
    fn is_held(&mut self, parts: &[Part]) -> bool {
        let Some(held) = parts.iter().find(|part| part.flows) else {
            return false;
        };
        let holder = self.called(std::slice::from_ref(&held.parent));
        let own = self.called(std::slice::from_ref(&held.path));
        self.cannot(format!(
            "The layout of {holder} says where {own} is. Change its alignment or gap instead"
        ));
        true
    }

    /// Lines layers up with each other, or one with what it is in.
    pub(super) fn align(&mut self, axis: Axis, to: LineUp) {
        let parts = self.parts();
        if parts.is_empty() || self.is_held(&parts) {
            return;
        }
        if matches!(&parts[..], [only] if only.room.is_none()) {
            self.cannot("There is nothing to line it up with. Select two or more");
            return;
        }
        let paths: Vec<Path> = parts.into_iter().map(|part| part.path).collect();
        let what = format!("Aligned {}", self.called(&paths));
        self.change(what, |draft, views| views.align(draft, &paths, axis, to));
    }

    /// Puts the same space between layers.
    pub(super) fn space_out(&mut self, axis: Axis) {
        let parts = self.parts();
        if parts.is_empty() || self.is_held(&parts) {
            return;
        }
        if parts.len() < 3 {
            self.cannot("Select three or more to space them out");
            return;
        }
        let paths: Vec<Path> = parts.into_iter().map(|part| part.path).collect();
        let what = format!("Spaced out {}", self.called(&paths));
        self.change(what, |draft, views| {
            views.space_out(draft, &paths, axis, None)
        });
    }

    /// Puts layers in even rows and columns.
    pub(super) fn tidy(&mut self) {
        let parts = self.parts();
        if parts.is_empty() || self.is_held(&parts) {
            return;
        }
        if parts.len() < 2 {
            self.cannot("Select two or more to tidy them up");
            return;
        }
        let paths: Vec<Path> = parts.into_iter().map(|part| part.path).collect();
        let what = format!("Tidied up {}", self.called(&paths));
        self.change(what, |draft, views| views.tidy(draft, &paths));
    }

    /// Mirrors what is selected, about the middle of all of it.
    pub(super) fn mirror(&mut self, axis: Axis) {
        let parts = self.parts();
        if parts.is_empty() {
            return;
        }
        let paths: Vec<Path> = parts.into_iter().map(|part| part.path).collect();
        let what = format!("Flipped {}", self.called(&paths));
        self.change(what, |draft, views| views.mirror(draft, &paths, axis));
    }

    /// Turns what is selected, about the middle of all of it.
    pub(super) fn turn(&mut self, by: f64) {
        let parts = self.parts();
        let paths: Vec<Path> = parts.iter().map(|part| part.path.clone()).collect();
        let Some(frame) = Frame::around(self.view(), &paths) else {
            return;
        };
        let what = format!("Turned {}", self.called(&paths));
        let middle = frame.center();
        self.change(what, |draft, _| turned(draft, &parts, middle, by));
    }

    /// Places what is selected from other sides of what it is in, without
    /// moving it. `pin` is a word of the format, such as `bottom-right`.
    pub fn pin(&mut self, pin: &str) {
        let parts = self.parts();
        if parts.is_empty() {
            return;
        }
        let paths: Vec<Path> = parts.iter().map(|part| part.path.clone()).collect();
        let what = format!("Pinned {}", self.called(&paths));
        self.change(what, |draft, views| {
            for part in &parts {
                let keys = JsonMap::from_iter([("pin".to_owned(), pin.into())]);
                draft.update(&part.path, &keys)?;
                let view = views.of(draft.doc());
                let Some(now) = Part::new(&view, part.parent.first(), &part.path) else {
                    continue;
                };
                // It is as far from the new sides as it was from the old.
                let (from, to) = (now.node().rect, part.node().rect);
                let by = (to.x - from.x, to.y - from.y);
                let keys = shifted(now.node(), by);
                if !keys.is_empty() {
                    draft.update(&part.path, &keys)?;
                }
            }
            Ok(())
        });
    }

    /// Turns what is selected to an angle, each about its own middle.
    pub fn turn_to_angle(&mut self, angle: f64) {
        let paths = self.outer();
        let what = format!("Turned {}", self.called(&paths));
        self.change(what, |draft, _| {
            let keys = JsonMap::from_iter([("rotate".to_owned(), neat(upright(angle)))]);
            paths.iter().try_for_each(|path| draft.update(path, &keys))
        });
    }
}

#[cfg(test)]
#[path = "place_tests.rs"]
mod tests;
