//
//  Zoba
//  wear.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Gives a design a look: sets the look's variables in it, in light and in
//! dark.

use serde_json::{Value as Json, json};
use zoba_doc::{Document, Draft, EditError, Why};
use zoba_file::{Color, JsonMap};

use crate::Look;

/// How many names an error lists.
const NAMED: usize = 5;

/// What tells light from dark in a design.
struct Axis {
    name: String,
    /// What it calls them.
    light: String,
    dark: String,
    /// Whether the design is dark when nobody says anything.
    is_usually_dark: bool,
    /// Whether it still has to be made.
    is_new: bool,
}

impl Axis {
    fn of(doc: &Document, look: &Look) -> Self {
        for axis in doc.axes() {
            let called = |mode: &str| {
                let mut values = axis.values.iter();
                values.find(|value| value.eq_ignore_ascii_case(mode))
            };
            if let (Some(light), Some(dark)) = (called("light"), called("dark")) {
                let usual = axis.values.first();
                return Self {
                    name: axis.name.to_string(),
                    light: light.to_string(),
                    dark: dark.to_string(),
                    is_usually_dark: usual == Some(dark)
                        || (usual != Some(light) && look.is_dark_first),
                    is_new: false,
                };
            }
        }
        // Something else may be called `mode` already.
        let names = std::iter::once("mode".to_owned());
        let mut names = names.chain((2..).map(|number| format!("mode-{number}")));
        let is_free = |name: &String| doc.axes().iter().all(|axis| *axis.name != **name);
        Self {
            name: names.find(is_free).unwrap_or_default(),
            light: "light".to_owned(),
            dark: "dark".to_owned(),
            is_usually_dark: look.is_dark_first,
            is_new: true,
        }
    }

    /// A variable's line in the file, from how a look says it.
    fn line(&self, said: &Json) -> Json {
        let (Some(light), Some(dark)) = (said.get("light"), said.get("dark")) else {
            return said.clone();
        };
        let (usual, other, word) = if self.is_usually_dark {
            (dark, light, &self.light)
        } else {
            (light, dark, &self.dark)
        };
        let mut line = json!({"value": usual, "about": said["about"], "when": []});
        if usual != other {
            line["when"] = json!([{(self.name.as_str()): word, "value": other}]);
        }
        line
    }
}

impl Look {
    /// Sets this look's variables in a design. An axis for light and dark is
    /// made when there is none. With an accent of somebody's own, everything
    /// that depends on it is worked out again.
    ///
    /// Gives the names of the variables.
    ///
    /// # Errors
    ///
    /// Unless `replaces` is set, variables that are there already with these
    /// names have to be the same.
    pub fn dress(
        &self,
        draft: &mut Draft,
        accent: Option<Color>,
        replaces: bool,
    ) -> Result<Vec<&'static str>, EditError> {
        let axis = Axis::of(draft.doc(), self);
        let said = self.variables(accent);
        let names: Vec<&'static str> = said.iter().map(|(name, _)| *name).collect();
        let lines = said.into_iter();
        let lines: JsonMap = lines
            .map(|(name, said)| (name.to_owned(), axis.line(&said)))
            .collect();
        if !replaces {
            refuse_others(draft.doc(), &lines)?;
        }
        if axis.is_new {
            let values = if axis.is_usually_dark {
                [&axis.dark, &axis.light]
            } else {
                [&axis.light, &axis.dark]
            };
            draft.set_axes(&JsonMap::from_iter([(axis.name.clone(), json!(values))]))?;
        }
        draft.set_vars(&lines)?;
        Ok(names)
    }
}

/// Refuses to change what somebody else gave these names.
fn refuse_others(doc: &Document, lines: &JsonMap) -> Result<(), EditError> {
    let others: Vec<&str> = lines
        .iter()
        .filter(|(name, line)| {
            let own = doc.var(name).map(|var| var.to_json());
            own.is_some_and(|own| {
                let when = own.get("when").cloned().unwrap_or_else(|| json!([]));
                let wanted = line.get("when").cloned().unwrap_or_else(|| json!([]));
                own.get("value") != line.get("value") || when != wanted
            })
        })
        .map(|(name, _)| name.as_str())
        .collect();
    if others.is_empty() {
        return Ok(());
    }
    let some = others.iter().take(NAMED).copied().collect::<Vec<_>>();
    let more = match others.len() - some.len() {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    let what = format!(
        "the design has variables of its own with these names: {}{more}",
        some.join(", ")
    );
    Err(EditError::new(Why::Taken, what))
}

#[cfg(test)]
#[path = "wear_tests.rs"]
mod tests;
