//
//  Zoba
//  testing.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A design with a hand on it and the panel beside it, for tests.

use std::sync::LazyLock;

use jiff::tz::TimeZone;
use serde_json::Value as Json;
use zoba_doc::{
    Delta, Document, Draft, EditError, Removing,
    testing::{design, path},
};
use zoba_draw::Stock;
use zoba_file::Theme;
use zoba_hand::{Deed, Hand};
use zoba_view::Studio;

use crate::inspect::{Cell, Did, Panel, Shows};

/// Noon on 24 December 2026.
pub(crate) const NOW: i64 = 1_798_113_600;

/// One studio for all tests, because each has a thread for every core.
static STUDIO: LazyLock<Studio> = LazyLock::new(|| Studio::with(Stock::default()).unwrap());

pub(crate) fn studio() -> Studio {
    STUDIO.clone()
}

pub(crate) struct Table {
    pub hand: Hand,
    pub doc: Document,
    revision: u64,
    /// What was done, one line for each change.
    pub made: Vec<String>,
    pub refused: Vec<String>,
}

impl Table {
    pub fn new(layers: &[Json]) -> Self {
        Self::with(design(layers))
    }

    pub fn with(doc: Document) -> Self {
        let mut hand = Hand::new(&STUDIO, 1, &doc);
        hand.resize((1000.0, 800.0));
        Self {
            hand,
            doc,
            revision: 1,
            made: Vec::new(),
            refused: Vec::new(),
        }
    }

    /// Takes in what the hand has done, the way the window does.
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
                Deed::Refused(why) => self.refused.push(why),
                _ => {}
            }
        }
        self.hand.meet(self.revision, &self.doc);
    }

    /// Somebody else changes the design.
    pub fn edit(&mut self, change: impl FnOnce(&mut Draft) -> Result<(), EditError>) {
        self.edited(change);
    }

    /// The same, and gives back what came of it.
    pub fn edited<T>(&mut self, change: impl FnOnce(&mut Draft) -> Result<T, EditError>) -> T {
        let mut draft = Draft::new(&self.doc);
        let made = change(&mut draft).unwrap();
        self.doc = draft.finish().0;
        self.revision += 1;
        self.hand.meet(self.revision, &self.doc);
        made
    }

    pub fn pick(&mut self, layers: &[&str]) {
        self.hand.pick(layers.iter().map(|own| path(own)).collect());
        assert_eq!(self.hand.picked().len(), layers.len());
    }

    /// The panel for what is selected, or for the page.
    pub fn panel(&mut self) -> Panel {
        let letters = self.hand.text_style();
        let own = Panel::of(&self.hand, letters);
        own.unwrap_or_else(|| Panel::of_page(&self.hand, NOW, &TimeZone::UTC))
    }

    /// Looks at the design in another theme.
    pub fn see_in(&mut self, theme: &[(&str, &str)]) {
        let own = theme.iter();
        let own = own.map(|(axis, value)| ((*axis).into(), (*value).into()));
        self.hand.see_in(Theme(own.collect()));
    }

    /// The names of what an answer has to choose from.
    pub fn follows(&mut self, id: &str) -> Vec<String> {
        let all = self.cell(id).variables("");
        all.iter().map(|own| own.title.to_string()).collect()
    }

    pub fn cell(&mut self, id: &str) -> Cell {
        let panel = self.panel();
        let cell = panel.cell(id).cloned();
        cell.unwrap_or_else(|| panic!("there is no {id} in {:#?}", lines(&panel)))
    }

    /// What a cell says, in one line.
    pub fn said(&mut self, id: &str) -> String {
        line(&self.cell(id))
    }

    /// Answers in a cell. Says whether that means anything.
    pub fn answer(&mut self, id: &str, did: &Did) -> bool {
        let Some(change) = self.cell(id).write(did) else {
            return false;
        };
        change.make(&mut self.hand);
        self.take_in();
        true
    }

    pub fn typed(&mut self, id: &str, words: &str) -> bool {
        self.answer(id, &Did::Typed(words.to_owned()))
    }

    /// Adds something to a section.
    pub fn add(&mut self, section: &str, title: &str) {
        let panel = self.panel();
        let section = panel.section(section).unwrap();
        let add = section.adds.iter().find(|add| *add.title == *title);
        let add = add.unwrap_or_else(|| panic!("no {title} in {:?}", section.adds));
        add.add().unwrap().make(&mut self.hand);
        self.take_in();
    }

    /// A layer the way the file has it.
    pub fn keys(&self, id: &str) -> Json {
        Json::Object(self.doc.layer(path(id).first()).unwrap().to_json())
    }
}

/// What a cell says, in one line: its label, its words, and what they come to
/// in brackets.
pub(crate) fn line(cell: &Cell) -> String {
    let field = |field: &crate::inspect::Field| {
        let mut words = field.text.to_string();
        if !field.hint.is_empty() {
            words = format!("{words} ({})", field.hint);
        }
        if field.is_off {
            words.push_str(" off");
        }
        words
    };
    let own = match &cell.shows {
        Shows::Field(own) | Shows::Words(own) => field(own),
        Shows::Pick { now, options } => match now {
            Some(at) => format!("[{}]", options[*at]),
            None => "[Mixed]".to_owned(),
        },
        Shows::Buttons(all) => {
            let on = all.iter().filter(|own| own.is_on).map(|own| own.title);
            format!("<{}>", on.collect::<Vec<_>>().join(", "))
        }
        Shows::Switch(on) => match on {
            Some(true) => "[x]",
            Some(false) => "[ ]",
            None => "[-]",
        }
        .to_owned(),
        Shows::Coat(coat) => {
            let hidden = if coat.is_hidden { " hidden" } else { "" };
            format!("{}, {}{hidden}", field(&coat.field), field(&coat.share))
        }
        Shows::Spots(spots) => spots.words.to_string(),
        Shows::Head { is_hidden } => match is_hidden {
            Some(true) => "-- hidden",
            Some(false) => "--",
            None => "-- mixed",
        }
        .to_owned(),
        Shows::Acts(acts) => format!("{} buttons", acts.len()),
        Shows::Line(line) => {
            let faint = if line.is_faint { "~" } else { "" };
            match line.is_on {
                Some(true) => format!("{faint}[x]"),
                Some(false) => format!("{faint}[ ]"),
                None => format!("{faint}{}", field(&line.field)),
            }
        }
        Shows::Note => String::new(),
    };
    let follows = cell.follows.as_ref().map_or("", |_| "$");
    let words = format!("{} {follows}{own}", cell.label);
    words.trim().to_owned()
}

/// Everything a panel says, one line for each cell under its section's title.
pub(crate) fn lines(panel: &Panel) -> Vec<String> {
    let sections = panel.sections.iter().flat_map(|section| {
        let own = section.cells.iter().map(|cell| format!("  {}", line(cell)));
        std::iter::once(section.title.to_string()).chain(own)
    });
    sections.collect()
}
