//
//  Zoba
//  others.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! How Linux and Windows tell shortcuts, and how they show them. Ctrl does there
//! what ⌘ does on a Mac.

/// Shortcuts that would be the same as another one, or that belong to the
/// system, and what they are instead.
const INSTEAD: [(&str, &str); 7] = [
    // Ctrl is ⌘ already.
    ("ctrl-cmd-m", "ctrl-alt-m"),
    ("ctrl-cmd-alt-k", "ctrl-alt-shift-k"),
    // `cmd-alt-…` has these.
    ("ctrl-alt-h", "alt-shift-h"),
    ("ctrl-alt-v", "alt-shift-v"),
    ("ctrl-alt-t", "alt-shift-t"),
    // Desktops open a terminal with Ctrl+Alt+T, and lock with Ctrl+Alt+L.
    ("cmd-alt-t", "ctrl-alt-c"),
    ("cmd-alt-l", "ctrl-alt-l"),
];

/// The keys that give another sign with Shift, on the usual keyboard.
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

/// What a Mac's shortcut is here.
fn own(key: &str) -> String {
    let instead = INSTEAD.iter().find(|(own, _)| *own == key);
    instead.map_or_else(
        || key.replace("cmd-", "ctrl-"),
        |(_, own)| (*own).to_owned(),
    )
}

/// What is held, and the key itself, which can be a hyphen.
fn split(key: &str) -> (&str, &str) {
    let at = key.len().saturating_sub(1);
    let at = key.get(..at).and_then(|held| held.rfind('-'));
    key.split_at(at.map_or(0, |at| at + 1))
}

/// A shortcut the way the system tells it. What is typed with Shift on a key
/// that has no letter is told as what that gives, without the Shift.
#[must_use]
pub fn typed(key: &str) -> String {
    let own = own(key);
    let (held, last) = split(&own);
    let shifted = SHIFTED.iter().find(|(plain, _)| *plain == last);
    match shifted.filter(|_| held.contains("shift-")) {
        Some((_, shifted)) => format!("{}{shifted}", held.replace("shift-", "")),
        None => own,
    }
}

/// A shortcut the way people read it.
#[must_use]
pub fn shown(key: &str) -> String {
    const HELD: [(&str, &str); 3] = [("ctrl-", "Ctrl"), ("alt-", "Alt"), ("shift-", "Shift")];
    let own = own(key);
    let (held, last) = split(&own);
    let last = match last {
        "backspace" => "Backspace".to_owned(),
        "delete" => "Del".to_owned(),
        "enter" => "Enter".to_owned(),
        "tab" => "Tab".to_owned(),
        "escape" => "Esc".to_owned(),
        other => other.to_uppercase(),
    };
    let held = HELD.iter().filter(|(word, _)| held.contains(word));
    let words: Vec<&str> = held.map(|(_, name)| *name).chain([&*last]).collect();
    words.join("+")
}

#[cfg(test)]
#[path = "others_tests.rs"]
mod tests;
