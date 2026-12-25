//
//  Zoba
//  windows_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what is beside the tabs on Windows.

use serde_json::json;

use crate::shots::Shot;

#[test]
fn everything_a_menu_has_is_behind_one_button() {
    let mut shot = Shot::with_design(&[json!({"type": "rect", "w": 40, "h": 20})]);
    shot.click("menus");
    assert!(shot.with(|shell, _, cx| shell.read(cx).floats.read(cx).has("menus")));
    // The same button puts it away.
    shot.click("menus");
    assert!(!shot.with(|shell, _, cx| shell.read(cx).floats.read(cx).has("menus")));
}

#[test]
fn a_window_has_its_three_buttons() {
    let mut shot = Shot::blind();
    for (id, title) in [
        ("minimize", "Minimize"),
        ("maximize", "Maximize"),
        ("close", "Close"),
    ] {
        assert_eq!(shot.label(id), title);
    }
}
