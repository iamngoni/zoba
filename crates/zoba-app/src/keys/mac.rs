//
//  Zoba
//  mac.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! How a Mac tells shortcuts, and how it shows them.

/// What shows a file in the folder it is in.
pub(crate) const SHOW_FILE: &str = "Show in Finder";
/// What throws a file away.
pub(crate) const THROW_AWAY: &str = "Move to Trash";
/// Where it is then.
pub(crate) const TRASH: &str = "the Trash";

/// How a Mac tells what is typed with ⇧ on a key that has no letter: as what
/// that gives, without the ⇧.
const SHIFTED: [(&str, &str); 21] = [
    ("1", "!"),
    ("2", "@"),
    ("3", "#"),
    ("4", "$"),
    ("5", "%"),
    ("6", "^"),
    ("7", "&"),
    ("8", "*"),
    ("9", "("),
    ("0", ")"),
    ("-", "_"),
    ("=", "+"),
    ("[", "{"),
    ("]", "}"),
    ("\\", "|"),
    (";", ":"),
    ("'", "\""),
    (",", "<"),
    (".", ">"),
    ("/", "?"),
    ("`", "~"),
];

/// A shortcut the way the Mac tells it.
#[must_use]
pub fn typed(key: &str) -> String {
    let split = |keys: &str| {
        // The key itself can be a hyphen.
        let at = keys.len().checked_sub(1)?;
        let at = keys.get(..at)?.rfind('-')?;
        Some((keys.get(..=at)?.to_owned(), keys.get(at + 1..)?.to_owned()))
    };
    let Some((held, last)) = split(key) else {
        return key.to_owned();
    };
    let shifted = SHIFTED.iter().find(|(plain, _)| *plain == last);
    match shifted.filter(|_| held.contains("shift-") && !held.contains("ctrl-")) {
        Some((_, shifted)) => format!("{}{shifted}", held.replace("shift-", "")),
        None => key.to_owned(),
    }
}

/// A shortcut the way people read it.
#[must_use]
pub fn shown(key: &str) -> String {
    const HELD: [(&str, &str); 4] = [
        ("ctrl-", "⌃"),
        ("alt-", "⌥"),
        ("shift-", "⇧"),
        ("cmd-", "⌘"),
    ];
    let mut left = key;
    let mut held = Vec::new();
    while let Some((at, (word, _))) = HELD
        .iter()
        .enumerate()
        .find(|(_, (word, _))| left.starts_with(word) && left.len() > word.len())
    {
        held.push(at);
        left = &left[word.len()..];
    }
    held.sort_unstable();
    let held: String = held.into_iter().map(|at| HELD[at].1).collect();
    let own = match left {
        "backspace" => "⌫".to_owned(),
        "delete" => "⌦".to_owned(),
        "enter" => "⏎".to_owned(),
        "tab" => "⇥".to_owned(),
        "escape" => "Esc".to_owned(),
        other => other.to_uppercase(),
    };
    held + &own
}

#[cfg(test)]
#[path = "mac_tests.rs"]
mod tests;
