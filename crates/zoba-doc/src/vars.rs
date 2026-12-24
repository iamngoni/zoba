//
//  Zoba
//  vars.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Looks variables up, for a theme.

use std::collections::HashMap;

use zoba_file::{Bind, Color, Name, Real, TextValue, Theme, Var, VarValue};

use crate::Document;

/// How many variables may follow each other before it counts as a loop.
const LONGEST: usize = 16;

/// The variables of one design, by name.
#[derive(Debug)]
pub struct VarTable<'a> {
    doc: &'a Document,
    by_name: HashMap<&'a str, &'a Var>,
    /// The first value of every axis.
    plain: Theme,
}

impl<'a> VarTable<'a> {
    /// Lists a design's variables.
    #[must_use]
    pub fn new(doc: &'a Document) -> Self {
        let plain = doc
            .axes()
            .iter()
            .filter_map(|axis| Some((axis.name.clone(), axis.values.first()?.clone())));
        Self {
            doc,
            by_name: doc.vars().iter().map(|var| (&*var.name, &**var)).collect(),
            plain: Theme(plain.collect()),
        }
    }

    /// The value of every axis, for a part of the design that sets some.
    #[must_use]
    pub fn theme(&self, set: &Theme) -> Theme {
        self.plain.with(set)
    }

    /// What a variable comes to, following it to the end. `kit:name` is a
    /// library's variable.
    ///
    /// `None` when it isn't there, or follows itself.
    #[must_use]
    pub fn value(&self, name: &str, theme: &Theme) -> Option<&'a VarValue> {
        let mut doc = self.doc;
        let mut name: Name = name.into();
        for _ in 0..LONGEST {
            let var = if std::ptr::eq(doc, self.doc)
                && let Some(var) = self.by_name.get(&*name)
            {
                *var
            } else if let Some(var) = doc.var(&name) {
                var
            } else {
                let (library, rest) = name.split_once(':')?;
                doc = doc.linked().get(library)?;
                name = rest.into();
                continue;
            };
            let value = var.value_in(theme);
            match value.follows() {
                None => return Some(value),
                Some(next) => name = next.clone(),
            }
        }
        None
    }

    /// Whether a variable follows itself in the end, so that it comes to
    /// nothing.
    #[must_use]
    pub fn is_ring(&self, name: &str, theme: &Theme) -> bool {
        let mut seen: Vec<&str> = Vec::new();
        let mut next = self.by_name.get(name).copied();
        while let Some(var) = next {
            if seen.contains(&&*var.name) {
                return true;
            }
            seen.push(&var.name);
            let name = var.value_in(theme).follows();
            next = name.and_then(|name| self.by_name.get(&**name).copied());
        }
        false
    }

    /// A colour, or the colour of its variable.
    #[must_use]
    pub fn color(&self, bind: &Bind<Color>, theme: &Theme) -> Option<Color> {
        match bind {
            Bind::Is(color) => Some(*color),
            Bind::Var(name) => match self.value(name, theme)? {
                VarValue::Color(Bind::Is(color)) => Some(*color),
                _ => None,
            },
        }
    }

    /// A number, or the number of its variable.
    #[must_use]
    pub fn number(&self, bind: &Bind<Real>, theme: &Theme) -> Option<f64> {
        match bind {
            Bind::Is(number) => Some(number.get()),
            Bind::Var(name) => match self.value(name, theme)? {
                VarValue::Number(Bind::Is(number)) => Some(number.get()),
                _ => None,
            },
        }
    }

    /// On or off, or what its variable says.
    #[must_use]
    pub fn toggle(&self, bind: &Bind<bool>, theme: &Theme) -> Option<bool> {
        match bind {
            Bind::Is(on) => Some(*on),
            Bind::Var(name) => match self.value(name, theme)? {
                VarValue::Toggle(Bind::Is(on)) => Some(*on),
                _ => None,
            },
        }
    }

    /// The words of a variable. A number is written out.
    #[must_use]
    pub fn words(&self, name: &str, theme: &Theme) -> Option<std::sync::Arc<str>> {
        match self.value(name, theme)? {
            VarValue::Text(TextValue::Is(words)) => Some(words.clone()),
            VarValue::Number(Bind::Is(number)) => Some(number.to_string().into()),
            _ => None,
        }
    }
}

#[cfg(test)]
#[path = "vars_tests.rs"]
mod tests;
