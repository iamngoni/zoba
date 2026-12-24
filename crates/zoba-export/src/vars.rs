//
//  Zoba
//  vars.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A design's variables, ready to be written for code.

pub(crate) mod code;
pub(crate) mod css;
pub(crate) mod uses;

use std::collections::{BTreeSet, HashMap};

use zoba_doc::{Document, VarTable};
use zoba_file::{Name, Theme, Var, VarValue};

use self::{
    css::{Flavour, Sheet, Wishes},
    uses::{Use, uses_of},
};
use crate::Kind;

/// How deep libraries of libraries are looked into.
const DEEPEST: usize = 8;

/// One variable.
#[derive(Debug)]
pub(crate) struct Token<'a> {
    pub var: &'a Var,
    /// Its name here. One from a library starts with the library's.
    pub name: String,
    /// The design it is in, whose names it follows.
    doc: usize,
    pub uses: BTreeSet<Use>,
}

/// A design that variables come from.
#[derive(Debug)]
struct Source<'a> {
    doc: &'a Document,
    table: VarTable<'a>,
    /// Where each of its variables is in the list.
    by_name: HashMap<&'a str, usize>,
}

/// The variables of a design and of the libraries behind it.
#[derive(Debug)]
pub(crate) struct Tokens<'a> {
    /// The design's own come first.
    pub all: Vec<Token<'a>>,
    /// How many are the design's own.
    pub own: usize,
    sources: Vec<Source<'a>>,
    /// The axes that make a difference to some variable, each with the values
    /// it has.
    pub axes: Vec<(Name, Vec<Name>)>,
}

impl<'a> Tokens<'a> {
    /// Lists them.
    pub fn new(doc: &'a Document) -> Self {
        let mut tokens = Self {
            all: Vec::new(),
            own: doc.vars().len(),
            sources: Vec::new(),
            axes: Vec::new(),
        };
        tokens.add(doc, "", 0);
        // A library's variable is also for what others use it for.
        for source in 0..tokens.sources.len() {
            for (name, own) in uses_of(tokens.sources[source].doc) {
                if let Some(at) = tokens.at(tokens.sources[source].doc, &name) {
                    tokens.all[at].uses.extend(own);
                }
            }
        }
        tokens.axes = tokens.axes_that_matter();
        tokens
    }

    fn add(&mut self, doc: &'a Document, prefix: &str, depth: usize) {
        let is_known = self
            .sources
            .iter()
            .any(|source| std::ptr::eq(source.doc, doc));
        if is_known || depth > DEEPEST {
            return;
        }
        let at = self.sources.len();
        let mut by_name = HashMap::new();
        for var in doc.vars() {
            by_name.insert(&*var.name, self.all.len());
            self.all.push(Token {
                var,
                name: format!("{prefix}{}", var.name),
                doc: at,
                uses: BTreeSet::new(),
            });
        }
        self.sources.push(Source {
            doc,
            table: VarTable::new(doc),
            by_name,
        });
        for (name, linked) in doc.linked() {
            self.add(linked, &format!("{prefix}{name}/"), depth + 1);
        }
    }

    /// Where a variable is in the list, by what a design calls it.
    pub fn at(&self, doc: &Document, name: &str) -> Option<usize> {
        let source = self
            .sources
            .iter()
            .find(|source| std::ptr::eq(source.doc, doc))?;
        if let Some(at) = source.by_name.get(name) {
            return Some(*at);
        }
        let (library, name) = name.split_once(':')?;
        let library = source.doc.linked().get(library)?;
        self.at(library, name)
    }

    /// The theme a variable is in when only this is said about it.
    fn theme(&self, token: &Token<'_>, set: &Theme) -> Theme {
        self.sources[token.doc].table.theme(set)
    }

    /// What a variable says in a theme, and the one it follows there.
    pub fn said(&self, at: usize, set: &Theme) -> (&'a VarValue, Option<usize>) {
        let token = &self.all[at];
        let value = token.var.value_in(&self.theme(token, set));
        let followed = value.follows();
        let followed = followed.and_then(|name| self.at(self.sources[token.doc].doc, name));
        (value, followed)
    }

    /// What a variable comes to in a theme, or `None` when it follows
    /// something that isn't there.
    pub fn value(&self, at: usize, set: &Theme) -> Option<&'a VarValue> {
        let token = &self.all[at];
        let table = &self.sources[token.doc].table;
        table.value(&token.var.name, &table.theme(set))
    }

    /// Whether a variable is different in a theme than usually.
    pub fn differs(&self, at: usize, set: &Theme) -> bool {
        let usual = Theme::default();
        self.said(at, set).0 != self.said(at, &usual).0
            || self.value(at, set) != self.value(at, &usual)
    }

    fn axes_that_matter(&self) -> Vec<(Name, Vec<Name>)> {
        let mut axes: Vec<(Name, Vec<Name>)> = Vec::new();
        for axis in self.sources.iter().flat_map(|source| source.doc.axes()) {
            let at = axes.iter().position(|(name, _)| *name == axis.name);
            let at = at.unwrap_or_else(|| {
                axes.push((axis.name.clone(), Vec::new()));
                axes.len() - 1
            });
            for value in &axis.values {
                if !axes[at].1.contains(value) {
                    axes[at].1.push(value.clone());
                }
            }
        }
        // Something can also only be different where two themes meet.
        let named = |axis: &Name, token: &Token<'_>| {
            let mut when = token.var.when.iter();
            when.any(|(theme, _)| theme.0.contains_key(axis))
        };
        axes.retain(|(axis, _)| self.all.iter().any(|token| named(axis, token)));
        axes
    }

    /// The variables that aren't the same for every value of an axis.
    pub fn that_vary(&self, axis: &Name, values: &[Name]) -> Vec<usize> {
        let differs = |at: &usize| {
            let mut themes = values.iter().map(|value| one(axis, value));
            themes.any(|theme| self.differs(*at, &theme))
        };
        (0..self.all.len()).filter(differs).collect()
    }
}

/// Variables written as code, and the ones that couldn't be.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Written {
    pub text: String,
    pub count: usize,
    pub notes: Vec<String>,
}

/// Writes the variables of a design as a kind of code. `title` is what a type
/// for them is called.
pub(crate) fn write(doc: &Document, kind: Kind, title: &str) -> Written {
    let tokens = Tokens::new(doc);
    let (themes, is_cut) = code::themes(&tokens);
    let is_gone = |at: &usize| {
        let mut themes = themes.iter();
        themes.any(|theme| tokens.value(*at, theme).is_none())
    };
    let own = 0..tokens.own;
    let (gone, kept): (BTreeSet<usize>, BTreeSet<usize>) = own.partition(is_gone);
    let mut notes = Vec::new();
    if !gone.is_empty() {
        let names: Vec<&str> = gone.iter().map(|at| &*tokens.all[*at].var.name).collect();
        notes.push(format!(
            "Left out, because what they follow isn't there: {}",
            names.join(", ")
        ));
    }
    let name = doc.name().split_whitespace().collect::<Vec<_>>().join(" ");
    let heading =
        format!("{name}'s variables. Zoba writes this file, so change them in the design.");
    let text = match kind {
        Kind::Dart => code::dart(&tokens, title, &heading),
        Kind::Swift => code::swift(&tokens, title, &heading),
        Kind::Rust => code::rust(&tokens, title, &heading),
        kind => return style_sheet(tokens, &kept, kind, &heading, notes),
    };
    if is_cut {
        notes.push(format!(
            "Only the first {} themes are there, because the axes have too many combinations",
            themes.len()
        ));
    }
    Written {
        text,
        count: kept.len(),
        notes,
    }
}

fn style_sheet(
    tokens: Tokens<'_>,
    kept: &BTreeSet<usize>,
    kind: Kind,
    heading: &str,
    notes: Vec<String>,
) -> Written {
    let (flavour, more) = match kind {
        Kind::Tailwind => (
            Flavour::Tailwind,
            "\n   Import it after Tailwind: @import \"tailwindcss\";",
        ),
        _ => (Flavour::Plain, ""),
    };
    let sheet = Sheet::new(tokens, flavour);
    let wishes = Wishes {
        follows_system: true,
        has_nested_themes: false,
    };
    let lines = sheet.write(Some(&sheet.with_followed(kept)), wishes);
    let heading = heading.replace("*/", "* /");
    Written {
        text: format!("/* {heading}{more} */\n\n{lines}"),
        count: kept.len(),
        notes,
    }
}

/// A theme that only says one thing.
pub(crate) fn one(axis: &Name, value: &Name) -> Theme {
    Theme(std::iter::once((axis.clone(), value.clone())).collect())
}

#[cfg(test)]
#[path = "vars_tests.rs"]
mod tests;
