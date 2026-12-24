//
//  Zoba
//  testing.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Things several tests need.

use std::sync::{Arc, LazyLock};

use serde_json::Value as Json;
use zoba_doc::{
    Delta, Document, Draft, EditError, Removing,
    testing::{PAGE, design, path},
};
use zoba_draw::Stock;
use zoba_file::{Id, JsonMap, Path};
use zoba_view::{Placed, Studio, View, Views};

use crate::{Button, Deed, Hand, Keys, Press};

/// One studio for all tests, because each has a thread for every core.
static STUDIO: LazyLock<Studio> = LazyLock::new(|| Studio::with(Stock::default()).unwrap());

pub(crate) fn studio() -> Studio {
    STUDIO.clone()
}

pub(crate) fn page() -> Id {
    PAGE.parse().unwrap()
}

/// A design with these layers on its page, looked at.
pub(crate) fn view(layers: &[Json]) -> Arc<View> {
    Views::new(&studio()).of(&design(layers))
}

/// A design and a hand on it. What the hand does ends up in the design, the
/// way it would in the app.
pub(crate) struct Table {
    pub hand: Hand,
    pub doc: Document,
    pub revision: u64,
    /// What was done, one line for each change.
    pub made: Vec<String>,
    /// Where comments were left.
    pub comments: Vec<(String, f64, f64)>,
    pub refused: Vec<String>,
    /// What the window should do.
    pub asked: Vec<String>,
    /// What it should say.
    pub told: Vec<String>,
}

/// How much two pictures differ: the share of what could be different.
#[expect(
    clippy::cast_precision_loss,
    reason = "no picture here has that many pixels"
)]
pub(crate) fn difference(one: &[u8], other: &[u8]) -> f64 {
    assert_eq!(one.len(), other.len());
    let sum: u64 = one
        .iter()
        .zip(other)
        .map(|(one, other)| u64::from(one.abs_diff(*other)))
        .sum();
    sum as f64 / (one.len() as f64 * 255.0)
}

impl Table {
    pub fn new(layers: &[Json]) -> Self {
        let doc = design(layers);
        let mut hand = Hand::new(&studio(), 1, &doc);
        hand.resize((1000.0, 800.0));
        Self {
            hand,
            doc,
            revision: 1,
            made: Vec::new(),
            comments: Vec::new(),
            refused: Vec::new(),
            asked: Vec::new(),
            told: Vec::new(),
        }
    }

    /// Takes in what the hand has done.
    pub fn take_in(&mut self) {
        for deed in self.hand.deeds() {
            match deed {
                Deed::Edit(made) => {
                    let delta = Delta::between(&made.from.1, &made.doc);
                    assert!(!delta.is_empty(), "{} changes nothing", made.what);
                    self.doc = delta.apply(&self.doc, Removing::Always).doc;
                    self.revision += 1;
                    self.made.push(made.what.to_string());
                }
                Deed::Comment { on, x, y } => self.comments.push((on.to_string(), x, y)),
                Deed::Refused(why) => self.refused.push(why),
                Deed::Told(what) => self.told.push(what),
                Deed::Read(id) => self.asked.push(format!("read {id}")),
                Deed::Name(id) => self.asked.push(format!("name {id}")),
            }
        }
        self.hand.meet(self.revision, &self.doc);
    }

    /// Somebody else changes the design.
    pub fn edit(&mut self, change: impl FnOnce(&mut Draft) -> Result<(), EditError>) {
        let mut draft = Draft::new(&self.doc);
        change(&mut draft).unwrap();
        self.doc = draft.finish().0;
        self.revision += 1;
        self.hand.meet(self.revision, &self.doc);
    }

    pub fn zoom(&mut self, zoom: f64) {
        self.hand.zoom(zoom, (0.0, 0.0));
    }

    /// Presses and moves, without letting go.
    pub fn start(&mut self, from: (f64, f64), to: (f64, f64), keys: Keys) {
        self.hand.point(from, keys);
        self.hand.press(Press {
            at: from,
            clicks: 1,
            keys,
            ..Press::default()
        });
        for step in 1..=4 {
            let share = f64::from(step) / 4.0;
            let at = (
                from.0 + (to.0 - from.0) * share,
                from.1 + (to.1 - from.1) * share,
            );
            self.hand.drag(at, keys);
        }
    }

    pub fn finish(&mut self, at: (f64, f64), keys: Keys) {
        self.hand.release(at, keys);
        self.take_in();
    }

    pub fn drag(&mut self, from: (f64, f64), to: (f64, f64)) {
        self.drag_with(from, to, Keys::default());
    }

    pub fn drag_with(&mut self, from: (f64, f64), to: (f64, f64), keys: Keys) {
        self.start(from, to, keys);
        self.finish(to, keys);
    }

    pub fn click(&mut self, at: (f64, f64)) {
        self.clicks(at, 1, Keys::default());
    }

    pub fn clicks(&mut self, at: (f64, f64), times: usize, keys: Keys) {
        for clicks in 1..=times {
            self.hand.press(Press {
                at,
                clicks,
                keys,
                ..Press::default()
            });
            self.finish(at, keys);
        }
    }

    pub fn right_click(&mut self, at: (f64, f64)) {
        self.hand.press(Press {
            at,
            clicks: 1,
            button: Button::Right,
            ..Press::default()
        });
        self.finish(at, Keys::default());
    }

    pub fn pick(&mut self, layers: &[&str]) {
        self.hand.pick(layers.iter().map(|own| path(own)).collect());
    }

    pub fn picked(&self) -> Vec<String> {
        self.hand.picked().iter().map(Path::to_string).collect()
    }

    fn look<T>(&self, id: &str, look: impl FnOnce(Placed<'_>) -> T) -> T {
        let own = path(id);
        let laid = self.hand.view().holder(&own).unwrap();
        look(laid.find(&own).unwrap())
    }

    /// The pixels of the page's top left corner, two for each unit, as the
    /// hand shows it.
    pub fn pixels(&self, w: u16, h: u16) -> Vec<u8> {
        let (w, h) = (i32::from(w) * 2, i32::from(h) * 2);
        let mut surface = skia_safe::surfaces::raster_n32_premul((w, h)).unwrap();
        let canvas = surface.canvas();
        canvas.clear(skia_safe::Color::WHITE);
        canvas.scale((2.0, 2.0));
        let mut artist = zoba_draw::Artist::new(studio().stock());
        let look = zoba_draw::Look {
            snap: false,
            ..zoba_draw::Look::default()
        };
        for laid in self.hand.view().page(self.hand.page()) {
            artist.draw(canvas, &laid.node, &look);
        }
        let pixmap = surface.peek_pixels().unwrap();
        pixmap.bytes().unwrap().to_vec()
    }

    /// The box around a layer on the page, as the hand shows it.
    pub fn place(&self, id: &str) -> [f64; 4] {
        let bounds = self.look(id, |placed| placed.bounds());
        [bounds.x, bounds.y, bounds.w, bounds.h].map(crate::drag::round)
    }

    pub fn at(&self, id: &str) -> (f64, f64) {
        let [x, y, ..] = self.place(id);
        (x, y)
    }

    pub fn corners(&self, id: &str) -> [(f64, f64); 4] {
        self.look(id, |placed| placed.corners())
            .map(|(x, y)| (crate::drag::round(x), crate::drag::round(y)))
    }

    /// What is in a layer, in the order it is shown in.
    pub fn order(&self, id: &str) -> Vec<String> {
        self.look(id, |placed| {
            placed
                .children()
                .map(|child| child.node.path.to_string())
                .collect()
        })
    }

    pub fn doc_order(&self, id: &str) -> Vec<String> {
        self.doc
            .children(&path(id))
            .iter()
            .map(Id::to_string)
            .collect()
    }

    pub fn parent(&self, id: &str) -> String {
        self.doc.layer(path(id).first()).unwrap().parent.to_string()
    }

    /// A layer the way the file has it.
    pub fn keys(&self, id: &str) -> JsonMap {
        self.doc.layer(path(id).first()).unwrap().to_json()
    }
}
