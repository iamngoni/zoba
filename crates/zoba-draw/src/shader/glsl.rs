//
//  Zoba
//  glsl.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Reads GLSL: splits it into words, and does what its `#` lines say.

use std::{
    collections::{HashMap, HashSet},
    ops::Range,
    sync::Arc,
};

use super::ShaderError;

/// The most words a shader may have once its macros are written out. A few
/// lines of macros can ask for billions.
const MOST_WORDS: usize = 200_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Word,
    Number,
    Sign,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Token {
    pub kind: Kind,
    pub text: Arc<str>,
    /// Where it is in the file, counted from 1.
    pub line: u32,
    /// The same, but lines that end in `\` go on as one.
    row: u32,
    /// Whether it touches the one before it.
    joined: bool,
}

impl Token {
    pub fn is(&self, text: &str) -> bool {
        &*self.text == text
    }

    /// A word that takes the place of another.
    pub fn with(&self, text: &str) -> Self {
        Self {
            text: text.into(),
            ..self.clone()
        }
    }
}

/// The words of a shader after its macros and conditions are worked out.
pub(super) fn read(source: &str) -> Result<Vec<Token>, ShaderError> {
    Macros::default().run(&split(source)?)
}

const SIGNS: [&str; 21] = [
    "<<=", ">>=", "++", "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "==", "!=", "<=",
    ">=", "&&", "||", "^^", "<<", ">>",
];

fn split(source: &str) -> Result<Vec<Token>, ShaderError> {
    let mut tokens = Vec::new();
    let (mut line, mut row) = (1, 1);
    let mut rest = source;
    let mut joined = false;
    while let Some(first) = rest.chars().next() {
        if let Some(after) = rest
            .strip_prefix("\\\r\n")
            .or_else(|| rest.strip_prefix("\\\n"))
        {
            line += 1;
            rest = after;
            joined = false;
            continue;
        }
        if first == '\n' {
            line += 1;
            row = line;
        }
        if first.is_whitespace() {
            rest = &rest[first.len_utf8()..];
            joined = false;
            continue;
        }
        if rest.starts_with("//") {
            rest = &rest[rest.find('\n').unwrap_or(rest.len())..];
            joined = false;
            continue;
        }
        if let Some(comment) = rest.strip_prefix("/*") {
            let Some(end) = comment.find("*/") else {
                return Err(ShaderError::at(
                    line,
                    "a comment that starts here never ends",
                ));
            };
            line += u32::try_from(comment[..end].matches('\n').count()).unwrap_or(0);
            rest = &comment[end + 2..];
            joined = false;
            continue;
        }
        let (kind, length) = if first.is_ascii_alphabetic() || first == '_' {
            let end = rest.find(|letter: char| !letter.is_ascii_alphanumeric() && letter != '_');
            (Kind::Word, end.unwrap_or(rest.len()))
        } else if first.is_ascii_digit() || starts_fraction(rest) {
            (Kind::Number, number(rest))
        } else {
            let sign = SIGNS.iter().find(|sign| rest.starts_with(**sign));
            (Kind::Sign, sign.map_or(first.len_utf8(), |sign| sign.len()))
        };
        let (text, after) = rest.split_at(length);
        tokens.push(Token {
            kind,
            text: if kind == Kind::Number {
                plain(text).into()
            } else {
                text.into()
            },
            line,
            row,
            joined,
        });
        rest = after;
        joined = true;
    }
    Ok(tokens)
}

fn starts_fraction(text: &str) -> bool {
    text.strip_prefix('.')
        .is_some_and(|rest| rest.starts_with(|letter: char| letter.is_ascii_digit()))
}

/// How long the number at the start is.
fn number(text: &str) -> usize {
    if text.starts_with("0x") || text.starts_with("0X") {
        let digits = text[2..].find(|letter: char| !letter.is_ascii_alphanumeric());
        return digits.map_or(text.len(), |digits| digits + 2);
    }
    let bytes = text.as_bytes();
    let mut at = 0;
    while let Some(byte) = bytes.get(at) {
        let is_sign = matches!(byte, b'+' | b'-') && matches!(bytes[at - 1], b'e' | b'E');
        if !(byte.is_ascii_alphanumeric() || *byte == b'.' || is_sign) {
            break;
        }
        at += 1;
    }
    at
}

/// A number the way Skia writes it: `1.` is `1.0`, and `2.0f` is `2.0`.
fn plain(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    if lower.starts_with("0x") {
        return lower.trim_end_matches('u').to_owned();
    }
    let lower = lower.trim_end_matches(['f', 'l', 'u']);
    let (digits, power) = lower.split_once('e').unwrap_or((lower, ""));
    let mut plain = String::new();
    if digits.starts_with('.') {
        plain.push('0');
    }
    plain.push_str(digits);
    if digits.ends_with('.') {
        plain.push('0');
    }
    if !power.is_empty() {
        plain.push('e');
        plain.push_str(power);
    }
    plain
}

#[derive(Clone)]
struct Macro {
    /// What it takes, for one that is used like a function.
    params: Option<Vec<Arc<str>>>,
    body: Vec<Token>,
}

/// One `#if` that hasn't ended.
struct Branch {
    line: u32,
    /// Whether what is inside it now counts.
    open: bool,
    /// Whether one of its parts has counted already.
    done: bool,
}

struct Macros {
    known: HashMap<Arc<str>, Macro>,
    written: usize,
}

impl Default for Macros {
    fn default() -> Self {
        let one = |name: &str, value: &str| {
            let body = split(value).unwrap_or_default();
            (Arc::from(name), Macro { params: None, body })
        };
        Self {
            known: HashMap::from([
                one("GL_ES", "1"),
                one("__VERSION__", "100"),
                one("GL_FRAGMENT_PRECISION_HIGH", "1"),
                one("GL_OES_standard_derivatives", "1"),
            ]),
            written: 0,
        }
    }
}

impl Macros {
    fn run(&mut self, tokens: &[Token]) -> Result<Vec<Token>, ShaderError> {
        let mut out = Vec::new();
        let mut branches: Vec<Branch> = Vec::new();
        let mut plain = Vec::new();
        for row in tokens.chunk_by(|a, b| a.row == b.row) {
            if !row[0].is("#") {
                if branches.iter().all(|branch| branch.open) {
                    plain.extend_from_slice(row);
                }
                continue;
            }
            out.extend(self.expand(&std::mem::take(&mut plain), &HashSet::new())?);
            self.directive(row, &mut branches)?;
        }
        out.extend(self.expand(&plain, &HashSet::new())?);
        match branches.first() {
            Some(branch) => Err(ShaderError::at(branch.line, "this #if has no #endif")),
            None => Ok(out),
        }
    }

    fn directive(&mut self, row: &[Token], branches: &mut Vec<Branch>) -> Result<(), ShaderError> {
        let line = row[0].line;
        let wrong = |message: &str| ShaderError::at(line, message);
        let Some(name) = row.get(1) else {
            return Ok(());
        };
        let rest = &row[2..];
        let counts = branches.iter().all(|branch| branch.open);
        let is_known = |this: &Self| {
            rest.first()
                .map(|name| this.known.contains_key(&name.text))
                .ok_or_else(|| wrong("a name is missing here"))
        };
        match &*name.text {
            "ifdef" | "ifndef" | "if" => {
                let open = counts
                    && match &*name.text {
                        "ifdef" => is_known(self)?,
                        "ifndef" => !is_known(self)?,
                        _ => self.holds(rest, line)?,
                    };
                branches.push(Branch {
                    line,
                    open,
                    // Nothing in it counts when what it is in doesn't.
                    done: open || !counts,
                });
            }
            "elif" => {
                let done = branches
                    .last()
                    .ok_or_else(|| wrong("this #elif has no #if"))?
                    .done;
                let open = !done && self.holds(rest, line)?;
                if let Some(branch) = branches.last_mut() {
                    branch.open = open;
                    branch.done |= open;
                }
            }
            "else" => {
                let branch = branches
                    .last_mut()
                    .ok_or_else(|| wrong("this #else has no #if"))?;
                branch.open = !branch.done;
                branch.done = true;
            }
            "endif" => {
                branches
                    .pop()
                    .ok_or_else(|| wrong("this #endif has no #if"))?;
            }
            _ if !counts => {}
            "define" => self.define(rest).ok_or_else(|| {
                wrong("a macro looks like `#define NAME value` or `#define NAME(a, b) value`")
            })?,
            "undef" => {
                if let Some(name) = rest.first() {
                    self.known.remove(&name.text);
                }
            }
            "error" => {
                let words: Vec<_> = rest.iter().map(|word| &*word.text).collect();
                return Err(wrong(&words.join(" ")));
            }
            // What these ask for is either so already or can't be had.
            "version" | "extension" | "pragma" | "line" => {}
            other => return Err(wrong(&format!("`#{other}` isn't something GLSL knows"))),
        }
        Ok(())
    }

    fn define(&mut self, rest: &[Token]) -> Option<()> {
        let (name, rest) = rest.split_first()?;
        if name.kind != Kind::Word {
            return None;
        }
        // Only a bracket that touches the name starts a list.
        let takes_some = rest.first().is_some_and(|next| next.is("(") && next.joined);
        let (params, body) = if takes_some {
            let end = rest.iter().position(|token| token.is(")"))?;
            let params = rest[1..end]
                .iter()
                .filter(|token| token.kind == Kind::Word)
                .map(|token| token.text.clone())
                .collect();
            (Some(params), &rest[end + 1..])
        } else {
            (None, rest)
        };
        let body = body.to_vec();
        self.known.insert(name.text.clone(), Macro { params, body });
        Some(())
    }

    /// Writes out every macro, except those being written out already.
    fn expand(
        &mut self,
        tokens: &[Token],
        busy: &HashSet<Arc<str>>,
    ) -> Result<Vec<Token>, ShaderError> {
        let mut out = Vec::with_capacity(tokens.len());
        let mut at = 0;
        while let Some(token) = tokens.get(at) {
            at += 1;
            let known = (token.kind == Kind::Word && !busy.contains(&token.text))
                .then(|| self.known.get(&token.text).cloned())
                .flatten();
            let Some(own) = known else {
                self.written += 1;
                if self.written > MOST_WORDS {
                    return Err(ShaderError::at(
                        token.line,
                        "the macros here never seem to end",
                    ));
                }
                out.push(token.clone());
                continue;
            };
            let mut body = own.body;
            if let Some(params) = &own.params {
                // Without brackets it is only a name.
                if !tokens.get(at).is_some_and(|next| next.is("(")) {
                    out.push(token.clone());
                    continue;
                }
                let Some((args, end)) = arguments(tokens, at) else {
                    return Err(ShaderError::at(
                        token.line,
                        "a bracket is never closed here",
                    ));
                };
                at = end;
                let takes_nothing = params.is_empty() && args.len() == 1 && args[0].is_empty();
                if args.len() != params.len() && !takes_nothing {
                    let message = format!(
                        "`{}` takes {} values, and was given {}",
                        token.text,
                        params.len(),
                        args.len()
                    );
                    return Err(ShaderError::at(token.line, &message));
                }
                let mut values = HashMap::new();
                for (param, arg) in params.iter().zip(args) {
                    values.insert(param.clone(), self.expand(&tokens[arg], busy)?);
                }
                body = body
                    .into_iter()
                    .flat_map(|token| match values.get(&token.text) {
                        Some(value) if token.kind == Kind::Word => value.clone(),
                        _ => vec![token],
                    })
                    .collect();
            }
            for word in &mut body {
                word.line = token.line;
            }
            let mut busy = busy.clone();
            busy.insert(token.text.clone());
            out.extend(self.expand(&body, &busy)?);
        }
        Ok(out)
    }

    /// Works out what an `#if` says.
    fn holds(&mut self, rest: &[Token], line: u32) -> Result<bool, ShaderError> {
        // `defined(NAME)` asks about the name itself.
        let mut asked = Vec::new();
        let mut at = 0;
        while let Some(token) = rest.get(at) {
            at += 1;
            if !token.is("defined") {
                asked.push(token.clone());
                continue;
            }
            let bracket = usize::from(rest.get(at).is_some_and(|next| next.is("(")));
            let name = rest
                .get(at + bracket)
                .ok_or_else(|| ShaderError::at(line, "`defined` needs a name"))?;
            let known = self.known.contains_key(&name.text);
            asked.push(Token {
                kind: Kind::Number,
                ..name.with(if known { "1" } else { "0" })
            });
            at += 1 + bracket * 2;
        }
        let words = self.expand(&asked, &HashSet::new())?;
        let mut sum = Sum {
            words: &words,
            at: 0,
        };
        let value = sum.either(0);
        match value {
            Some(value) if sum.at == words.len() => Ok(value != 0),
            _ => Err(ShaderError::at(line, "this condition can't be worked out")),
        }
    }
}

/// Where the values between brackets that open at `at` are, and the place after
/// them.
pub(super) fn arguments(tokens: &[Token], at: usize) -> Option<(Vec<Range<usize>>, usize)> {
    let mut depth = 0;
    let mut args = Vec::new();
    let mut start = at + 1;
    for (place, token) in tokens.iter().enumerate().skip(at) {
        match &*token.text {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => {
                depth -= 1;
                if depth == 0 {
                    args.push(start..place);
                    return Some((args, place + 1));
                }
            }
            "," if depth == 1 => {
                args.push(start..place);
                start = place + 1;
            }
            _ => {}
        }
    }
    None
}

/// A condition being worked out, a word at a time.
struct Sum<'a> {
    words: &'a [Token],
    at: usize,
}

/// What binds loosely comes first.
const ORDER: [&[&str]; 6] = [
    &["||"],
    &["&&"],
    &["==", "!="],
    &["<", ">", "<=", ">="],
    &["+", "-"],
    &["*", "/", "%"],
];

impl Sum<'_> {
    fn next(&mut self, wanted: &[&str]) -> Option<Arc<str>> {
        let word = self.words.get(self.at)?;
        wanted.contains(&&*word.text).then(|| {
            self.at += 1;
            word.text.clone()
        })
    }

    fn either(&mut self, level: usize) -> Option<i64> {
        let Some(signs) = ORDER.get(level) else {
            return self.one();
        };
        let mut left = self.either(level + 1)?;
        while let Some(sign) = self.next(signs) {
            let right = self.either(level + 1)?;
            left = match &*sign {
                "||" => i64::from(left != 0 || right != 0),
                "&&" => i64::from(left != 0 && right != 0),
                "==" => i64::from(left == right),
                "!=" => i64::from(left != right),
                "<" => i64::from(left < right),
                ">" => i64::from(left > right),
                "<=" => i64::from(left <= right),
                ">=" => i64::from(left >= right),
                "+" => left.checked_add(right)?,
                "-" => left.checked_sub(right)?,
                "*" => left.checked_mul(right)?,
                "/" => left.checked_div(right)?,
                _ => left.checked_rem(right)?,
            };
        }
        Some(left)
    }

    fn one(&mut self) -> Option<i64> {
        if let Some(sign) = self.next(&["!", "-", "+"]) {
            let value = self.one()?;
            return Some(match &*sign {
                "!" => i64::from(value == 0),
                "-" => value.checked_neg()?,
                _ => value,
            });
        }
        if self.next(&["("]).is_some() {
            let value = self.either(0)?;
            self.next(&[")"])?;
            return Some(value);
        }
        let word = self.words.get(self.at)?;
        self.at += 1;
        match word.kind {
            Kind::Number => match word.text.strip_prefix("0x") {
                Some(digits) => i64::from_str_radix(digits, 16).ok(),
                None => word.text.parse().ok(),
            },
            // A name nobody defined is nothing.
            Kind::Word => Some(0),
            Kind::Sign => None,
        }
    }
}

#[cfg(test)]
#[path = "glsl_tests.rs"]
mod tests;
