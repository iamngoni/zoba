//
//  Zoba
//  mesh.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Moving the points of a mesh of colours, and the handles that bend the
//! lines between them.

use zoba_draw::{Bond, Knot, Net, Place};
use zoba_file::{MeshPoint, PaintKind, Point};

use super::ramp::real;

/// The points of a mesh, when a paint is one.
pub(super) fn net_of(paint: &PaintKind) -> Option<Net> {
    match paint {
        PaintKind::Mesh {
            columns,
            rows,
            points,
            ..
        } => Some(Net::new(usize::from(*columns), usize::from(*rows), points)),
        _ => None,
    }
}

fn point((x, y): Place) -> Point {
    [real(x), real(y)]
}

/// All points of a mesh, also those the design says nothing about. They have
/// only the bends that somebody gave them.
fn all_points(net: &Net, points: &[MeshPoint]) -> Vec<MeshPoint> {
    let places = net.places().enumerate();
    let own = |index: usize| points.get(index).map_or([None; 4], |own| own.handles);
    places
        .map(|(index, place)| MeshPoint {
            at: point(place),
            handles: own(index),
        })
        .collect()
}

/// Moves a point. Its handles go with it.
pub(super) fn move_point(paint: &mut PaintKind, index: usize, to: Place) {
    let Some(net) = net_of(paint) else { return };
    if let PaintKind::Mesh { points, .. } = paint {
        *points = all_points(&net, points);
        if let Some(own) = points.get_mut(index) {
            own.at = point(to);
        }
    }
}

/// Moves a handle of a point. The one across from it turns along, unless it
/// is to be left `alone`.
pub(super) fn move_bend(paint: &mut PaintKind, index: usize, side: usize, to: Place, alone: bool) {
    let Some(net) = net_of(paint) else { return };
    let Some(at) = net.places().nth(index) else {
        return;
    };
    // Left and right belong together, and so do above and below.
    let (before, after) = (side & !1, side | 1);
    let mut knot = Knot {
        at,
        before: net.bend(index, before),
        after: net.bend(index, after),
    };
    let is_alone = alone || knot.before.is_none() || knot.after.is_none();
    let bond = if is_alone { Bond::Loose } else { Bond::Smooth };
    knot.pull(side == after, to, bond);
    if let PaintKind::Mesh { points, .. } = paint {
        *points = all_points(&net, points);
        if let Some(own) = points.get_mut(index) {
            let from = |place: Place| point((place.0 - at.0, place.1 - at.1));
            if !is_alone || side == before {
                own.handles[before] = knot.before.map(from);
            }
            if !is_alone || side == after {
                own.handles[after] = knot.after.map(from);
            }
        }
    }
}

/// Takes the handles of a point back, so that the lines through it are
/// smooth again. With a side it is only that one.
pub(super) fn let_go(paint: &mut PaintKind, index: usize, side: Option<usize>) {
    if let PaintKind::Mesh { points, .. } = paint
        && let Some(own) = points.get_mut(index)
    {
        match side {
            Some(side) => own.handles[side] = None,
            None => own.handles = [None; 4],
        }
    }
}

#[cfg(test)]
#[path = "mesh_tests.rs"]
mod tests;
