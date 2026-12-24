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
use zoba_file::JsonMap;

/// What a hand can do with the canvas.
#[derive(Clone, Debug, PartialEq)]
pub enum Tool {
    /// Selects layers, moves them and changes their size.
    Move,
    /// Moves the page.
    Hand,
    /// Draws a new layer.
    Draw(Shape),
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

/// Something that is ready to be put on a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Ready {
    /// The layer.
    pub layer: JsonMap,
    /// How big it is.
    pub size: (f64, f64),
    /// What to call it.
    pub name: Arc<str>,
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
