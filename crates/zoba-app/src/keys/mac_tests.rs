//
//  Zoba
//  mac_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for shortcuts on a Mac.

use super::*;
use crate::keys::{History, Palette, PreviousTab, key_of};

#[test]
fn what_is_typed_with_shift_is_told_the_way_the_mac_does() {
    for (key, wanted) in [
        ("cmd-shift-.", "cmd->"),
        ("shift-1", "!"),
        ("cmd-shift-]", "cmd-}"),
        ("cmd-shift-=", "cmd-+"),
        ("shift-/", "?"),
        // Letters keep it.
        ("cmd-shift-z", "cmd-shift-z"),
        ("shift-p", "shift-p"),
        ("shift-tab", "shift-tab"),
        // And so does everything with ⌃, or without ⇧.
        ("ctrl-shift-tab", "ctrl-shift-tab"),
        ("cmd--", "cmd--"),
        ("cmd-/", "cmd-/"),
        ("-", "-"),
        ("v", "v"),
    ] {
        assert_eq!(typed(key), wanted, "{key}");
    }
}

#[test]
fn shortcuts_are_shown_the_way_menus_do() {
    for (key, wanted) in [
        ("cmd-shift-z", "⇧⌘Z"),
        ("cmd-alt-k", "⌥⌘K"),
        ("ctrl-cmd-alt-k", "⌃⌥⌘K"),
        ("cmd--", "⌘-"),
        ("-", "-"),
        ("shift-1", "⇧1"),
        ("backspace", "⌫"),
        ("shift-enter", "⇧⏎"),
        ("shift-tab", "⇧⇥"),
        ("escape", "Esc"),
        ("v", "V"),
    ] {
        assert_eq!(shown(key), wanted, "{key}");
    }
    assert_eq!(key_of(&Palette).as_deref(), Some("⌘K"));
    assert_eq!(key_of(&PreviousTab).as_deref(), Some("⇧⌘["));
    assert_eq!(key_of(&History), None);
}
