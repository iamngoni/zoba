//
//  Zoba
//  in_line.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Finds layers placed by hand that are nearly, but not quite, in line.
//!
//! Layout never makes this mistake, so only layers with places of their own
//! are looked at. One is out of line when at least two others agree on where
//! it nearly is, and it is in line with nothing else.

use zoba_doc::{Node, Rect, Shape};
use zoba_file::LayoutMode;

use super::{Finding, Line, Problem};
use crate::Laid;

/// Nearer than this is in line.
const SAME: f64 = 0.05;

/// Further than this was never meant to be.
const NEAR: f64 = 3.0;

/// How many layers there can be before being near each other says nothing.
const CROWD: usize = 60;

/// How small a layer can be to be looked at.
const LEAST: f64 = 8.0;

/// Where a line of a box is.
type Measure = fn(&Rect) -> f64;

pub(super) fn look(laid: &Laid, found: &mut Vec<Finding>) {
    inside(&laid.node, found);
}

fn inside(node: &Node, found: &mut Vec<Finding>) {
    // Nobody can move what a script draws, and shapes joined into one are a
    // drawing.
    if matches!(
        node.shape,
        Shape::Script { .. } | Shape::Group { combine: Some(_) }
    ) {
        return;
    }
    let is_free = node.layout.mode == LayoutMode::Free || !matches!(node.shape, Shape::Frame);
    let free = node.children.iter().filter(|child| is_free || child.free);
    let placed: Vec<&Node> = free.filter(|child| is_judged(child)).collect();
    among(&placed, found);
    for child in &node.children {
        inside(child, found);
    }
}

/// Whether a layer is something people line up by its box.
fn is_judged(node: &Node) -> bool {
    let is_box = matches!(
        node.shape,
        Shape::Frame | Shape::Rect | Shape::Text(_) | Shape::Group { combine: None }
    );
    is_box
        && node.rotate == 0.0
        && node.rect.w >= LEAST
        && node.rect.h >= LEAST
        && node.opacity > 0.0
}

/// Finds those that are out of line among layers beside each other.
pub(super) fn among(all: &[&Node], found: &mut Vec<Finding>) {
    if all.len() < 3 || all.len() > CROWD {
        return;
    }
    let boxes: Vec<Rect> = all.iter().map(|node| node.rect).collect();
    // Text is as wide as its words, so only where it starts was chosen.
    let is_chosen = |node: &Node, line| {
        let is_start = matches!(line, Line::Left | Line::Top);
        is_start || !matches!(node.shape, Shape::Text(_))
    };
    let across: [(Line, Measure); 3] = [
        (Line::Left, |rect| rect.x),
        (Line::Center, |rect| rect.center().0),
        (Line::Right, Rect::right),
    ];
    let down: [(Line, Measure); 3] = [
        (Line::Top, |rect| rect.y),
        (Line::Middle, |rect| rect.center().1),
        (Line::Bottom, Rect::bottom),
    ];
    for (at, node) in all.iter().enumerate() {
        for lines in [&across, &down] {
            let nearest = lines
                .iter()
                .map(|(line, of)| (*line, compare(at, &boxes, *of)))
                .collect::<Vec<_>>();
            // Half of an odd width is no whole number.
            let is_close = |line, near: &Near| match near {
                Near::Same => true,
                Near::Off { at, others, .. } => {
                    !is_chosen(node, line) && (at - others).abs() <= 1.0
                }
                Near::Nothing => false,
            };
            if nearest.iter().any(|(line, near)| is_close(*line, near)) {
                continue;
            }
            let off = nearest.into_iter().find_map(|(line, near)| match near {
                Near::Off { at, others, count } if is_chosen(node, line) => {
                    Some(Problem::NotInLine {
                        line,
                        at,
                        others,
                        count,
                    })
                }
                _ => None,
            });
            found.extend(off.map(|problem| Finding::new(node, problem)));
        }
    }
}

/// How one layer compares with those beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Near {
    /// Another one is in line with it.
    Same,
    /// These many agree on a place it nearly has.
    Off { at: f64, others: f64, count: usize },
    /// None is anywhere near.
    Nothing,
}

fn compare(own: usize, boxes: &[Rect], of: Measure) -> Near {
    let at = of(&boxes[own]);
    let others = boxes.iter().enumerate().filter(|(other, _)| *other != own);
    let near: Vec<f64> = others
        .map(|(_, rect)| of(rect))
        .filter(|other| (other - at).abs() <= NEAR)
        .collect();
    if near.iter().any(|other| (other - at).abs() <= SAME) {
        return Near::Same;
    }
    let agree = |place: &f64| {
        near.iter()
            .filter(|other| (*other - place).abs() <= SAME)
            .count()
    };
    near.iter()
        .map(|place| (agree(place), *place))
        .filter(|(count, _)| *count >= 2)
        .max_by_key(|(count, _)| *count)
        .map_or(Near::Nothing, |(count, others)| Near::Off {
            at,
            others,
            count,
        })
}

#[cfg(test)]
#[path = "in_line_tests.rs"]
mod tests;
