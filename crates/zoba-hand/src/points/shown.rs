//
//  Zoba
//  shown.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What there is to see of the points of a path.

use zoba_doc::Rect;
use zoba_draw::{Curve, Knot, Place, Strand};
use zoba_file::Color;

use super::{Over, handles};
use crate::{
    easel::{Easel, Pen},
    hand::Hand,
    show::Inks,
    tool::Tool,
};

/// How far around the canvas points are still drawn.
const OUTSIDE: f64 = 8.0;

/// A diamond, which is how handles are told apart from points.
const DIAMOND: f64 = 45.0;

impl Hand {
    /// Draws the points of the path that is being changed, and where the pen
    /// would go next.
    pub(crate) fn draw_points(&mut self, easel: &Easel<'_>, inks: &Inks) {
        let sheet = self.lines();
        let Some(points) = self.points.clone() else {
            return;
        };
        let camera = self.camera;
        let ink = inks.pick;
        let pen = Pen::new(ink, 1.0);
        let start = self.pen_start(sheet.as_ref());
        let seen = Rect::new(0.0, 0.0, self.size.0, self.size.1).grown(OUTSIDE);
        let is_seen = |(x, y): Place| self.size == (0.0, 0.0) || seen.holds(x, y);
        if let Some(sheet) = &sheet {
            let way = camera.way().after(&sheet.way());
            let on = |(x, y): Place| way.apply(x, y);
            let shown = sheet.curve.map(on);
            easel.shape(&shown.path(), pen, None);
            if let Some(Over::Piece(near)) = points.over
                && self.drag.is_none()
                && self.tool == Tool::Move
                && let Some(strand) = shown.strands.get(near.spot.strand)
                && let Some(piece) = strand.piece(near.spot.knot)
            {
                // The line that would be taken hold of.
                let alone = Strand {
                    knots: vec![
                        Knot {
                            after: piece.handles.map(|own| own[0]),
                            ..Knot::new(piece.from)
                        },
                        Knot {
                            before: piece.handles.map(|own| own[1]),
                            ..Knot::new(piece.to)
                        },
                    ],
                    is_closed: false,
                };
                let alone = Curve {
                    strands: vec![alone],
                };
                easel.shape(&alone.path(), Pen::new(ink, 2.0), None);
            }
            for (spot, is_after, place) in handles(&shown, &points.picked) {
                let Some(knot) = shown.knot(spot) else {
                    continue;
                };
                easel.line(knot.at, place, pen);
                let is_over = points.over == Some(Over::Handle(spot, is_after));
                let size = if is_over { 7.0 } else { 5.5 };
                easel.knob(place, DIAMOND, size, pen, inks.paper);
            }
            for (spot, knot) in shown.spots().filter(|(_, knot)| is_seen(knot.at)) {
                let is_picked = points.picked.contains(&spot);
                let is_over = points.over == Some(Over::Knot(spot));
                draw_knot(easel, knot.at, is_picked, is_over, inks);
            }
        }
        if let Some(start) = start {
            let start = start.map(|place| camera.canvas(place));
            if let Some(after) = start.after {
                easel.line(start.at, after, pen);
                easel.knob(after, DIAMOND, 5.5, pen, inks.paper);
            }
            if let Some(before) = start.before {
                easel.line(start.at, before, pen);
                easel.knob(before, DIAMOND, 5.5, pen, inks.paper);
            }
            if self.drag.is_none()
                && let Some(aim) = points.aim
            {
                draw_next(easel, start, camera.canvas(aim), ink);
            }
            if points.first.is_some() {
                let is_over = points.over == Some(Over::First);
                draw_knot(easel, start.at, true, is_over, inks);
            }
        }
        let is_free = matches!(points.over, None | Some(Over::Piece(_)));
        if self.tool == Tool::Pen
            && self.drag.is_none()
            && is_free
            && let Some(aim) = points.aim
        {
            // On a line the new point is on that, and not where the pen is.
            let at = match points.over {
                Some(Over::Piece(near)) if start.is_none() => {
                    sheet.as_ref().map_or(aim, |sheet| sheet.on_page(near.at))
                }
                _ => aim,
            };
            easel.dot(camera.canvas(at), 2.5, Pen::new(ink, 0.0), ink);
        }
    }
}

/// The line the pen would draw next.
fn draw_next(easel: &Easel<'_>, start: Knot, to: Place, ink: Color) {
    let next = Curve {
        strands: vec![Strand {
            knots: vec![start, Knot::new(to)],
            is_closed: false,
        }],
    };
    easel.shape(&next.path(), Pen::new(ink.with_alpha(150), 1.0), None);
}

fn draw_knot(easel: &Easel<'_>, at: Place, is_picked: bool, is_over: bool, inks: &Inks) {
    let radius = if is_over { 5.0 } else { 3.5 };
    let (edge, inside) = if is_picked {
        (inks.paper, inks.pick)
    } else {
        (inks.pick, inks.paper)
    };
    if is_picked {
        // A light ring, so that it can be told apart from the line.
        easel.dot(at, radius + 1.0, Pen::new(inks.pick, 0.0), inks.pick);
    }
    easel.dot(at, radius, Pen::new(edge, 1.0), inside);
}
