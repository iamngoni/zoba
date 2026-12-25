//
//  Zoba
//  stack.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Puts regions on top of each other, as a person would draw them.
//!
//! Regions that only met along an edge would let what is behind them shine
//! through. So the larger ones are drawn first and go on under the smaller
//! ones, and nobody can tell. A hole is only cut where what is behind has the
//! colour that shows in it, between the spokes of a wheel, for one, and where
//! something isn't solid, as what is behind that would show through.

use std::collections::BTreeSet;

use super::{
    curves::{self, Outline, Piece, Point},
    regions::{OUTSIDE, Regions},
    rings::{Mark, Ring},
};

/// How far a region goes on under its neighbour.
const UNDER: f64 = 1.5;

/// A way around a region.
#[derive(Clone, Copy)]
pub(super) struct Way {
    ring: usize,
    /// Whether it goes the other way round, because that region is a hole in
    /// another.
    is_back: bool,
}

/// Regions of one colour that are drawn at once.
pub(super) struct Drawn {
    pub(super) color: u16,
    /// The ways around them and their holes.
    pub(super) ways: Vec<Way>,
}

/// What is drawn, from the bottom to the top.
pub(super) struct Stack {
    pub(super) drawn: Vec<Drawn>,
    /// Which of them each region is part of. Regions that show what is behind
    /// them are part of none.
    pub(super) part_of: Vec<Option<usize>>,
    /// Which regions one can see through.
    is_faint: Vec<bool>,
}

impl Stack {
    /// Finds an order for regions. What has the colour of the `ground` isn't
    /// drawn where nothing else is behind it.
    pub(super) fn of(regions: &Regions, rings: &[Ring], ground: Option<u16>) -> Self {
        let count = regions.all.len();
        let mut own: Vec<Vec<usize>> = vec![Vec::new(); count];
        let mut around: Vec<f64> = vec![0.0; count];
        let mut beside: Vec<BTreeSet<u32>> = vec![BTreeSet::new(); count];
        for (place, ring) in rings.iter().enumerate() {
            let region = ring.region as usize;
            own[region].push(place);
            around[region] = around[region].max(ring.area);
            let others = ring.marks.iter().map(|mark| mark.beyond);
            beside[region].extend(others.filter(|other| *other != OUTSIDE));
        }
        let mut order: Vec<usize> = (0..count).collect();
        order.sort_by(|a, b| around[*b].total_cmp(&around[*a]).then(a.cmp(b)));
        let tone = |region: usize| regions.palette[usize::from(regions.all[region].color)];
        let is_clear = |region: usize| tone(region).is_clear();
        let mut stack = Self {
            drawn: Vec::new(),
            part_of: vec![None; count],
            is_faint: (0..count).map(|region| !tone(region).is_solid()).collect(),
        };
        // What is seen where each region is, of what is drawn so far.
        let mut seen: Vec<Option<usize>> = vec![None; count];
        for region in order {
            let color = regions.all[region].color;
            let shows = |other: usize| {
                let color = seen[other].map_or(ground, |place| Some(stack.drawn[place].color));
                color == Some(regions.all[other].color)
            };
            if shows(region) || is_clear(region) {
                continue;
            }
            let mut covered = vec![region];
            let mut kept = Vec::new();
            for &place in &own[region] {
                let ring = &rings[place];
                let is_hole = ring.area < 0.0;
                let through = || ring.marks.iter().any(|mark| shows(mark.beyond as usize));
                if !is_hole || through() {
                    kept.push(Way {
                        ring: place,
                        is_back: false,
                    });
                    continue;
                }
                let within = inside(region, ring, &beside);
                // What can be seen through stays so.
                let holes = within.iter().filter(|other| stack.is_faint[**other]);
                let outer = holes.flat_map(|other| &own[*other]);
                let outer = outer.filter(|place| rings[**place].area > 0.0);
                kept.extend(outer.map(|place| Way {
                    ring: *place,
                    is_back: true,
                }));
                covered.extend(within);
            }
            let below = covered.iter().filter_map(|other| seen[*other]);
            let touched = beside[region]
                .iter()
                .filter_map(|other| stack.part_of[*other as usize]);
            let floor = below.chain(touched).max().unwrap_or(0);
            let same = (floor..stack.drawn.len()).rfind(|place| stack.drawn[*place].color == color);
            let place = same.unwrap_or_else(|| {
                stack.drawn.push(Drawn {
                    color,
                    ways: Vec::new(),
                });
                stack.drawn.len() - 1
            });
            stack.drawn[place].ways.extend(kept);
            stack.part_of[region] = Some(place);
            for other in covered {
                seen[other] = Some(place);
            }
        }
        stack
    }

    /// The outline along a way that is part of something drawn.
    pub(super) fn outline(
        &self,
        place: usize,
        way: Way,
        rings: &[Ring],
        regions: &Regions,
        within: f64,
    ) -> Option<Outline> {
        let own = self.around(place, &rings[way.ring], regions, within)?;
        Some(if way.is_back { own.back() } else { own })
    }

    fn around(&self, place: usize, ring: &Ring, regions: &Regions, within: f64) -> Option<Outline> {
        let covers = |region: u32| {
            region != OUTSIDE
                && !self.is_faint[region as usize]
                && self.part_of[region as usize].is_some_and(|other| other > place)
        };
        let marks = sure(&ring.marks);
        let points: Vec<Point> = marks.iter().map(|mark| mark.at).collect();
        let hidden: Vec<bool> = marks.iter().map(|mark| covers(mark.beyond)).collect();
        let count = points.len();
        let is_pinned = |place: usize| marks[place % count].is_pinned;
        let is_new = |place: usize| hidden[place % count] != hidden[(place + count - 1) % count];
        let Some(start) = (0..count).find(|place| is_pinned(*place) || is_new(*place)) else {
            return curves::closed(&points, within);
        };
        let under = |at: Point| covers(regions.at(at));
        let deep = Deep::of(&points, &hidden, &under);
        let mut pieces: Vec<Piece> = Vec::new();
        let mut from = start;
        while from < start + count {
            let is_hidden = hidden[from % count];
            let mut to = from + 1;
            while to < start + count && !is_new(to) && !is_pinned(to) {
                to += 1;
            }
            if is_hidden {
                pieces.extend(deep.way(from, to).into_iter().map(Piece::Line));
            } else {
                let mut way: Vec<Point> = (from..to).map(|place| points[place % count]).collect();
                if is_pinned(to) {
                    way.push(points[to % count]);
                }
                let before = hidden[(from + count - 1) % count];
                let after = !is_pinned(to) && is_new(to)
                    || is_pinned(to) && {
                        // The side of the picture ends here, under a neighbour.
                        hidden[(to + 1) % count]
                    };
                go_on(&mut way, (before, after), &under);
                let pins = (is_pinned(from) && !before, is_pinned(to) && !after);
                if way.len() > 1 {
                    let part = curves::open(&way, pins, within);
                    if pieces.last().is_none_or(|last| last.end() != part.start) {
                        pieces.push(Piece::Line(part.start));
                    }
                    pieces.extend(part.pieces);
                } else {
                    pieces.extend(way.into_iter().map(Piece::Line));
                }
            }
            from = to;
        }
        let start = pieces.last()?.end();
        Some(Outline { start, pieces })
    }
}

/// Where the outline of a region runs under its neighbours.
struct Deep<'a> {
    points: &'a [Point],
    hidden: &'a [bool],
    /// How far there is room at each point.
    room: Vec<f64>,
}

impl<'a> Deep<'a> {
    fn of(points: &'a [Point], hidden: &'a [bool], under: &dyn Fn(Point) -> bool) -> Self {
        let mut deep = Self {
            points,
            hidden,
            room: Vec::new(),
        };
        deep.room = (0..points.len())
            .map(|place| {
                if !hidden[place] {
                    return 0.0;
                }
                let out = deep.out(place);
                // The first pixel can still be this region's own.
                let free = (2..=6)
                    .map(|step| f64::from(step) * 0.5)
                    .take_while(|far| under(points[place] + out * *far))
                    .last()
                    .unwrap_or(0.0);
                UNDER.min(free / 2.0)
            })
            .collect();
        deep
    }

    /// The way out of the region.
    fn out(&self, place: usize) -> Point {
        let count = self.points.len();
        let ahead = self.points[(place + 2) % count];
        (ahead - self.points[(place + count - 2) % count])
            .unit()
            .right()
    }

    fn at(&self, place: usize) -> Point {
        let count = self.points.len();
        let around = (place + count - 2..=place + count + 2).map(|near| near % count);
        let near = around.filter(|near| self.hidden[*near]);
        let (mut sum, mut all) = (0.0, 0.0);
        for near in near {
            sum += self.room[near];
            all += 1.0;
        }
        self.points[place] + self.out(place) * (sum / f64::max(all, 1.0))
    }

    /// The way under the neighbours between two points. Where it starts and
    /// ends, what is seen goes on underneath, and the points next to that
    /// can't tell which way is out.
    fn way(&self, from: usize, to: usize) -> Vec<Point> {
        let inner = if to - from > 5 {
            from + 2..to - 2
        } else {
            let middle = usize::midpoint(from, to);
            middle..middle + 1
        };
        let way: Vec<Point> = inner
            .map(|place| self.at(place % self.points.len()))
            .collect();
        fewer(&way, 0.6)
    }
}

/// The marks that can be trusted. Where three regions meet, pixels have some
/// of each, and nobody can tell how much.
fn sure(marks: &[Mark]) -> Vec<Mark> {
    let count = marks.len();
    if count < 24 {
        return marks.to_vec();
    }
    let is_sure = |place: usize| {
        let near = [count - 1, 0, 1].map(|step| marks[(place + step) % count].beyond);
        marks[place].is_pinned || near[0] == near[1] && near[1] == near[2]
    };
    let kept: Vec<Mark> = (0..count)
        .filter(|place| is_sure(*place))
        .map(|place| marks[place])
        .collect();
    if kept.len() * 2 < count {
        marks.to_vec()
    } else {
        kept
    }
}

/// The regions in a hole of another.
fn inside(region: usize, ring: &Ring, beside: &[BTreeSet<u32>]) -> Vec<usize> {
    let mut found: BTreeSet<usize> = BTreeSet::new();
    let mut next: Vec<usize> = ring.marks.iter().map(|mark| mark.beyond as usize).collect();
    while let Some(other) = next.pop() {
        if other != region && found.insert(other) {
            next.extend(beside[other].iter().map(|name| *name as usize));
        }
    }
    found.into_iter().collect()
}

/// Lets the ends of a way go on, straight ahead under what covers them.
fn go_on(way: &mut Vec<Point>, (first, last): (bool, bool), under: &dyn Fn(Point) -> bool) {
    let end = way.len() - 1;
    let reach = end.min(4);
    if reach == 0 {
        return;
    }
    let ahead = |end: Point, before: Point| {
        let step = (end - before).unit() * 0.5;
        (1..=5)
            .map(|count| end + step * f64::from(count))
            .filter(|at| under(*at))
            .last()
    };
    let start = ahead(way[0], way[reach]).filter(|_| first);
    let stop = ahead(way[end], way[end - reach]).filter(|_| last);
    way.extend(stop);
    if let Some(start) = start {
        way.insert(0, start);
    }
}

/// The few points that say nearly the same as many.
fn fewer(way: &[Point], slack: f64) -> Vec<Point> {
    let (Some(first), Some(last)) = (way.first(), way.last()) else {
        return Vec::new();
    };
    let string = *last - *first;
    let length = string.length().max(1e-9);
    let off = |point: &Point| {
        if length < 1e-6 {
            point.away(*first)
        } else {
            (string.cross(*point - *first) / length).abs()
        }
    };
    let farthest = way
        .iter()
        .enumerate()
        .max_by(|a, b| off(a.1).total_cmp(&off(b.1)));
    match farthest {
        Some((place, point)) if off(point) > slack && place > 0 && place < way.len() - 1 => {
            let mut kept = fewer(&way[..=place], slack);
            kept.extend(fewer(&way[place..], slack).into_iter().skip(1));
            kept
        }
        _ if way.len() == 1 => vec![*first],
        _ => vec![*first, *last],
    }
}
