//
//  Zoba
//  names.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Names that code can use, made from the ones people give.

use std::collections::HashSet;

/// How a language writes names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Case {
    /// `inkSoft`
    Camel,
    /// `InkSoft`
    Pascal,
    /// `ink_soft`
    Snake,
    /// `INK_SOFT`
    Shout,
    /// `ink-soft`
    Kebab,
}

/// The words of a name: it is taken apart at everything that isn't a letter
/// or a digit, and where a capital letter starts a word.
fn words(name: &str) -> Vec<String> {
    let letters: Vec<char> = name.chars().collect();
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    for (at, letter) in letters.iter().enumerate() {
        if !letter.is_alphanumeric() {
            words.extend((!word.is_empty()).then(|| std::mem::take(&mut word)));
            continue;
        }
        let before = at.checked_sub(1).map(|at| letters[at]);
        let after = letters.get(at + 1);
        let starts = letter.is_uppercase()
            && before.is_some_and(|before| {
                // In "HTMLPage" the page starts at its P.
                before.is_lowercase()
                    || before.is_numeric()
                    || (before.is_uppercase() && after.is_some_and(|after| after.is_lowercase()))
            });
        if starts && !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
        word.push(*letter);
    }
    words.extend((!word.is_empty()).then_some(word));
    words
}

fn capital(word: &str) -> String {
    let mut letters = word.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters.flat_map(char::to_lowercase)).collect()
}

impl Case {
    /// Writes a name this way. A name without a letter or digit comes out
    /// empty.
    pub fn of(self, name: &str) -> String {
        let words = words(name);
        let small = words.iter().map(|word| word.to_lowercase());
        match self {
            Self::Kebab => small.collect::<Vec<_>>().join("-"),
            Self::Snake => small.collect::<Vec<_>>().join("_"),
            Self::Shout => {
                let loud = words.iter().map(|word| word.to_uppercase());
                loud.collect::<Vec<_>>().join("_")
            }
            Self::Pascal => words.iter().map(|word| capital(word)).collect(),
            Self::Camel => {
                let rest = words.iter().skip(1).map(|word| capital(word));
                small.take(1).chain(rest).collect()
            }
        }
    }
}

/// Words that mean something in Dart, Swift or Rust, or that the code made
/// here uses itself.
const TAKEN: &str = "\
abstract actor any as assert associatedtype async await become box break case catch class const \
continue convenience crate default defer deinit do dyn else enum extends extension extern fallthrough \
false fileprivate final finally fn for func gen guard hashcode if impl import in indirect infix init \
inout internal is lazy lerp let loop macro match mod move mut mutating new nil nosuchmethod null of \
open operator override postfix precedencegroup prefix priv private protocol pub public ref repeat \
required rethrow rethrows return runtimetype self some static struct subscript super switch themes \
this throw throws tostring trait true try type typealias typeof union unowned unsafe unsized use var \
virtual void weak where while with yield";

fn is_taken(name: &str) -> bool {
    let name = name.replace('_', "");
    let mut taken = TAKEN.split(' ');
    taken.any(|taken| taken.eq_ignore_ascii_case(&name))
}

/// Gives each thing a name of its own that a language takes.
#[derive(Debug, Default)]
pub(crate) struct Names {
    /// In small letters, because some languages would only warn.
    given: HashSet<String>,
}

impl Names {
    /// Names that can't be given to anything.
    pub fn without<'a>(names: impl IntoIterator<Item = &'a str>) -> Self {
        Self {
            given: names.into_iter().map(str::to_lowercase).collect(),
        }
    }

    /// The name for something, which is a `kind`: a word that is added when
    /// the name alone can't be used.
    pub fn give(&mut self, name: &str, kind: &str, case: Case) -> String {
        let plain = case.of(name);
        let own = if plain.is_empty() {
            case.of(kind)
        } else if plain.starts_with(char::is_numeric) {
            case.of(&format!("{kind} {name}"))
        } else if is_taken(&plain) || self.given.contains(&plain.to_lowercase()) {
            case.of(&format!("{name} {kind}"))
        } else {
            plain
        };
        self.unique(&own, case)
    }

    fn unique(&mut self, own: &str, case: Case) -> String {
        let mut name = own.to_owned();
        let mut number = 2;
        while !self.given.insert(name.to_lowercase()) {
            name = match case {
                Case::Camel | Case::Pascal => format!("{own}{number}"),
                Case::Snake | Case::Shout => format!("{own}_{number}"),
                Case::Kebab => format!("{own}-{number}"),
            };
            number += 1;
        }
        name
    }

    /// The name of a variable in a style sheet, without its dashes. It stays
    /// as it was as far as it can, so people find it again.
    pub fn property(&mut self, name: &str) -> String {
        let mut own = String::with_capacity(name.len());
        for letter in name.chars() {
            if letter.is_alphanumeric() || letter == '_' {
                own.push(letter);
            } else if !own.ends_with('-') {
                own.push('-');
            }
        }
        let own = own.trim_matches('-');
        let own = if own.is_empty() { "var" } else { own };
        self.unique(own, Case::Kebab)
    }
}

#[cfg(test)]
#[path = "names_tests.rs"]
mod tests;
