//
//  Zoba
//  snap.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Lining things up while they are dragged.
//!
//! The sides and the middle of what moves catch on the sides and the middle
//! of what is around it, on guides, and where it would be as far from its
//! neighbours as they are from each other.

use zoba_doc::Rect;

/// How close two places have to be to count as the same, in units.
const SAME: f64 = 0.01;

/// What there is to line up with.
#[derive(Clone, Debug, Default)]
pub(crate) struct Around {
    /// The layers next to what moves.
    pub boxes: Vec<Rect>,
    /// What all of them are in.
    pub holder: Option<Rect>,
    /// Guides across which one can't move left or right, by where they are.
    pub upright: Vec<f64>,
    /// The same for up and down.
    pub level: Vec<f64>,
}

/// Which places of what moves can catch on something, from 0 for its start to
/// 1 for its end.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Spots {
    pub across: &'static [f64],
    pub down: &'static [f64],
}

impl Spots {
    /// Only where it starts, for a point.
    pub const START: Self = Self {
        across: &[0.0],
        down: &[0.0],
    };
    /// Both sides and the middle, for something that moves as it is.
    pub const ALL: Self = Self {
        across: &[0.0, 0.5, 1.0],
        down: &[0.0, 0.5, 1.0],
    };
}

/// Something to show while it lasts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Caught {
    /// A line through everything that lines up.
    Line { from: (f64, f64), to: (f64, f64) },
    /// A space that is as wide as another one.
    Gap { from: (f64, f64), to: (f64, f64) },
}

/// Where something caught, and on what.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Snapped {
    /// How much further it has to go.
    pub by: (f64, f64),
    /// Whether it caught on something, across and down.
    pub is_caught: (bool, bool),
    pub marks: Vec<Caught>,
}

/// One way through the plane. The other one has `x` and `y` swapped.
#[derive(Clone, Copy)]
struct Span {
    start: f64,
    end: f64,
    /// Where it is across that way.
    from: f64,
    to: f64,
}

impl Span {
    const fn across(rect: &Rect) -> Self {
        Self {
            start: rect.x,
            end: rect.x + rect.w,
            from: rect.y,
            to: rect.y + rect.h,
        }
    }

    const fn down(rect: &Rect) -> Self {
        Self {
            start: rect.y,
            end: rect.y + rect.h,
            from: rect.x,
            to: rect.x + rect.w,
        }
    }

    fn spot(&self, share: f64) -> f64 {
        self.start + (self.end - self.start) * share
    }

    fn moved(self, by: f64) -> Self {
        Self {
            start: self.start + by,
            end: self.end + by,
            ..self
        }
    }

    /// Whether the two are next to each other rather than past each other.
    fn is_beside(&self, other: &Self) -> bool {
        self.from < other.to && other.from < self.to
    }
}

/// Finds what is close enough to catch on. `near` is how far off that may be.
pub(crate) fn snap(moving: &Rect, spots: &Spots, around: &Around, near: f64) -> Snapped {
    let (across, lines) = along(
        Span::across(moving),
        spots.across,
        &around.boxes.iter().map(Span::across).collect::<Vec<_>>(),
        around.holder.as_ref().map(Span::across),
        &around.upright,
        near,
    );
    let (down, levels) = along(
        Span::down(moving),
        spots.down,
        &around.boxes.iter().map(Span::down).collect::<Vec<_>>(),
        around.holder.as_ref().map(Span::down),
        &around.level,
        near,
    );
    let by = (across.unwrap_or(0.0), down.unwrap_or(0.0));
    let mut marks: Vec<Caught> = Vec::new();
    // Each line reaches as far as what moves is in the end.
    for (at, from, to) in lines.lines {
        let (from, to) = (from.min(moving.y + by.1), to.max(moving.bottom() + by.1));
        marks.push(Caught::Line {
            from: (at, from),
            to: (at, to),
        });
    }
    for (at, from, to) in levels.lines {
        let (from, to) = (from.min(moving.x + by.0), to.max(moving.right() + by.0));
        marks.push(Caught::Line {
            from: (from, at),
            to: (to, at),
        });
    }
    marks.extend(lines.gaps.into_iter().map(|(at, from, to)| Caught::Gap {
        from: (from, at),
        to: (to, at),
    }));
    marks.extend(levels.gaps.into_iter().map(|(at, from, to)| Caught::Gap {
        from: (at, from),
        to: (at, to),
    }));
    Snapped {
        by,
        is_caught: (across.is_some(), down.is_some()),
        marks,
    }
}

/// What to show along one way.
#[derive(Default)]
struct Found {
    /// Where each line is, and from where to where it goes across that.
    lines: Vec<(f64, f64, f64)>,
    gaps: Vec<Space>,
}

fn along(
    moving: Span,
    spots: &[f64],
    boxes: &[Span],
    holder: Option<Span>,
    guides: &[f64],
    near: f64,
) -> (Option<f64>, Found) {
    let mut found = Found::default();
    if spots.is_empty() {
        return (None, found);
    }
    // Where there is something to catch on, and how far it goes across.
    let sides = boxes
        .iter()
        .chain(&holder)
        .flat_map(|own| [0.0, 0.5, 1.0].map(|share| (own.spot(share), own.from, own.to)));
    let guides = guides.iter().map(|at| (*at, moving.from, moving.to));
    let targets: Vec<(f64, f64, f64)> = sides.chain(guides).collect();
    let mut best: Option<f64> = None;
    let mut offer = |by: f64| {
        if by.abs() <= near && best.is_none_or(|best| by.abs() < best.abs() - SAME) {
            best = Some(by);
        }
    };
    for share in spots {
        for (at, ..) in &targets {
            offer(at - moving.spot(*share));
        }
    }
    let is_whole = spots.len() == 3;
    let spaces = if is_whole {
        spaces(&moving, boxes, near)
    } else {
        Vec::new()
    };
    for (by, _) in &spaces {
        offer(*by);
    }
    let Some(by) = best else {
        return (None, found);
    };
    let moved = moving.moved(by);
    for share in spots {
        let spot = moved.spot(*share);
        let mut line: Option<(f64, f64, f64)> = None;
        for (at, from, to) in &targets {
            if (at - spot).abs() < SAME {
                let (_, start, end) = line.unwrap_or((spot, *from, *to));
                line = Some((spot, start.min(*from), end.max(*to)));
            }
        }
        found.lines.extend(line);
    }
    let mut gaps: Vec<Space> = Vec::new();
    for (_, all) in spaces.iter().filter(|(own, _)| (own - by).abs() < SAME) {
        for gap in all {
            if !gaps.contains(gap) {
                gaps.push(*gap);
            }
        }
    }
    found.gaps = gaps;
    (Some(by), found)
}

/// Where a space is measured, and from where to where it goes.
type Space = (f64, f64, f64);

/// The places where the space to a neighbour would be the same as another
/// space, how far away they are, and the spaces that would be the same then.
fn spaces(moving: &Span, boxes: &[Span], near: f64) -> Vec<(f64, Vec<Space>)> {
    let mut row: Vec<&Span> = boxes.iter().filter(|own| own.is_beside(moving)).collect();
    row.sort_by(|a, b| a.start.total_cmp(&b.start));
    let size = moving.end - moving.start;
    let middle = |a: &Span, b: &Span| f64::midpoint(a.from.max(b.from), a.to.min(b.to));
    let before = row
        .iter()
        .rev()
        .find(|own| own.end <= moving.start + near)
        .copied();
    let after = row
        .iter()
        .find(|own| own.start >= moving.end - near)
        .copied();
    let mut all = Vec::new();
    if let (Some(before), Some(after)) = (before, after) {
        let gap = (after.start - before.end - size) / 2.0;
        if gap > SAME {
            let start = before.end + gap;
            let spaces = vec![
                (middle(before, moving), before.end, start),
                (middle(after, moving), start + size, after.start),
            ];
            all.push((start - moving.start, spaces));
        }
    }
    // The spaces there are already.
    for pair in row.windows(2) {
        let (one, other) = (pair[0], pair[1]);
        let gap = other.start - one.end;
        if gap <= SAME || !one.is_beside(other) {
            continue;
        }
        let there = (middle(one, other), one.end, other.start);
        if let Some(before) = before {
            let start = before.end + gap;
            let own = (middle(before, moving), before.end, start);
            all.push((start - moving.start, vec![there, own]));
        }
        if let Some(after) = after {
            let end = after.start - gap;
            let own = (middle(after, moving), end, after.start);
            all.push((end - moving.end, vec![there, own]));
        }
    }
    all.retain(|(by, _)| by.abs() <= near);
    all
}

#[cfg(test)]
#[path = "snap_tests.rs"]
mod tests;
