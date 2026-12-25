//
//  Zoba
//  order.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The order in which a browser paints a page.
//!
//! Browsers number the layers of a page, and all that flows in one has its
//! number. Within that, boxes are painted before what floats, and that before
//! words. What lies under a layer's content with `z-index: -1` comes between
//! that and its ground. Afterwards everything has a number of its own, and
//! what has a higher one lies on top.

use std::collections::HashMap;

use crate::tree::{Element, Kid, Shown};

/// How far apart the numbers of two parts are. What is made of one of them has
/// room between them.
pub(crate) const ROOM: i64 = 32;

/// When something is painted: with which layer, whether before or after what
/// lies under the content of that, how deep that is in others, and how much of
/// it comes first.
type Place = (i64, bool, i64, usize);

/// What there is in a layer, by when it is painted.
#[derive(Default)]
struct Steps {
    boxes: Vec<i64>,
    floats: Vec<i64>,
    words: Vec<i64>,
}

impl Steps {
    fn all(self) -> impl Iterator<Item = i64> {
        let own = self.boxes.into_iter();
        own.chain(self.floats).chain(self.words)
    }
}

/// While it works, the parts of the page are numbered as they are written.
struct Sorter {
    /// The number of the browser's layer that each part belongs to.
    layers: Vec<i64>,
    /// The last layer under the content of another, by the number of that.
    under: HashMap<i64, i64>,
    places: Vec<Place>,
}

/// Gives every part of a page a number: the higher, the later it is painted.
pub(crate) fn sort(root: &mut Element) {
    let mut layers = Vec::new();
    each(root, &mut |own| {
        let nth = nth_of(layers.len());
        layers.push(std::mem::replace(own, nth));
    });
    let mut sorter = Sorter {
        places: vec![Place::default(); layers.len()],
        under: HashMap::new(),
        layers,
    };
    sorter.look_under(root, None, &mut Vec::new());
    sorter.layer(root, 0);
    let mut order: Vec<usize> = (0..sorter.places.len()).collect();
    order.sort_by_key(|at| sorter.places[*at]);
    let mut paints = vec![0; order.len()];
    for (nth, at) in order.into_iter().enumerate() {
        paints[at] = nth_of(nth) * ROOM;
    }
    each(root, &mut |own| *own = paints[place_of(*own)]);
}

fn nth_of(place: usize) -> i64 {
    i64::try_from(place).unwrap_or(i64::MAX)
}

fn place_of(nth: i64) -> usize {
    usize::try_from(nth).unwrap_or(0)
}

/// Goes over the numbers of all parts, as they are written.
fn each(own: &mut Element, look: &mut impl FnMut(&mut i64)) {
    look(&mut own.paint);
    for kid in &mut own.kids {
        match kid {
            Kid::Element(own) => each(own, look),
            Kid::Text(own) => look(&mut own.paint),
        }
    }
}

/// Whether what is in something is painted one after another, each with all
/// that it holds.
fn is_spread(own: &Element) -> bool {
    let display = own.style.get("display");
    display.contains("flex") || display.contains("grid")
}

/// Whether something only hides what sticks out of it. Browsers give that a
/// number too, but paint it with what is around it.
fn is_flowing(own: &Element) -> bool {
    let is = |name: &str, usual: &[&str]| usual.contains(&own.style.get(name));
    let cuts = |name: &str| is(name, &["visible", "hidden", "clip"]);
    own.style.clips()
        && cuts("overflow-x")
        && cuts("overflow-y")
        && own.extra.way.is_none()
        && is("position", &["static"])
        && is("opacity", &["1", ""])
        && is("mix-blend-mode", &["normal", ""])
        && ["filter", "backdrop-filter", "mask-image", "clip-path"]
            .into_iter()
            .all(|name| is(name, &["none", ""]))
}

impl Sorter {
    fn number(&self, own: &Element) -> i64 {
        self.layers[place_of(own.paint)]
    }

    /// Whether something is painted for itself, and not with what it is in.
    fn is_layer(&self, own: &Element, holder: &Element) -> bool {
        self.number(own) != self.number(holder) && !is_flowing(own)
    }

    /// Finds the layers that lie under the content of the one they are in.
    /// Gives the highest number in something. `around` has those of the layers
    /// around it.
    fn look_under(
        &mut self,
        own: &Element,
        holder: Option<&Element>,
        around: &mut Vec<i64>,
    ) -> i64 {
        let number = self.number(own);
        let is_layer = holder.is_none_or(|holder| self.is_layer(own, holder));
        if is_layer {
            around.push(number);
        }
        let mut highest = number;
        for kid in own.elements() {
            highest = highest.max(self.look_under(kid, Some(own), around));
        }
        if is_layer {
            around.pop();
            let is_placed = !own.style.is("position", "static") || holder.is_some_and(is_spread);
            // Those that don't keep their layers to themselves come later than
            // these.
            let over = around.iter().copied().filter(|own| *own < number).max();
            if let Some(over) = over.filter(|_| is_placed && own.style.number("z-index") < 0.0) {
                let last = self.under.entry(over).or_insert(highest);
                *last = highest.max(*last);
            }
        }
        highest
    }

    /// Goes over a layer, and those in it.
    fn layer(&mut self, own: &Element, deep: i64) {
        let number = self.number(own);
        self.places[place_of(own.paint)] = (number, false, -deep, 0);
        let (mut steps, mut inner) = (Steps::default(), Vec::new());
        self.content(own, &mut steps, &mut inner);
        let after = self.under.get(&number).copied().unwrap_or(number);
        for (nth, at) in steps.all().enumerate() {
            self.places[place_of(at)] = (after, true, -deep, nth);
        }
        for own in inner {
            self.layer(own, deep + 1);
        }
    }

    /// Sorts what is in something, and gathers the layers in it.
    fn content<'a>(&self, own: &'a Element, to: &mut Steps, inner: &mut Vec<&'a Element>) {
        let is_spread = is_spread(own);
        for kid in &own.kids {
            let kid = match kid {
                Kid::Text(text) => {
                    to.words.push(text.paint);
                    continue;
                }
                Kid::Element(kid) => kid,
            };
            if self.is_layer(kid, own) {
                inner.push(kid);
                continue;
            }
            let extra = &kid.extra;
            let is_picture =
                extra.picture.is_some() || extra.svg.is_some() || extra.shown != Shown::Layers;
            let is_float = !kid.style.is("float", "none");
            let is_inline = kid.style.is_inline();
            let is_line = is_inline && kid.style.is("display", "inline");
            if is_float || is_spread || (is_inline && !is_line) {
                let mut steps = Steps::default();
                self.content(kid, &mut steps, inner);
                let to = if is_float {
                    &mut to.floats
                } else {
                    &mut to.words
                };
                to.push(kid.paint);
                to.extend(steps.all());
                continue;
            }
            if is_line || is_picture {
                to.words.push(kid.paint);
            } else {
                to.boxes.push(kid.paint);
            }
            self.content(kid, to, inner);
        }
    }
}

#[cfg(test)]
#[path = "order_tests.rs"]
mod tests;
