//
//  Zoba
//  lines.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Which letters and boxes of a page stand in which line.

use std::borrow::Cow;

use zoba_doc::Rect;

use super::words::keeps_spaces;
use crate::{
    style::Style,
    tree::{Element, Kid, Shown, Slice, Text},
};

/// Something that stands in a line.
#[derive(Clone, Debug)]
#[expect(clippy::large_enum_variant, reason = "a line has only a few")]
pub(super) enum Item<'a> {
    Letters(Letters<'a>),
    /// Where a line ends because the page says so.
    Break,
    Box(Element),
}

/// Some letters on one line.
#[derive(Clone, Copy, Debug)]
pub(super) struct Letters<'a> {
    pub text: &'a Text,
    pub slice: Slice,
    pub link: Option<&'a str>,
    /// How much of them is seen, through what they are in.
    pub opacity: f64,
    /// Whether something that they are in stands above or below its line.
    pub is_raised: bool,
}

/// What elements say about the letters in them.
#[derive(Clone, Copy, Debug)]
pub(super) struct Around<'a> {
    link: Option<&'a str>,
    opacity: f64,
    is_raised: bool,
}

impl Around<'_> {
    /// Nothing.
    pub const PLAIN: Self = Self {
        link: None,
        opacity: 1.0,
        is_raised: false,
    };
}

/// One line of what stands in lines.
#[derive(Clone, Debug, Default)]
pub(super) struct Line<'a> {
    pub items: Vec<Item<'a>>,
    /// Whether the page says that it ends here.
    pub is_ended: bool,
}

impl Item<'_> {
    /// Whether it is in something that is written from right to left.
    fn is_back(&self) -> bool {
        match self {
            Self::Letters(own) => own.text.style.is("direction", "rtl"),
            Self::Box(own) => own.style.is("direction", "rtl"),
            Self::Break => false,
        }
    }

    fn rect(&self) -> Option<Rect> {
        match self {
            Self::Letters(own) => Some(own.slice.rect),
            Self::Box(own) => Some(own.rect),
            Self::Break => None,
        }
    }
}

/// Whether an element in a line is only there for how its letters look.
fn is_plain(own: &Element) -> bool {
    let style = &own.style;
    let sides = [
        "padding-left",
        "padding-right",
        "margin-left",
        "margin-right",
    ];
    let room: f64 = sides.iter().map(|side| style.number(side).abs()).sum();
    style.is("display", "inline")
        && own.extra.svg.is_none()
        && own.extra.picture.is_none()
        && own.extra.value.is_none()
        && own.extra.shown == Shown::Layers
        && own.extra.way.is_none()
        && room < 1.0
        && !is_seen(style)
        && (matches!(style.get("vertical-align"), "baseline" | "" | "middle")
            || own.elements().all(is_plain))
}

/// Whether an element in a line stands above or below it.
fn is_raised(own: &Element) -> bool {
    let is_moved = own.style.is("position", "relative")
        && ["top", "bottom"]
            .iter()
            .any(|side| !own.said(side).is_empty());
    is_moved || !matches!(own.style.get("vertical-align"), "baseline" | "")
}

/// Whether the box of something can be seen.
fn is_seen(style: &Style) -> bool {
    let has_color = style.color("background-color").is_some_and(|own| own.a > 0);
    let is_letters = style.is("background-clip", "text");
    ((has_color || !matches!(style.get("background-image"), "none" | "")) && !is_letters)
        || style.borders().iter().any(|own| *own > 0.0)
        || !matches!(style.get("box-shadow"), "none" | "")
        || !matches!(style.get("filter"), "none" | "")
}

/// How much of an element is on each line that it goes over, with its box there.
/// One that isn't broken up stays as it is.
fn parts(own: &Element) -> Vec<Cow<'_, Element>> {
    let bands = bands(own);
    if bands.len() < 2 || !own.style.is("display", "inline") {
        return vec![Cow::Borrowed(own)];
    }
    let last = bands.len() - 1;
    let is_whole = own.style.is("box-decoration-break", "clone");
    let parts = bands.iter().enumerate().filter_map(|(at, band)| {
        let ends = (is_whole || at == 0, is_whole || at == last);
        part(own, band, ends).map(Cow::Owned)
    });
    parts.collect()
}

/// The part of an element that is on one line. Only the first and the last one
/// have the sides of those `ends`.
fn part(own: &Element, line: &Rect, ends: (bool, bool)) -> Option<Element> {
    let is_here = |rect: &Rect| {
        let middle = rect.y + rect.h / 2.0;
        middle > line.y && middle < line.bottom()
    };
    let mut kids = Vec::new();
    // How high its box is follows from its own letters, and how wide it is from
    // everything in it.
    let (mut letters, mut others): (Option<Rect>, Option<Rect>) = (None, None);
    let add = |to: &mut Option<Rect>, rect: &Rect| {
        *to = Some(to.map_or(*rect, |own| own.union(rect)));
    };
    for kid in &own.kids {
        match kid {
            Kid::Element(kid) => {
                for kid in parts(kid) {
                    if is_here(&kid.rect) {
                        let (left, right) = (
                            kid.style.number("margin-left"),
                            kid.style.number("margin-right"),
                        );
                        let rect = kid.rect;
                        let rect = Rect::new(rect.x - left, rect.y, rect.w + left + right, rect.h);
                        // What has a place of its own takes no room in a line.
                        if !kid.style.is_free() {
                            add(&mut others, &rect);
                        }
                        kids.push(Kid::Element(kid.into_owned()));
                    }
                }
            }
            Kid::Text(text) => {
                let mut text = text.clone();
                text.slices.retain(|own| is_here(&own.rect));
                for slice in &text.slices {
                    add(&mut letters, &slice.rect);
                }
                if !text.slices.is_empty() {
                    kids.push(Kid::Text(text));
                }
            }
        }
    }
    let high = letters.or(others)?;
    let wide = others.map_or(high, |own| own.union(&high));
    let is_back = own.style.is("direction", "rtl");
    let (left, right) = if is_back { (ends.1, ends.0) } else { ends };
    let mut style = own.style.clone();
    if !left {
        style = style.without("left");
    }
    if !right {
        style = style.without("right");
    }
    let (border, padding) = (style.borders(), style.padding());
    let side = |at: usize| border[at] + padding[at];
    let rect = Rect::new(
        wide.x - side(3),
        high.y - side(0),
        wide.w + side(1) + side(3),
        high.h + side(0) + side(2),
    );
    Some(Element {
        rect,
        whole: own.whole.or(Some(own.rect)),
        style,
        kids,
        ..own.clone()
    })
}

/// The lines that an element in a line goes over, from the top down.
fn bands(own: &Element) -> Vec<Rect> {
    let mut bands: Vec<Rect> = Vec::new();
    own.walk(&mut |one| {
        let texts = one.kids.iter().filter_map(|kid| match kid {
            Kid::Text(own) => Some(own),
            Kid::Element(_) => None,
        });
        for slice in texts.flat_map(|own| &own.slices) {
            let rect = slice.rect;
            match bands.iter_mut().find(|band| overlap(band, &rect) > 0.4) {
                Some(band) => *band = band.union(&rect),
                None => bands.push(rect),
            }
        }
    });
    bands.sort_by(|a, b| a.y.total_cmp(&b.y));
    bands
}

/// How much of the lower of two boxes is beside the other, from top to
/// bottom.
fn overlap(a: &Rect, b: &Rect) -> f64 {
    let both = a.bottom().min(b.bottom()) - a.y.max(b.y);
    both / a.h.min(b.h).max(1e-6)
}

/// What stands in lines, and what is only written among it: that has a place
/// of its own, or floats.
#[derive(Default)]
pub(super) struct Gathered<'a> {
    pub items: Vec<Item<'a>>,
    pub apart: Vec<&'a Element>,
}

/// Puts what stands in lines in order, through elements that only say how
/// letters look.
pub(super) fn gather<'a>(kids: &'a [Kid], around: Around<'a>, all: &mut Gathered<'a>) {
    for kid in kids {
        let to = &mut all.items;
        match kid {
            Kid::Element(own) if own.style.is_free() || !own.style.is("float", "none") => {
                all.apart.push(own);
            }
            Kid::Text(text) => to.extend(text.slices.iter().map(|slice| {
                Item::Letters(Letters {
                    text,
                    slice: *slice,
                    link: around.link,
                    opacity: around.opacity,
                    is_raised: around.is_raised,
                })
            })),
            Kid::Element(own) if own.tag == "br" => to.push(Item::Break),
            Kid::Element(own) if is_plain(own) => {
                let address = own.attribute("href").filter(|_| own.tag == "a");
                let faded: f64 = own.style.get("opacity").parse().unwrap_or(1.0);
                let around = Around {
                    link: address.or(around.link),
                    opacity: around.opacity * faded,
                    is_raised: around.is_raised || is_raised(own),
                };
                gather(&own.kids, around, all);
            }
            Kid::Element(own) => {
                to.extend(
                    parts(own)
                        .into_iter()
                        .map(|own| Item::Box(own.into_owned())),
                );
            }
        }
    }
}

/// Sorts what stands in lines into them.
pub(super) fn lines(items: Vec<Item<'_>>) -> Vec<Line<'_>> {
    let mut lines: Vec<Line<'_>> = vec![Line::default()];
    let mut band: Option<Rect> = None;
    for item in items {
        let Some(line) = lines.last_mut() else { break };
        let Some(rect) = item.rect() else {
            line.is_ended = true;
            band = None;
            lines.push(Line::default());
            continue;
        };
        let is_break = |letters: &Letters<'_>| {
            let units = &letters.text.shown[letters.slice.start..letters.slice.end];
            keeps_spaces(&letters.text.style) && units == [0x0A]
        };
        if matches!(&item, Item::Letters(own) if is_break(own)) {
            line.is_ended = true;
            band = None;
            lines.push(Line::default());
            continue;
        }
        // Lines may be closer than they are high, and then the next one starts
        // where this one did.
        let is_beside = band.is_none_or(|band| {
            let goes_on = if item.is_back() {
                rect.right() < band.x + rect.w.max(1.0) + 1.0
            } else {
                rect.x > band.right() - rect.w.max(1.0) - 1.0
            };
            let both = overlap(&band, &rect);
            both > 0.9 || (both > 0.3 && goes_on)
        });
        if is_beside {
            band = Some(band.map_or(rect, |band| band.union(&rect)));
            line.items.push(item);
        } else {
            band = Some(rect);
            lines.push(Line {
                items: vec![item],
                is_ended: false,
            });
        }
    }
    while lines.last().is_some_and(|line| line.items.is_empty()) {
        lines.pop();
    }
    lines
}

impl<'a> Line<'a> {
    /// Its letters, when it has nothing else.
    pub fn letters(&self) -> Option<Vec<Letters<'a>>> {
        self.items
            .iter()
            .map(|item| match item {
                Item::Letters(own) => Some(*own),
                _ => None,
            })
            .collect()
    }

    /// Whether one of its boxes stands between two places.
    pub fn parts(&self, one: &Rect, other: &Rect) -> bool {
        let (from, to) = (
            one.right().min(other.right()) - 1.0,
            one.x.max(other.x) + 1.0,
        );
        let is_between = |rect: &Rect| rect.x >= from && rect.right() <= to;
        self.items
            .iter()
            .any(|item| matches!(item, Item::Box(own) if is_between(&own.rect)))
    }

    pub fn rect(&self) -> Rect {
        let rects = self.items.iter().filter_map(Item::rect);
        rects.reduce(|all, own| all.union(&own)).unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "lines_tests.rs"]
mod tests;
