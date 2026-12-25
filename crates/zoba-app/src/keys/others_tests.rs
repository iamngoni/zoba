//
//  Zoba
//  others_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for shortcuts on Linux and Windows.

use super::*;
use crate::keys::{History, Palette, PreviousTab, Redo, key_of};

#[test]
fn ctrl_does_what_a_mac_has_another_key_for() {
    for (key, wanted) in [
        ("cmd-z", "ctrl-z"),
        ("cmd-shift-z", "ctrl-shift-z"),
        ("cmd-alt-k", "ctrl-alt-k"),
        ("cmd--", "ctrl--"),
        ("-", "-"),
        ("v", "v"),
        ("ctrl-tab", "ctrl-tab"),
        // Shift is in what is typed.
        ("cmd-shift-.", "ctrl->"),
        ("cmd-shift-]", "ctrl-}"),
        ("shift-1", "!"),
        // These would be taken.
        ("ctrl-cmd-m", "ctrl-alt-m"),
        ("ctrl-alt-t", "alt-shift-t"),
    ] {
        assert_eq!(typed(key), wanted, "{key}");
    }
}

#[test]
fn shortcuts_are_shown_as_words() {
    for (key, wanted) in [
        ("cmd-shift-z", "Ctrl+Shift+Z"),
        ("cmd-alt-k", "Ctrl+Alt+K"),
        ("cmd--", "Ctrl+-"),
        ("shift-1", "Shift+1"),
        ("shift-enter", "Shift+Enter"),
        ("backspace", "Backspace"),
        ("escape", "Esc"),
        ("v", "V"),
    ] {
        assert_eq!(shown(key), wanted, "{key}");
    }
    assert_eq!(key_of(&Palette).as_deref(), Some("Ctrl+K"));
    assert_eq!(key_of(&Redo).as_deref(), Some("Ctrl+Shift+Z"));
    assert_eq!(key_of(&PreviousTab).as_deref(), Some("Ctrl+Shift+["));
    assert_eq!(key_of(&History), None);
}
