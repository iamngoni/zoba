//
//  Zoba
//  go.rs
//
//  Created by Ngonidzashe Mangudya on 02/01/2027.
//  Copyright (c) 2027 Codecraft Solutions.
//

//! Where a click on a layer leads while a page is played.

use serde_json::{Value as Json, json};

use crate::{
    Expected, Id, JsonMap, Theme, Value,
    json::{object, only},
    value::words,
};

words! {
    /// How one screen takes the place of another.
    Motion {
        /// At once.
        None = "none" | "instant",
        /// One becomes the other.
        Fade = "fade" | "dissolve",
        /// The new one pushes the old one away to the left.
        Push = "push" | "slide",
        /// The new one comes up from below.
        Up = "up" | "slide-up" | "sheet",
    }
}

/// What a click on a layer does.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Go {
    /// Shows a screen: a layer that lies directly on a page.
    To {
        /// The screen.
        screen: Id,
        /// Whether it lies over the one that is there, like a dialog.
        is_over: bool,
        /// How it comes.
        motion: Motion,
    },
    /// Goes back to where one came from.
    Back,
    /// Shows the screen after this one.
    Next {
        /// How it comes.
        motion: Motion,
    },
    /// Shows another variant of the use of a component that was clicked, or
    /// that is around what was clicked.
    Show(Theme),
}

const WANTED: &str = "a screen's ID, \"back\", \"next\", {\"to\":\"pay12345\",\"as\":\"over\",\"move\":\"up\"} or {\"show\":{\"state\":\"on\"}}";

impl Go {
    /// A screen, shown at once in place of the one that is there.
    #[must_use]
    pub const fn to(screen: Id) -> Self {
        Self::To {
            screen,
            is_over: false,
            motion: Motion::None,
        }
    }

    /// The screen it names.
    #[must_use]
    pub const fn screen(&self) -> Option<Id> {
        match self {
            Self::To { screen, .. } => Some(*screen),
            _ => None,
        }
    }

    /// The same, leading to another screen. One that names none stays as it is.
    #[must_use]
    pub fn leading_to(&self, to: Id) -> Self {
        let mut new = self.clone();
        if let Self::To { screen, .. } = &mut new {
            *screen = to;
        }
        new
    }

    pub(crate) fn from_json(json: &Json) -> Result<Self, Expected> {
        if json.is_string() {
            return Self::aimed(json, false, Motion::None);
        }
        let map = object(json, WANTED)?;
        if let Some(theme) = map.get("show") {
            only(map, &["show"])?;
            let theme = Theme::from_json(theme).map_err(|error| error.at("show"))?;
            if theme.0.is_empty() {
                return Err(Expected::new(WANTED, json));
            }
            return Ok(Self::Show(theme));
        }
        only(map, &["to", "as", "move"])?;
        let is_over = match map.get("as").map(|json| (json, json.as_str())) {
            None | Some((_, Some("screen"))) => false,
            Some((_, Some("over" | "overlay"))) => true,
            Some((json, _)) => return Err(Expected::new("\"screen\" or \"over\"", json).at("as")),
        };
        let motion = map.get("move").map(Motion::from_json).transpose();
        let motion = motion.map_err(|error| error.at("move"))?;
        let to = map.get("to").ok_or_else(|| Expected::missing("`to`"))?;
        Self::aimed(to, is_over, motion.unwrap_or(Motion::None)).map_err(|error| error.at("to"))
    }

    fn aimed(json: &Json, is_over: bool, motion: Motion) -> Result<Self, Expected> {
        match json.as_str() {
            Some("back") => Ok(Self::Back),
            Some("next") => Ok(Self::Next { motion }),
            Some(id) => id
                .parse()
                .map(|screen| Self::To {
                    screen,
                    is_over,
                    motion,
                })
                .map_err(|_| Expected::new(WANTED, json)),
            None => Err(Expected::new(WANTED, json)),
        }
    }

    pub(crate) fn to_json(&self) -> Json {
        let (to, is_over, motion) = match self {
            Self::To {
                screen,
                is_over,
                motion,
            } => (screen.as_str(), *is_over, *motion),
            Self::Back => ("back", false, Motion::None),
            Self::Next { motion } => ("next", false, *motion),
            Self::Show(theme) => return json!({"show": theme.to_json()}),
        };
        if !is_over && motion == Motion::None {
            return json!(to);
        }
        let mut map = JsonMap::new();
        map.insert("to".into(), json!(to));
        if is_over {
            map.insert("as".into(), json!("over"));
        }
        if motion != Motion::None {
            map.insert("move".into(), motion.to_json());
        }
        map.into()
    }
}

impl From<Go> for Value {
    fn from(go: Go) -> Self {
        Self::Go(go.into())
    }
}

#[cfg(test)]
#[path = "go_tests.rs"]
mod tests;
