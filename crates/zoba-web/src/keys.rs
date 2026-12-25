//
//  Zoba
//  keys.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Keys, as somebody presses them.

use serde_json::{Value as Json, json};

/// Keys that are held while another one is pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "a keyboard has four such keys, and each is up or down"
)]
pub struct Held {
    /// Option.
    pub alt: bool,
    /// Control.
    pub ctrl: bool,
    /// Command.
    pub cmd: bool,
    /// Shift.
    pub shift: bool,
}

impl Held {
    /// As the protocol counts them.
    pub(crate) fn bits(self) -> u8 {
        u8::from(self.alt)
            | u8::from(self.ctrl) << 1
            | u8::from(self.cmd) << 2
            | u8::from(self.shift) << 3
    }
}

/// A key with those that are held.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Combo {
    /// Those that are held.
    pub held: Held,
    /// The key's name, such as `Enter` or `a`, as pages know it.
    pub key: String,
}

/// Keys that write nothing: other names, what pages call them, their number on
/// Windows, which old pages look at, and what they write after all.
const NAMED: [(&[&str], &str, u16, &str); 16] = [
    (&["enter", "return"], "Enter", 13, "\r"),
    (&["tab"], "Tab", 9, ""),
    (&["escape", "esc"], "Escape", 27, ""),
    (&["backspace"], "Backspace", 8, ""),
    (&["delete", "del"], "Delete", 46, ""),
    (&["space", "spacebar"], " ", 32, " "),
    (&["up", "arrowup"], "ArrowUp", 38, ""),
    (&["down", "arrowdown"], "ArrowDown", 40, ""),
    (&["left", "arrowleft"], "ArrowLeft", 37, ""),
    (&["right", "arrowright"], "ArrowRight", 39, ""),
    (&["home"], "Home", 36, ""),
    (&["end"], "End", 35, ""),
    (&["pageup", "pgup"], "PageUp", 33, ""),
    (&["pagedown", "pgdn"], "PageDown", 34, ""),
    (&["insert"], "Insert", 45, ""),
    (&["capslock"], "CapsLock", 20, ""),
];

/// What some combinations do in a field on a Mac. The system tells programs
/// that, and nobody else is there to do it.
const EDITS: [(Held, &str, &str); 14] = {
    const NONE: Held = Held {
        alt: false,
        ctrl: false,
        cmd: false,
        shift: false,
    };
    const CMD: Held = Held { cmd: true, ..NONE };
    const ALT: Held = Held { alt: true, ..NONE };
    const BOTH: Held = Held { shift: true, ..CMD };
    [
        (CMD, "a", "selectAll"),
        (CMD, "c", "copy"),
        (CMD, "x", "cut"),
        (CMD, "v", "paste"),
        (CMD, "z", "undo"),
        (BOTH, "z", "redo"),
        (CMD, "ArrowLeft", "moveToLeftEndOfLine"),
        (CMD, "ArrowRight", "moveToRightEndOfLine"),
        (CMD, "ArrowUp", "moveToBeginningOfDocument"),
        (CMD, "ArrowDown", "moveToEndOfDocument"),
        (CMD, "Backspace", "deleteToBeginningOfLine"),
        (ALT, "ArrowLeft", "moveWordLeft"),
        (ALT, "ArrowRight", "moveWordRight"),
        (ALT, "Backspace", "deleteWordBackward"),
    ]
};

impl Combo {
    /// Reads one such as `Enter`, `cmd+shift+z` or `⌘A`.
    ///
    /// # Errors
    ///
    /// Gives the part that isn't a key.
    pub fn read(words: &str) -> Result<Self, String> {
        let words = match words.trim() {
            // The space bar itself.
            "" if words.starts_with(' ') => " ",
            own => own,
        };
        let mut held = Held::default();
        let mut rest = words;
        loop {
            let sign = rest.chars().next().filter(|_| rest.chars().count() > 1);
            match sign {
                Some('⌘') => held.cmd = true,
                Some('⇧') => held.shift = true,
                Some('⌥') => held.alt = true,
                Some('⌃') => held.ctrl = true,
                _ => {
                    // The plus itself can be the key, as in `cmd++`.
                    let Some((name, more)) = rest.split_once(['+', '-']) else {
                        break;
                    };
                    match name.trim().to_lowercase().as_str() {
                        // The last ones are what a shortcut is on every system.
                        "cmd" | "command" | "meta" | "super" | "mod" | "controlormeta"
                        | "cmdorctrl" => held.cmd = true,
                        "ctrl" | "control" => held.ctrl = true,
                        "alt" | "option" | "opt" => held.alt = true,
                        "shift" => held.shift = true,
                        _ => break,
                    }
                    rest = more;
                    continue;
                }
            }
            rest = &rest[sign.map_or(0, char::len_utf8)..];
        }
        let rest = if rest == " " { rest } else { rest.trim() };
        let lower = rest.to_lowercase();
        let named = NAMED.iter().find(|(names, ..)| names.contains(&&*lower));
        let key = if let Some((_, key, ..)) = named {
            (*key).to_owned()
        } else if rest.chars().count() == 1 {
            // A letter is written large with ⇧, and only then.
            match (held.shift, held.cmd || held.ctrl) {
                (true, _) => rest.to_uppercase(),
                (false, true) => lower,
                (false, false) => rest.to_owned(),
            }
        } else if is_function_key(&lower) {
            lower.to_uppercase()
        } else {
            return Err(if rest.is_empty() { words } else { rest }.to_owned());
        };
        Ok(Self { held, key })
    }

    /// What is held here for it. Where there is no ⌘, ⌃ does what that does.
    const fn held_here(&self) -> Held {
        let mut held = self.held;
        if cfg!(not(target_os = "macos")) && held.cmd {
            held.cmd = false;
            held.ctrl = true;
        }
        held
    }

    /// What a browser hears when it is pressed and when it is let go.
    pub(crate) fn events(&self) -> [Json; 2] {
        let named = NAMED.iter().find(|(_, key, ..)| *key == self.key);
        let letter = self.key.chars().next().filter(|_| named.is_none());
        let number = named.map_or_else(|| number_of(&self.key), |(.., number, _)| *number);
        let shift = |edit: &Held| *edit == self.held;
        // Elsewhere the browser knows by itself.
        let edits = EDITS.iter().filter(|_| cfg!(target_os = "macos"));
        let edits = edits.filter(|(held, key, _)| {
            shift(held)
                && *key
                    == if letter.is_some() {
                        self.key.to_lowercase()
                    } else {
                        self.key.clone()
                    }
        });
        let edits: Vec<&str> = edits.map(|(.., edit)| *edit).collect();
        let writes = match named {
            Some((.., text)) => (*text).to_owned(),
            None if is_function_key(&self.key.to_lowercase()) => String::new(),
            None => self.key.clone(),
        };
        let is_shortcut = self.held.cmd || self.held.ctrl;
        let text = if is_shortcut { "" } else { &writes };
        let base = |kind: &str| {
            json!({
                "type": kind,
                "key": self.key,
                "code": code_of(&self.key),
                "windowsVirtualKeyCode": number,
                "nativeVirtualKeyCode": number,
                "modifiers": self.held_here().bits(),
            })
        };
        let mut down = base(if text.is_empty() {
            "rawKeyDown"
        } else {
            "keyDown"
        });
        if !text.is_empty() {
            down["text"] = json!(text);
            down["unmodifiedText"] = json!(text);
        }
        if !edits.is_empty() {
            down["commands"] = json!(edits);
        }
        [down, base("keyUp")]
    }
}

fn is_function_key(name: &str) -> bool {
    let number = name
        .strip_prefix('f')
        .and_then(|rest| rest.parse::<u8>().ok());
    number.is_some_and(|number| (1..=24).contains(&number))
}

/// The number of a key on Windows.
fn number_of(key: &str) -> u16 {
    if let Some(number) = key
        .strip_prefix('F')
        .and_then(|rest| rest.parse::<u16>().ok())
    {
        return 111 + number;
    }
    let letter = key.chars().next().unwrap_or_default().to_ascii_uppercase();
    if letter.is_ascii_alphanumeric() {
        u16::try_from(u32::from(letter)).unwrap_or(0)
    } else {
        0
    }
}

/// Which key on the board it is.
fn code_of(key: &str) -> String {
    let letter = key.chars().next().unwrap_or_default();
    match key {
        " " => "Space".to_owned(),
        _ if key.chars().count() > 1 => key.to_owned(),
        _ if letter.is_ascii_alphabetic() => format!("Key{}", letter.to_ascii_uppercase()),
        _ if letter.is_ascii_digit() => format!("Digit{letter}"),
        _ => String::new(),
    }
}

#[cfg(test)]
#[path = "keys_tests.rs"]
mod tests;
