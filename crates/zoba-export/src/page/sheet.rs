//
//  Zoba
//  sheet.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The style sheet of a page: a class for each look, named after the layer
//! that has it.

use std::{
    collections::{HashMap, HashSet},
    fmt::Write as _,
};

use super::{
    element::{Element, Sheet},
    style::Style,
};

/// What a class says.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Rule {
    class: String,
    style: Style,
    sheets: Vec<Sheet>,
}

/// The classes of a page.
#[derive(Debug, Default)]
pub(crate) struct Rules {
    all: Vec<Rule>,
    /// The class for something with a name and a look.
    known: HashMap<(String, Style, Vec<Sheet>), String>,
    taken: HashSet<String>,
}

impl Rules {
    /// Gives an element and everything in it their classes. Those with the
    /// same name that look the same share one.
    pub fn dress(&mut self, root: &mut Element) {
        root.change(&mut |element| {
            if element.style.is_empty() && element.sheets.is_empty() {
                return;
            }
            let look = (
                element.name.clone(),
                element.style.clone(),
                element.sheets.clone(),
            );
            if let Some(class) = self.known.get(&look) {
                element.class.clone_from(class);
                return;
            }
            let mut class = element.name.clone();
            let mut number = 2;
            while !self.taken.insert(class.clone()) {
                class = format!("{}-{number}", element.name);
                number += 1;
            }
            self.all.push(Rule {
                class: class.clone(),
                style: look.1.clone(),
                sheets: look.2.clone(),
            });
            self.known.insert(look, class.clone());
            element.class = class;
        });
    }

    /// Writes them, in the order the page needs them in.
    pub fn write(&self) -> String {
        let mut out = String::new();
        for rule in &self.all {
            block(&mut out, &format!(".{}", rule.class), &rule.style);
            for sheet in &rule.sheets {
                let place = sheet.place.name();
                block(&mut out, &format!(".{}::{place}", rule.class), &sheet.style);
            }
        }
        out
    }
}

/// Writes what goes for a selector, with an empty line before it unless it is
/// the first.
pub(crate) fn block(out: &mut String, selector: &str, style: &Style) {
    if style.is_empty() {
        return;
    }
    if !out.is_empty() {
        out.push('\n');
    }
    let _ = writeln!(out, "{selector} {{");
    for (property, value) in style.iter() {
        if property == "backdrop-filter" {
            // Safari only knew it by this name for a long time.
            let _ = writeln!(out, "  -webkit-{property}: {value};");
        }
        let _ = writeln!(out, "  {property}: {value};");
    }
    out.push_str("}\n");
}

/// What browsers do by themselves with the elements of a page, taken back.
/// Only for those that are there.
pub(crate) fn reset(root: &Element) -> String {
    let mut tags = HashSet::new();
    root.walk(&mut |element| {
        tags.insert(element.tag);
    });
    let mut out = String::from(
        "*,\n::before,\n::after {\n  box-sizing: border-box;\n  margin: 0;\n  padding: 0;\n}\n",
    );
    let mut put = |all: &[&str], lines: &str| {
        let used: Vec<&str> = all
            .iter()
            .filter(|tag| tags.contains(*tag))
            .copied()
            .collect();
        if !used.is_empty() {
            let _ = write!(out, "\n{} {{\n{lines}}}\n", used.join(",\n"));
        }
    };
    put(&["img", "svg"], "  display: block;\n");
    put(&["h1", "h2", "h3", "h4", "h5", "h6"], "  font: inherit;\n");
    put(
        &["button"],
        "  font: inherit;\n  color: inherit;\n  background: none;\n  border: 0;\n  \
         cursor: pointer;\n",
    );
    put(&["a"], "  color: inherit;\n  text-decoration: none;\n");
    out
}

#[cfg(test)]
#[path = "sheet_tests.rs"]
mod tests;
