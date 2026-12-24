//
//  Zoba
//  number.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Numbers, the way people read and type them.
//!
//! A field takes a sum as well as a number: `390-2*20` is 350, and `+8` or
//! `/2` works from what is there now.

/// Units that say nothing new, because the field knows its own.
const UNITS: [&str; 5] = ["px", "pt", "%", "°", "x"];

/// Sums that are nested deeper than this are a mistake.
const DEEPEST: usize = 32;

/// A number the way a field shows it: with at most 2 decimals.
#[must_use]
pub fn show(value: f64) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    // There is no less than nothing.
    if rounded == 0.0 {
        "0".to_owned()
    } else {
        rounded.to_string()
    }
}

/// What somebody typed for a number, `now` being what it is. Sums work, and
/// one that starts with `+`, `*` or `/` goes on from there. `None` when it
/// isn't a number.
#[must_use]
pub fn read(words: &str, now: Option<f64>) -> Option<f64> {
    let words = words.trim();
    let mut sum = Sum {
        left: words,
        depth: 0,
    };
    let is_further = words.starts_with(['+', '*', '/', '×', '÷']);
    let value = if is_further {
        sum.go_on(now?)?
    } else {
        sum.whole()?
    };
    (sum.left.is_empty() && value.is_finite()).then_some(value)
}

/// The same for several of them, with a comma or a space between.
#[must_use]
pub fn read_all(words: &str) -> Option<Vec<f64>> {
    let parts: Vec<&str> = if words.contains([',', ';']) {
        words.split([',', ';']).collect()
    } else {
        words.split_whitespace().collect()
    };
    let all: Option<Vec<f64>> = parts.into_iter().map(|part| read(part, None)).collect();
    all.filter(|all| !all.is_empty())
}

/// A sum that is being worked out.
struct Sum<'a> {
    left: &'a str,
    depth: usize,
}

impl Sum<'_> {
    fn skip_spaces(&mut self) {
        self.left = self.left.trim_start();
    }

    /// Takes one of these signs, if one comes next.
    fn take(&mut self, signs: &[char]) -> Option<char> {
        self.skip_spaces();
        let next = self.left.chars().next().filter(|own| signs.contains(own))?;
        self.left = &self.left[next.len_utf8()..];
        Some(next)
    }

    /// Everything that is added up.
    fn whole(&mut self) -> Option<f64> {
        let first = self.product()?;
        self.terms(first)
    }

    fn terms(&mut self, mut value: f64) -> Option<f64> {
        while let Some(sign) = self.take(&['+', '-', '−']) {
            let next = self.product()?;
            value += if sign == '+' { next } else { -next };
        }
        self.skip_spaces();
        Some(value)
    }

    /// Everything that is multiplied.
    fn product(&mut self) -> Option<f64> {
        let first = self.one()?;
        self.factors(first)
    }

    fn factors(&mut self, mut value: f64) -> Option<f64> {
        while let Some(sign) = self.take(&['*', '×', '/', '÷']) {
            let next = self.one()?;
            value = if matches!(sign, '*' | '×') {
                value * next
            } else {
                value / next
            };
        }
        Some(value)
    }

    /// The rest of a sum whose first number is already there.
    fn go_on(&mut self, now: f64) -> Option<f64> {
        let first = self.factors(now)?;
        self.terms(first)
    }

    /// One number, or a sum between brackets.
    fn one(&mut self) -> Option<f64> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return None;
        }
        let value = if self.take(&['(']).is_some() {
            let inside = self.whole()?;
            self.take(&[')'])?;
            inside
        } else if let Some(sign) = self.take(&['-', '−', '+']) {
            let own = self.one()?;
            if sign == '+' { own } else { -own }
        } else {
            self.digits()?
        };
        self.depth -= 1;
        Some(value)
    }

    fn digits(&mut self) -> Option<f64> {
        self.skip_spaces();
        let is_part = |own: char| own.is_ascii_digit() || matches!(own, '.' | ',');
        let end = self
            .left
            .find(|own: char| !is_part(own))
            .unwrap_or(self.left.len());
        let (own, rest) = self.left.split_at(end);
        // Some people write 12,5.
        let value = own.replace(',', ".").parse().ok()?;
        let unit = UNITS.iter().find(|unit| rest.starts_with(**unit));
        self.left = unit.map_or(rest, |unit| &rest[unit.len()..]);
        Some(value)
    }
}

#[cfg(test)]
#[path = "number_tests.rs"]
mod tests;
