//
//  Zoba
//  tool.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The tools a hand can take.

use std::sync::Arc;

use serde_json::{Value as Json, json};
use zoba_doc::{Draft, EditError};
use zoba_file::{Asset, Id, JsonMap, NotAPicture};
use zoba_view::Views;

/// What a hand can do with the canvas.
#[derive(Clone, Debug, PartialEq)]
pub enum Tool {
    /// Selects layers, moves them and changes their size.
    Move,
    /// Moves the page.
    Hand,
    /// Draws a new layer.
    Draw(Shape),
    /// Draws a path point by point.
    Pen,
    /// Draws a path the way the pointer goes.
    Pencil,
    /// Puts something that is ready, such as an icon or a component, where
    /// one clicks.
    Put(Arc<Ready>),
    /// Leaves a comment.
    Comment,
}

/// A kind of layer that can be drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shape {
    /// A frame, to put other layers in.
    Frame,
    /// A rectangle.
    Rect,
    /// An ellipse.
    Ellipse,
    /// A polygon.
    Polygon,
    /// A straight line.
    Line,
    /// Words.
    Text,
    /// A sticky note.
    Note,
    /// A live web page.
    Web,
}

/// Something that is ready to be put on a page: an icon, a component, a
/// picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Ready {
    /// What to call it.
    pub name: Arc<str>,
    layer: JsonMap,
    /// How big it is.
    pub size: (f64, f64),
    /// Pictures and scripts that it needs.
    assets: Vec<Asset>,
    /// Whether it gets smaller to fit in what it is put in.
    shrinks: Shrinks,
}

/// How something gets smaller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shrinks {
    /// It stays as large as it is.
    No,
    /// Its width and height change.
    Box,
    /// Everything in it gets smaller.
    Whole,
}

impl Ready {
    /// A layer that is ready. How big it is can be found with
    /// [`crate::Hand::size_of`].
    #[must_use]
    pub fn new(name: &str, layer: JsonMap, size: (f64, f64)) -> Self {
        Self {
            name: name.into(),
            layer,
            size,
            assets: Vec::new(),
            shrinks: Shrinks::No,
        }
    }

    /// A drawing that is made of layers. It gets smaller as a picture does,
    /// with everything in it.
    #[must_use]
    pub fn drawing(name: &str, layer: JsonMap, size: (f64, f64), assets: Vec<Asset>) -> Self {
        Self {
            assets,
            shrinks: Shrinks::Whole,
            ..Self::new(name, layer, size)
        }
    }

    /// The same, with a picture or script that it refers to.
    #[must_use]
    pub fn with(mut self, asset: Asset) -> Self {
        self.assets.push(asset);
        self
    }

    /// A picture, as large as it is. One that is wider or higher than `most`
    /// is made smaller, and a drawing that doesn't say how large it is gets
    /// the size it would have in a browser.
    ///
    /// # Errors
    ///
    /// Says when it isn't one that a design can have.
    pub fn picture(name: &str, bytes: Vec<u8>, most: f64) -> Result<Self, NotAPicture> {
        let asset = Asset::from_picture(name, bytes)?;
        let (w, h) = asset.size.unwrap_or((300, 150));
        let (w, h) = (f64::from(w), f64::from(h));
        let share = (most / w.max(h).max(1.0)).min(1.0);
        let size = ((w * share).round().max(1.0), (h * share).round().max(1.0));
        let layer = json!({
            "type": "rect", "name": name, "w": size.0, "h": size.1,
            "fill": {"paint": "image", "asset": asset.id.as_str()},
        });
        let layer = match layer {
            Json::Object(map) => map,
            _ => JsonMap::new(),
        };
        let mut own = Self::new(name, layer, size).with(asset);
        own.shrinks = Shrinks::Box;
        Ok(own)
    }

    /// What kind of layer it is, as designs say it.
    #[must_use]
    pub fn kind(&self) -> &str {
        let kind = self.layer.get("type").and_then(Json::as_str);
        kind.unwrap_or_default()
    }

    /// How big what it goes into has to be at least.
    pub(crate) fn needs(&self) -> (f64, f64) {
        if self.shrinks == Shrinks::No {
            self.size
        } else {
            (0.0, 0.0)
        }
    }

    /// How big it is in something with this much room.
    pub(crate) fn size_in(&self, room: Option<(f64, f64)>) -> (f64, f64) {
        let (w, h) = self.size;
        match room.filter(|_| self.shrinks != Shrinks::No) {
            Some(room) => self.scaled((room.0 / w).min(room.1 / h).min(1.0)),
            None => self.size,
        }
    }

    /// How big it is when it is so many times as big. It never vanishes.
    pub(crate) fn scaled(&self, share: f64) -> (f64, f64) {
        let side = |own: f64| (own * share).round().max(1.0);
        (side(self.size.0), side(self.size.1))
    }

    /// The layer in a certain size, once the design has everything it needs.
    pub(crate) fn layer(&self, draft: &mut Draft, size: (f64, f64)) -> JsonMap {
        let mut layer = Json::Object(self.layer.clone());
        if self.shrinks == Shrinks::Box {
            layer["w"] = json!(size.0);
            layer["h"] = json!(size.1);
        }
        draft.stock(&mut layer, self.assets.iter().cloned());
        match layer {
            Json::Object(map) => map,
            _ => JsonMap::new(),
        }
    }

    /// Makes the layer it became smaller, if that takes more than another
    /// width and height.
    pub(crate) fn shrink(
        &self,
        draft: &mut Draft,
        views: &Views,
        id: Id,
        size: (f64, f64),
    ) -> Result<(), EditError> {
        let by = size.0 / self.size.0;
        if self.shrinks != Shrinks::Whole || (by - 1.0).abs() < 1e-6 {
            return Ok(());
        }
        views.scale(draft, &id.into(), by)
    }
}

impl Shape {
    /// What it is called.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Frame => "a frame",
            Self::Rect => "a rectangle",
            Self::Ellipse => "an ellipse",
            Self::Polygon => "a polygon",
            Self::Line => "a line",
            Self::Text => "text",
            Self::Note => "a note",
            Self::Web => "a web page",
        }
    }

    /// The layer it starts as.
    pub(crate) fn layer(self) -> JsonMap {
        let layer = match self {
            Self::Frame => json!({"type": "frame", "fill": "#FFFFFF", "clip": true}),
            Self::Rect => json!({"type": "rect", "fill": "#D9D9D9"}),
            Self::Ellipse => json!({"type": "ellipse", "fill": "#D9D9D9"}),
            Self::Polygon => json!({"type": "polygon", "sides": 3, "fill": "#D9D9D9"}),
            Self::Line => json!({
                "type": "path", "name": "Line", "d": "M0 0L1 0",
                "stroke": {"paint": "#000000", "width": 1, "align": "center"},
            }),
            Self::Text => json!({"type": "text", "text": ""}),
            Self::Note => json!({"type": "note", "text": ""}),
            Self::Web => json!({"type": "web", "url": "https://example.com"}),
        };
        match layer {
            Json::Object(map) => map,
            _ => JsonMap::new(),
        }
    }

    /// How big it is when somebody only clicks.
    pub(crate) const fn usual_size(self) -> (f64, f64) {
        match self {
            Self::Note => (240.0, 120.0),
            Self::Web => (1440.0, 900.0),
            _ => (100.0, 100.0),
        }
    }
}

#[cfg(test)]
#[path = "tool_tests.rs"]
mod tests;
