//
//  Zoba
//  inspect.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The panel on the right: everything there is to say about what is selected.
//!
//! It is made of sections, and these of cells. A cell knows how to show what
//! the selected layers have in common, and what it means for them when
//! somebody changes it. The window draws the few kinds of cells there are and
//! doesn't know what they are for.

mod cells;
mod change;
mod chosen;
mod coats;
mod effects;
mod given;
mod kinds;
mod layout;
mod place;
mod pot;
mod reuse;
mod several;
mod text;
mod way;

use std::{fmt, rc::Rc, sync::Arc};

use zoba_doc::Fill;
use zoba_file::{Color, JsonMap, Name};
use zoba_hand::{Act, Hand, name_of};

use self::chosen::Chosen;
pub use self::{
    change::Change,
    pot::{Dab, Pot, Shade, Sort, sample, used},
};
use crate::rows::Mark;

/// Everything the panel shows.
#[derive(Clone, Debug)]
pub struct Panel {
    /// What it is about: a layer's name, or how many there are.
    pub title: Arc<str>,
    /// What that is, when it is one layer.
    pub mark: Option<Mark>,
    /// The component it shows.
    pub of: Option<Arc<str>>,
    /// The sections, from the top down.
    pub sections: Vec<Section>,
}

/// A few cells that belong together.
#[derive(Clone, Debug)]
pub struct Section {
    /// Its name in code, which stays the same.
    pub id: &'static str,
    /// What stands over it.
    pub title: Arc<str>,
    /// What can be added to it. One is added at once, and several are a menu.
    pub adds: Vec<Add>,
    /// What is in it.
    pub cells: Vec<Cell>,
}

/// Something that can be added to a section.
#[derive(Clone)]
pub struct Add {
    /// What it is called.
    pub title: Arc<str>,
    add: Rc<dyn Fn() -> Option<Change>>,
}

/// One thing that is shown and can be changed.
#[derive(Clone)]
pub struct Cell {
    /// Its name in code, which stays the same for as long as it is about the
    /// same thing.
    pub id: Arc<str>,
    /// What stands in front of it, such as `W`.
    pub label: Arc<str>,
    /// What it is in full, such as `Width`.
    pub about: Arc<str>,
    /// How much of a line it takes.
    pub room: Room,
    /// What is in it.
    pub shows: Shows,
    /// The variable it follows.
    pub follows: Option<Name>,
    /// Whether it can be taken away.
    pub can_go: bool,
    offers: Option<Offers>,
    variables: Option<Offers>,
    opens: Option<Opens>,
    links: Rc<dyn Fn() -> Links>,
    write: Write,
}

/// What a box beside a cell can show.
#[derive(Clone)]
enum Opens {
    /// One colour.
    Dab(Rc<dyn Fn() -> Option<Dab>>),
    /// A coat of paint.
    Pot(Rc<dyn Fn() -> Option<Pot>>),
}

/// Gives what an answer comes to.
type Write = Rc<dyn Fn(&Did) -> Option<Change>>;

/// Gives what fits the words that somebody has typed so far.
type Offers = Rc<dyn Fn(&str) -> Vec<Offer>>;

/// How much of a line a cell takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Room {
    /// Half of it, beside another one.
    #[default]
    Half,
    /// All of it.
    Whole,
}

/// The ways a cell can look.
#[derive(Clone, Debug, PartialEq)]
pub enum Shows {
    /// Something that is typed.
    Field(Field),
    /// Several lines that are typed.
    Words(Field),
    /// One of a few.
    Pick {
        /// Which one it is. `None` when the layers differ.
        now: Option<usize>,
        /// What it can be.
        options: Vec<Arc<str>>,
    },
    /// Small buttons that are on or off by themselves.
    Buttons(Vec<Button>),
    /// On or off, with the label beside it. `None` when the layers differ.
    Switch(Option<bool>),
    /// A coat of paint.
    Coat(Coat),
    /// Where layers in a layout go.
    Spots(Spots),
    /// What the cells under it are about, such as one of the shadows.
    Head {
        /// Whether it is left out.
        is_hidden: Option<bool>,
    },
    /// Things from the menus, as small buttons.
    Acts(Vec<Act>),
    /// Something to read.
    Note,
}

/// Something that is typed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Field {
    /// What it says.
    pub text: Arc<str>,
    /// What somebody who changes it starts from.
    pub typed: Arc<str>,
    /// What that comes to, when it doesn't say so itself.
    pub hint: Arc<str>,
    /// Whether the layers differ.
    pub is_mixed: bool,
    /// Whether it can't be changed here.
    pub is_off: bool,
    /// How much one step of an arrow key is. `None` when it isn't a number.
    pub step: Option<f64>,
    /// The colour it stands for.
    pub swatch: Option<Swatch>,
}

/// What a small square is painted with. Empty when nobody knows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Swatch(pub Vec<Fill>);

/// A small button that is on or off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Button {
    /// The Lucide icon on it.
    pub icon: &'static str,
    /// What it is called.
    pub title: &'static str,
    /// Whether it is on.
    pub is_on: bool,
}

/// A coat of paint, on one line.
#[derive(Clone, Debug, PartialEq)]
pub struct Coat {
    /// The paint, or its name.
    pub field: Field,
    /// How solid it is.
    pub share: Field,
    /// Whether it is left out.
    pub is_hidden: bool,
    /// The coat, for changing it on the canvas.
    pub coat: Option<zoba_hand::Coat>,
}

/// Where layers in a layout go.
#[derive(Clone, Debug, PartialEq)]
pub struct Spots {
    /// In words, such as `Centre`.
    pub words: Arc<str>,
    /// Which of three places across and three down. `None` when they are
    /// spread out or stretched.
    pub spot: Option<(usize, usize)>,
    /// What the rest of them is called, along the layout and across it.
    pub rest: [Pick; 2],
}

/// One of a few, inside a cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    /// What it is about.
    pub label: &'static str,
    /// Which one it is.
    pub now: Option<usize>,
    /// What it can be.
    pub options: &'static [&'static str],
}

/// What else can be done with a cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Links {
    /// Whether it can become a variable of its own.
    pub can_name: bool,
    /// Whether it differs from what the component says.
    pub can_reset: bool,
    /// Whether each use of the component could have its own.
    pub can_promise: bool,
}

/// Something a field offers.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    /// What it is called.
    pub title: Arc<str>,
    /// What it comes to.
    pub note: Arc<str>,
    /// What is typed when somebody takes it.
    pub words: Arc<str>,
    /// Its colour.
    pub swatch: Option<Swatch>,
}

/// What somebody did with a cell.
#[derive(Clone, Debug, PartialEq)]
pub enum Did {
    /// Typed something, or took what the field offers. Nothing goes back to
    /// what it is when nobody says.
    Typed(String),
    /// Picked a colour, and how solid it is.
    Dyed(Color),
    /// Made a number so much more than it was.
    By(f64),
    /// Took one of a few, or pressed one of the buttons.
    Chose(usize),
    /// The same for one of the picks inside a cell.
    ChoseIn(usize, usize),
    /// Took one of three places across and three down.
    Spot(usize, usize),
    /// Switched it on or off. For a coat or an effect, that is whether it is
    /// shown.
    Switched(bool),
    /// Typed how solid it is.
    Share(String),
    /// Made that so much more.
    ShareBy(f64),
    /// Took it away.
    Removed,
    /// Put it so many places further up, over others.
    Moved(isize),
    /// Made it follow a variable.
    Follow(Name),
    /// Made it keep what the variable comes to now.
    Unfollow,
    /// Made a variable of it, with this name.
    Named(String),
    /// Went back to what the component says.
    Reset,
    /// Said that each use can have its own, under this name.
    Promised(String),
}

impl Panel {
    /// The panel for what a hand has selected. `None` when that is nothing.
    /// `letters` is the style of the letters that are selected while somebody
    /// types.
    #[must_use]
    pub fn of(hand: &Hand, letters: Option<JsonMap>) -> Option<Self> {
        let chosen = Chosen::of(hand, letters);
        if chosen.ones.is_empty() {
            return None;
        }
        let one = chosen.single();
        let title = one.map_or_else(
            || format!("{} layers", chosen.ones.len()),
            |one| name_of(chosen.doc(), &one.layer),
        );
        let mark = one.map(|one| {
            if one.of.is_some() {
                Mark::Use
            } else {
                Mark::of(&one.layer)
            }
        });
        let mut sections = Vec::new();
        sections.extend(reuse::of_use(&chosen));
        sections.extend(reuse::of_component(&chosen));
        sections.push(place::section(&chosen));
        sections.extend(layout::section(&chosen));
        sections.extend(text::section(&chosen));
        sections.extend(kinds::of_its_own(&chosen));
        sections.push(kinds::solid(&chosen));
        sections.extend(coats::fills(&chosen));
        sections.extend(coats::borders(&chosen));
        sections.extend(effects::section(&chosen));
        sections.extend(kinds::theme(&chosen));
        sections.push(kinds::about(&chosen));
        Some(Self {
            title: title.into(),
            mark,
            of: reuse::component(&chosen),
            sections,
        })
    }

    /// A section by its name in code.
    #[must_use]
    pub fn section(&self, id: &str) -> Option<&Section> {
        self.sections.iter().find(|own| own.id == id)
    }

    /// A cell by its name in code, wherever it is.
    #[must_use]
    pub fn cell(&self, id: &str) -> Option<&Cell> {
        let all = self.sections.iter().flat_map(|own| &own.cells);
        all.into_iter().find(|cell| *cell.id == *id)
    }
}

impl Did {
    /// Whether it is about a variable or a component, and not about the value.
    const fn is_link(&self) -> bool {
        matches!(
            self,
            Self::Follow(_) | Self::Unfollow | Self::Named(_) | Self::Reset | Self::Promised(_)
        )
    }
}

impl fmt::Debug for Add {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Add").field(&self.title).finish()
    }
}

impl Add {
    fn new(title: impl Into<Arc<str>>, add: impl Fn() -> Option<Change> + 'static) -> Self {
        Self {
            title: title.into(),
            add: Rc::new(add),
        }
    }

    /// The change that adds it.
    #[must_use]
    pub fn add(&self) -> Option<Change> {
        (self.add)()
    }
}

impl fmt::Debug for Cell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cell")
            .field("id", &self.id)
            .field("label", &self.label)
            .field("shows", &self.shows)
            .finish_non_exhaustive()
    }
}

impl Cell {
    /// The same on half a line.
    #[must_use]
    pub(crate) fn half(mut self) -> Self {
        self.room = Room::Half;
        self
    }

    /// The change that an answer comes to. `None` when it means nothing here,
    /// such as a word where a number belongs.
    #[must_use]
    pub fn write(&self, did: &Did) -> Option<Change> {
        (self.write)(did)
    }

    /// Whether there is something to choose from.
    #[must_use]
    pub const fn has_offers(&self) -> bool {
        self.offers.is_some()
    }

    /// What there is to choose from that fits some words, best first. Without
    /// words, all of it.
    #[must_use]
    pub fn offers(&self, words: &str) -> Vec<Offer> {
        self.offers.as_ref().map_or_else(Vec::new, |own| own(words))
    }

    /// Whether it can follow a variable.
    #[must_use]
    pub const fn can_follow(&self) -> bool {
        self.variables.is_some()
    }

    /// The variables it can follow whose names fit some words, best first.
    #[must_use]
    pub fn variables(&self, words: &str) -> Vec<Offer> {
        self.variables
            .as_ref()
            .map_or_else(Vec::new, |own| own(words))
    }

    /// The coat of paint it is, with everything in it.
    #[must_use]
    pub fn pot(&self) -> Option<Pot> {
        match &self.opens {
            Some(Opens::Pot(pot)) => pot(),
            _ => None,
        }
    }

    /// The colour it is about, with the cells to change it.
    #[must_use]
    pub fn dab(&self) -> Option<Dab> {
        match &self.opens {
            Some(Opens::Dab(dab)) => dab(),
            _ => None,
        }
    }

    /// What it has to do with variables and components, for a menu.
    #[must_use]
    pub fn links(&self) -> Links {
        (self.links)()
    }

    /// The field in it, when it has one.
    #[must_use]
    pub const fn field(&self) -> Option<&Field> {
        match &self.shows {
            Shows::Field(field) | Shows::Words(field) => Some(field),
            Shows::Coat(coat) => Some(&coat.field),
            _ => None,
        }
    }
}

/// The first letter as a capital.
fn capital(words: &str) -> String {
    let mut letters = words.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

#[cfg(test)]
#[path = "inspect_tests.rs"]
mod tests;
