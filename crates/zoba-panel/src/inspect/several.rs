//
//  Zoba
//  several.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Several numbers in one field, such as the padding of four sides, typed the
//! way CSS has it: `12`, or `12, 20` for the top and bottom and the sides.

use serde_json::{Value as Json, json};

use super::{
    Cell, Change, Did, Field, Room, Shows,
    cells::{Number, Topic, plain},
    chosen::One,
};
use crate::number;

/// What the numbers are for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shape {
    /// The top, right, bottom and left.
    Sides,
    /// The corners, from the top left on clockwise.
    Corners,
    /// One, or a second that differs.
    Pair,
    /// Always this many.
    Exactly(usize),
    /// Any number of them, and always a list.
    List,
}

impl Shape {
    /// How the file has so many of them. `None` when there are too many.
    fn fold(self, mut all: Vec<Json>) -> Option<Json> {
        match (self, all.len()) {
            (_, 0) => None,
            (Self::Sides | Self::Corners | Self::Pair, 1) => all.pop(),
            (Self::Sides, 2..=4) | (Self::Corners, 4) | (Self::Pair, 2) | (Self::List, _) => {
                Some(Json::Array(all))
            }
            (Self::Exactly(count), own) if own == count => Some(Json::Array(all)),
            (Self::Corners, 2) => Some(json!([all[0], all[1], all[0], all[1]])),
            (Self::Corners, 3) => Some(json!([all[0], all[1], all[2], all[1]])),
            _ => None,
        }
    }
}

/// The numbers that somebody typed, each by itself.
fn parts(words: &str) -> Vec<&str> {
    let all: Vec<&str> = if words.contains([',', ';']) {
        words.split([',', ';']).collect()
    } else {
        words.split_whitespace().collect()
    };
    all.into_iter().map(str::trim).collect()
}

/// The numbers something is made of.
fn listed(value: &Json) -> Vec<Json> {
    match value {
        Json::Array(all) => all.clone(),
        own => vec![own.clone()],
    }
}

impl Topic {
    /// Changes every number of each layer by itself.
    fn each_number(
        &self,
        shape: Shape,
        usual: &Json,
        change: impl Fn(f64) -> Option<f64>,
    ) -> Option<Change> {
        self.put(|one| {
            let now = self.chosen.at(one, &self.way);
            let now = listed(now.as_ref().unwrap_or(usual));
            let own = now.iter().map(|value| {
                let value = self.chosen.plain(one, &self.way, value)?;
                Some(plain(change(value.as_f64()?)?))
            });
            shape.fold(own.collect::<Option<_>>()?)
        })
    }

    fn typed_numbers(
        &self,
        shape: Shape,
        number: Number,
        usual: &Json,
        words: &str,
    ) -> Option<Change> {
        let words = words.trim();
        if words.is_empty() {
            return self.put_all(&Json::Null);
        }
        let goes_on = |sign: &[char]| words.starts_with(sign);
        if goes_on(&['+', '*', '/', '×', '÷']) {
            return self.each_number(shape, usual, |now| number.read(words, Some(now)));
        }
        // A sum with spaces in it is one number.
        if let Some(value) = number::read(words, None) {
            let own = plain(number.fit(value / number.per));
            return self.put_all(&shape.fold(vec![own])?);
        }
        let own = parts(words).into_iter().map(|part| {
            if let Some(name) = self.named(part) {
                return Some(self.way.follow(&name));
            }
            number.read(part, None).map(plain)
        });
        self.put_all(&shape.fold(own.collect::<Option<_>>()?)?)
    }

    /// Several numbers. `usual` is what they are when nobody says.
    pub fn numbers(self, shape: Shape, number: Number, usual: Json) -> Cell {
        let own = self.following("number");
        let now = own.chosen.same(&own.way, &usual);
        let one = |value: &Json| match value.as_f64() {
            Some(value) => number.show(value),
            None => value.as_str().unwrap_or_default().to_owned(),
        };
        let show = |value: &Json| {
            let all: Vec<String> = listed(value).iter().map(one).collect();
            all.join(", ")
        };
        let field = Field {
            step: Some(number.step),
            ..own.field(now.as_ref(), show)
        };
        let is_long = now.as_ref().is_some_and(Json::is_array);
        let mut cell = own.cell(
            Shows::Field(field),
            now.as_ref(),
            move |topic, did| match did {
                Did::Typed(words) => topic.typed_numbers(shape, number, &usual, words),
                Did::By(by) => {
                    topic.each_number(shape, &usual, |now| Some(number.fit(now + by / number.per)))
                }
                _ => None,
            },
        );
        if is_long {
            cell.room = Room::Whole;
        }
        cell
    }

    /// Whether some layer says something here.
    pub fn is_said(&self) -> bool {
        let said = |one: &One| self.chosen.at(one, &self.way).is_some();
        self.chosen.ones.iter().any(said)
    }
}

#[cfg(test)]
#[path = "several_tests.rs"]
mod tests;
