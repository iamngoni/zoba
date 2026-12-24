//
//  Zoba
//  drawing.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A new layer, drawn from one corner to the other.
//!
//! ⇧ makes it as wide as it is high, ⌥ starts at its middle, and ⌃ keeps it
//! from catching on anything. Somebody who only clicks gets the usual size.

use serde_json::{Value as Json, json};
use zoba_doc::{Draft, EditError, Rect};
use zoba_file::{JsonMap, Path};
use zoba_view::Views;

use super::{
    between,
    moving::{CATCH, around},
    neat, round,
};
use crate::{
    event::Keys,
    hand::{Base, Hand, STILL},
    landing::{Cargo, Landing},
    snap::{Caught, Spots, snap},
    tool::{Shape, Tool},
    typing::Typing,
};

pub(crate) struct Drawing {
    base: Base,
    tool: Tool,
    /// What it goes into, and where in it.
    landing: Landing,
    /// Where the button went down on the canvas.
    down: (f64, f64),
    /// Where it starts, in the space it goes into.
    from: (f64, f64),
    /// Whether it is more than a click.
    is_drawn: bool,
    made: Option<Path>,
}

impl Drawing {
    pub fn new(hand: &Hand, at: (f64, f64)) -> Self {
        let base = hand.base();
        let mut cargo = Cargo::default();
        if let Tool::Put(ready) = &hand.tool {
            cargo.size = ready.needs();
        }
        let page = hand.camera.page(at);
        let landing = Landing::at(&base.view, hand.page, page, &cargo);
        let mut own = Self {
            tool: hand.tool.clone(),
            base,
            down: at,
            from: (0.0, 0.0),
            landing,
            is_drawn: false,
            made: None,
        };
        own.from = own.place(hand, at).0;
        own
    }

    /// Where a point of the canvas is in what it goes into, once it has caught
    /// on what is there.
    fn place(&self, hand: &Hand, at: (f64, f64)) -> ((f64, f64), Vec<Caught>) {
        let (mut x, mut y) = hand.camera.page(at);
        let back = self.landing.way.back().unwrap_or_default();
        let mut marks = Vec::new();
        let mut is_caught = (false, false);
        // What is ready is held by its middle, and its sides catch.
        let (spots, size) = match &self.tool {
            Tool::Put(ready) => (Spots::ALL, ready.size_in(self.landing.room)),
            _ => (Spots::START, (0.0, 0.0)),
        };
        let (half_w, half_h) = (size.0 / 2.0, size.1 / 2.0);
        (x, y) = (x - half_w, y - half_h);
        let spot = Rect::new(x, y, size.0, size.1);
        if !self.landing.flows && !hand.keys.control {
            let around = around(hand, &self.base.view, Some(&self.landing.into), |_| false);
            let snapped = snap(&spot, &spots, &around, CATCH / hand.camera.zoom);
            (x, y) = (x + snapped.by.0, y + snapped.by.1);
            is_caught = snapped.is_caught;
            marks = snapped.marks;
        }
        let (x, y) = back.apply(x, y);
        let whole = |at: f64, is_caught: bool| {
            if is_caught || hand.keys.control {
                at
            } else {
                at.round()
            }
        };
        ((whole(x, is_caught.0), whole(y, is_caught.1)), marks)
    }

    pub fn moved(&mut self, hand: &mut Hand, to: (f64, f64)) {
        let far = (to.0 - self.down.0).hypot(to.1 - self.down.1);
        self.is_drawn |= far >= STILL;
        if !self.is_drawn || matches!(self.tool, Tool::Put(_)) {
            return;
        }
        let (to, marks) = self.place(hand, to);
        hand.shows.caught = marks;
        let (from, to) = self.ends(to, hand.keys);
        self.make(hand, from, to);
        if self.landing.into.as_id() != Some(hand.page) {
            hand.shows.into = Some(self.landing.into.clone());
        }
    }

    /// Its two corners, or the ends of a line.
    fn ends(&self, to: (f64, f64), keys: Keys) -> ((f64, f64), (f64, f64)) {
        let from = self.from;
        let (mut w, mut h) = (to.0 - from.0, to.1 - from.1);
        if keys.shift {
            if self.tool == Tool::Draw(Shape::Line) {
                // Every eighth of a turn.
                let eighth = std::f64::consts::FRAC_PI_4;
                let angle = (h.atan2(w) / eighth).round() * eighth;
                let length = w.hypot(h);
                (w, h) = (
                    (length * angle.cos()).round(),
                    (length * angle.sin()).round(),
                );
            } else {
                let side = w.abs().max(h.abs());
                (w, h) = (side.copysign(w), side.copysign(h));
            }
        }
        let start = if keys.alt {
            (from.0 - w, from.1 - h)
        } else {
            from
        };
        (start, (from.0 + w, from.1 + h))
    }

    /// Shows the layer between two points.
    fn make(&mut self, hand: &mut Hand, from: (f64, f64), to: (f64, f64)) {
        let made = hand.attempt(&self.base, |draft, _| self.insert(draft, from, to));
        self.made = made.ok();
        hand.picked = self.made.clone().into_iter().collect();
    }

    fn insert(
        &self,
        draft: &mut Draft,
        from: (f64, f64),
        to: (f64, f64),
    ) -> Result<Path, EditError> {
        let area = between(from, to);
        let mut layer = match &self.tool {
            Tool::Put(ready) => ready.layer(draft, ready.size_in(self.landing.room)),
            Tool::Draw(shape) => shape.layer(),
            _ => JsonMap::new(),
        };
        if !self.landing.flows {
            layer.insert("x".into(), neat(area.x));
            layer.insert("y".into(), neat(area.y));
        }
        let shape = match self.tool {
            Tool::Draw(shape) => Some(shape),
            _ => None,
        };
        match shape {
            None => {}
            Some(Shape::Text) => {
                // A click makes text that is as wide as its words.
                if self.is_drawn {
                    layer.insert("w".into(), neat(area.w.max(1.0)));
                }
            }
            Some(Shape::Line) => {
                let [ax, ay, bx, by] = [
                    from.0 - area.x,
                    from.1 - area.y,
                    to.0 - area.x,
                    to.1 - area.y,
                ]
                .map(round);
                layer.insert("d".into(), json!(format!("M{ax} {ay}L{bx} {by}")));
                layer.insert("w".into(), neat(area.w));
                layer.insert("h".into(), neat(area.h));
            }
            Some(Shape::Note) => {
                layer.insert("w".into(), neat(area.w.max(1.0)));
            }
            Some(_) => {
                layer.insert("w".into(), neat(area.w.max(1.0)));
                layer.insert("h".into(), neat(area.h.max(1.0)));
            }
        }
        let into = &self.landing.into;
        let id = draft.insert_json(into, self.landing.at, &Json::Object(layer))?;
        if let Tool::Put(ready) = &self.tool {
            let views = Views::new(self.base.view.studio());
            ready.shrink(draft, &views, id, ready.size_in(self.landing.room))?;
        }
        if shape == Some(Shape::Frame) && self.is_drawn && !self.landing.flows {
            self.gather(draft, &id.into(), &area)?;
        }
        Ok(id.into())
    }

    /// A frame drawn around layers takes them in.
    fn gather(&self, draft: &mut Draft, frame: &Path, area: &Rect) -> Result<(), EditError> {
        let view = &self.base.view;
        let into = &self.landing.into;
        let mut inside: Vec<(Path, f64, f64)> = Vec::new();
        let mut look = |node: &zoba_doc::Node| {
            let is_in = node.bounds().union(area) == *area && !node.locked;
            let is_placed = node.pin == zoba_file::Pin::TOP_LEFT;
            if is_in && is_placed && node.path.as_id().is_some() {
                inside.push((node.path.clone(), node.x - area.x, node.y - area.y));
            }
        };
        if let Some(laid) = view.holder(into) {
            if let Some(placed) = laid.find(into) {
                placed.node.children.iter().for_each(&mut look);
            }
        } else {
            for laid in view.page(into.first()) {
                look(&laid.node);
            }
        }
        for (path, x, y) in inside {
            draft.move_to(&path, frame, zoba_doc::At::End)?;
            let mut keys = JsonMap::new();
            keys.insert("x".into(), neat(x));
            keys.insert("y".into(), neat(y));
            draft.update(&path, &keys)?;
        }
        Ok(())
    }

    pub fn end(mut self, hand: &mut Hand) {
        if self.made.is_none() {
            let (w, h) = match &self.tool {
                Tool::Put(ready) => ready.size_in(self.landing.room),
                Tool::Draw(shape) => shape.usual_size(),
                _ => return,
            };
            let from = self.from;
            self.make(hand, from, (from.0 + w, from.1 + h));
        }
        let what = match &self.tool {
            Tool::Put(ready) => format!("Added {}", ready.name),
            Tool::Draw(shape) => format!("Drew {}", shape.name()),
            _ => return,
        };
        let is_text = matches!(self.tool, Tool::Draw(Shape::Text | Shape::Note));
        hand.tool = Tool::Move;
        let made = self.made.filter(|_| is_text);
        let group = made.is_some().then(Typing::group);
        hand.keep(what, group.clone());
        if let (Some(path), Some(group)) = (made, group) {
            // What was made for words is ready for them.
            let goes_when_empty = self.tool == Tool::Draw(Shape::Text);
            hand.typing = Some(Typing::new(path, group, goes_when_empty));
        }
    }
}
