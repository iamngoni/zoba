//
//  Zoba
//  hand.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What somebody does on a page: clicks, types and scrolls.

use std::{
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value as Json, json};

use super::{Area, Page};
use crate::{CantBrowse, Combo, Held};

/// How often to look for something that is waited for.
const PAUSE: Duration = Duration::from_millis(100);

/// The longest text that is typed key by key. More is put in at once.
const TYPED: usize = 200;

/// A button of the mouse.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Button {
    /// The usual one.
    #[default]
    Left,
    /// The wheel.
    Middle,
    /// The other one.
    Right,
}

impl Button {
    const fn word(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Middle => "middle",
            Self::Right => "right",
        }
    }
}

/// Something on a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    /// Where it is on the screen just now.
    pub area: Area,
    /// Where to press it.
    pub at: (f64, f64),
    /// What it is, such as `<button.primary> "Buy"`.
    pub name: String,
    /// How many others fit as well.
    pub others: usize,
    /// What lies over it, if anything does.
    pub over: Option<String>,
    /// Its tag, such as `input`.
    pub tag: String,
    /// What kind of field it is.
    pub kind: Option<String>,
}

fn read(json: &Json) -> Option<Found> {
    let numbers =
        |own: &Json| -> Option<Vec<f64>> { own.as_array()?.iter().map(Json::as_f64).collect() };
    let text = |own: &Json| own.as_str().map(ToOwned::to_owned);
    let ([x, y, w, h], [across, down]) = (
        <[f64; 4]>::try_from(numbers(&json["box"])?).ok()?,
        <[f64; 2]>::try_from(numbers(&json["at"])?).ok()?,
    );
    let count = json["count"]
        .as_u64()
        .and_then(|own| usize::try_from(own).ok());
    Some(Found {
        area: Area { x, y, w, h },
        at: (across, down),
        name: text(&json["name"])?,
        others: count?.saturating_sub(1),
        over: text(&json["over"]),
        tag: text(&json["tag"])?,
        kind: text(&json["kind"]),
    })
}

impl Page {
    /// Finds something by a CSS selector, or by what is written on it.
    /// Scrolls to it when `comes` is set.
    ///
    /// # Errors
    ///
    /// Fails when nothing fits.
    pub fn find(&self, what: &str, comes: bool) -> Result<Found, CantBrowse> {
        let found = self.tool(&format!("place({}, {comes})", json!(what)))?;
        read(&found).ok_or_else(|| CantBrowse::Nothing(format!("`{what}`")))
    }

    /// Waits until there is something, by a selector or by words.
    ///
    /// # Errors
    ///
    /// Fails when it doesn't come in time.
    pub fn await_it(&self, what: &str, most: Duration) -> Result<Found, CantBrowse> {
        let until = Instant::now() + most;
        loop {
            match self.find(what, false) {
                Ok(found) => return Ok(found),
                Err(CantBrowse::Gone) => return Err(CantBrowse::Gone),
                Err(error) if Instant::now() >= until => return Err(error),
                Err(_) => thread::sleep(PAUSE),
            }
        }
    }

    /// Clicks on something, and waits for what comes of it.
    ///
    /// # Errors
    ///
    /// Fails when nothing fits, or when something else lies over it.
    pub fn click(&self, what: &str, button: Button, times: u8) -> Result<Found, CantBrowse> {
        let found = self.find(what, true)?;
        if let Some(over) = &found.over {
            return Err(CantBrowse::Nothing(format!(
                "`{what}` that can be clicked: {over} lies over it"
            )));
        }
        self.click_at(found.at, button, times)?;
        Ok(found)
    }

    /// Clicks somewhere on the screen, and waits for what comes of it.
    ///
    /// # Errors
    ///
    /// Fails when the page has gone.
    pub fn click_at(&self, at: (f64, f64), button: Button, times: u8) -> Result<(), CantBrowse> {
        let went = self.0.sight.now().went;
        self.move_to(at)?;
        for time in 1..=times.max(1) {
            for kind in ["mousePressed", "mouseReleased"] {
                self.mouse(kind, at, button, time, Held::default())?;
            }
        }
        self.follow(went);
        Ok(())
    }

    /// Moves the mouse somewhere.
    ///
    /// # Errors
    ///
    /// Fails when the page has gone.
    pub fn move_to(&self, (x, y): (f64, f64)) -> Result<(), CantBrowse> {
        let ask = json!({"type": "mouseMoved", "x": x, "y": y});
        self.call("Input.dispatchMouseEvent", ask).map(drop)
    }

    fn mouse(
        &self,
        kind: &str,
        (x, y): (f64, f64),
        button: Button,
        times: u8,
        held: Held,
    ) -> Result<(), CantBrowse> {
        let ask = json!({
            "type": kind, "x": x, "y": y, "button": button.word(), "clickCount": times,
            "modifiers": held.bits(),
        });
        self.call("Input.dispatchMouseEvent", ask).map(drop)
    }

    /// Drags from one place on the screen to another.
    ///
    /// # Errors
    ///
    /// Fails when the page has gone.
    pub fn drag(&self, from: (f64, f64), to: (f64, f64)) -> Result<(), CantBrowse> {
        const STEPS: u8 = 8;
        let went = self.0.sight.now().went;
        self.move_to(from)?;
        self.mouse("mousePressed", from, Button::Left, 1, Held::default())?;
        for step in 1..=STEPS {
            let part = f64::from(step) / f64::from(STEPS);
            let between = |a: f64, b: f64| a + (b - a) * part;
            let at = (between(from.0, to.0), between(from.1, to.1));
            let ask = json!({"type": "mouseMoved", "x": at.0, "y": at.1, "button": "left",
                             "buttons": 1});
            self.call("Input.dispatchMouseEvent", ask)?;
        }
        self.mouse("mouseReleased", to, Button::Left, 1, Held::default())?;
        self.follow(went);
        Ok(())
    }

    /// Writes where the cursor is.
    ///
    /// # Errors
    ///
    /// Fails when the page has gone.
    pub fn write(&self, text: &str) -> Result<(), CantBrowse> {
        if text.chars().count() > TYPED {
            return self
                .call("Input.insertText", json!({"text": text}))
                .map(drop);
        }
        for letter in text.chars() {
            let combo = match letter {
                '\n' => Some(Combo::read("enter")),
                '\t' => Some(Combo::read("tab")),
                own if own.is_ascii_graphic() || own == ' ' => Some(Ok(Combo {
                    held: Held {
                        shift: own.is_ascii_uppercase(),
                        ..Held::default()
                    },
                    key: own.to_string(),
                })),
                _ => None,
            };
            if let Some(Ok(combo)) = combo {
                self.strike(&combo)?;
            } else {
                // There is no key for it.
                let ask = json!({"text": letter.to_string()});
                self.call("Input.insertText", ask)?;
            }
        }
        Ok(())
    }

    /// Fills in a field, in the place of what it has. A list gets the choice
    /// that says this.
    ///
    /// # Errors
    ///
    /// Fails when there is no such field, or a list has no such choice.
    pub fn fill(&self, what: &str, text: &str) -> Result<Found, CantBrowse> {
        let found = self.find(what, true)?;
        if found.tag == "select" {
            let chosen = self.tool(&format!("choose({}, {})", json!(what), json!(text)))?;
            if let Json::Array(all) = chosen {
                let all: Vec<&str> = all.iter().filter_map(Json::as_str).collect();
                let all = all.join("\", \"");
                return Err(CantBrowse::Nothing(format!(
                    "`{text}` in {}. It has \"{all}\"",
                    found.name
                )));
            }
            self.settle(Duration::from_millis(500))?;
            return Ok(found);
        }
        let found = self.click(what, Button::Left, 1)?;
        let went = self.0.sight.now().went;
        if let Ok(all) = Combo::read("cmd+a") {
            self.strike(&all)?;
        }
        if text.is_empty() {
            if let Ok(gone) = Combo::read("backspace") {
                self.strike(&gone)?;
            }
        } else {
            self.write(text)?;
        }
        self.follow(went);
        Ok(found)
    }

    /// Presses a key, and waits for what comes of it.
    ///
    /// # Errors
    ///
    /// Fails when the page has gone.
    pub fn press(&self, combo: &Combo) -> Result<(), CantBrowse> {
        let went = self.0.sight.now().went;
        self.strike(combo)?;
        self.follow(went);
        Ok(())
    }

    fn strike(&self, combo: &Combo) -> Result<(), CantBrowse> {
        for event in combo.events() {
            self.call("Input.dispatchKeyEvent", event)?;
        }
        Ok(())
    }

    /// Scrolls by some units, or to something on the page, its `top` or its
    /// `bottom`. Gives how far down it is, and how far it goes.
    ///
    /// # Errors
    ///
    /// Fails when there is nothing like that.
    pub fn scroll(&self, to: &Json) -> Result<(f64, f64), CantBrowse> {
        let own = self.tool(&format!("scroll({to})"))?;
        let at = |place: usize| own[place].as_f64();
        let (Some(top), Some(height), Some(seen)) = (at(1), at(3), at(4)) else {
            return Err(CantBrowse::Nothing(format!("{to}")));
        };
        self.settle(Duration::from_millis(1_500))?;
        Ok((top, (height - seen).max(0.0)))
    }

    /// What the user does with the mouse on the page, as it happens. Nobody
    /// waits for what comes of it.
    pub fn point(&self, kind: Pointed, at: (f64, f64), held: Held) {
        let (x, y) = at;
        let base = |name: &str| json!({"type": name, "x": x, "y": y, "modifiers": held.bits()});
        let ask = match kind {
            Pointed::Moved(button) => {
                let mut own = base("mouseMoved");
                if let Some(button) = button {
                    own["button"] = json!(button.word());
                    own["buttons"] = json!(1);
                }
                own
            }
            Pointed::Pressed(button, times) | Pointed::Released(button, times) => {
                let is_down = matches!(kind, Pointed::Pressed(..));
                let mut own = base(if is_down {
                    "mousePressed"
                } else {
                    "mouseReleased"
                });
                own["button"] = json!(button.word());
                own["clickCount"] = json!(times);
                own
            }
            Pointed::Scrolled(across, down) => {
                let mut own = base("mouseWheel");
                own["deltaX"] = json!(across);
                own["deltaY"] = json!(down);
                own
            }
        };
        self.tell("Input.dispatchMouseEvent", ask);
    }

    /// A key that the user presses on the page.
    pub fn hit(&self, combo: &Combo) {
        for event in combo.events() {
            self.tell("Input.dispatchKeyEvent", event);
        }
    }

    /// Words that the user writes on the page, as they come from the keyboard.
    pub fn put_in(&self, text: &str) {
        self.tell("Input.insertText", json!({"text": text}));
    }
}

/// Something the user does with the mouse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pointed {
    /// Moved it, maybe with a button down.
    Moved(Option<Button>),
    /// Pressed a button for the first, second or third time in a row.
    Pressed(Button, u8),
    /// Let go of it.
    Released(Button, u8),
    /// Turned the wheel, so that the page goes this far across and down.
    Scrolled(f64, f64),
}
