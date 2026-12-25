//
//  Zoba
//  linux_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what is beside the tabs on Linux.

use gpui_kit::WindowControls;
use proptest::{prelude::*, test_runner::RngSeed};
use serde_json::json;

use super::*;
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

fn all_buttons() -> [Option<WindowButton>; 3] {
    [
        Some(WindowButton::Close),
        Some(WindowButton::Minimize),
        Some(WindowButton::Maximize),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, rng_seed: RngSeed::Fixed(25), ..ProptestConfig::default() })]

    #[test]
    fn buttons_stay_where_the_user_has_them(minimize in any::<bool>(), maximize in any::<bool>(), is_left in any::<bool>()) {
        let empty = [None; 3];
        let (left, right) = if is_left { (all_buttons(), empty) } else { (empty, all_buttons()) };
        let layout = WindowButtonLayout { left, right };
        let can = WindowControls { minimize, maximize, ..WindowControls::default() };
        prop_assert!(on_side(layout, !is_left, can).is_empty());
        let there = on_side(layout, is_left, can);
        // A window can always be closed, and what it can't do isn't offered.
        prop_assert_eq!(there[0], WindowButton::Close);
        prop_assert_eq!(there.contains(&WindowButton::Minimize), minimize);
        prop_assert_eq!(there.contains(&WindowButton::Maximize), maximize);
    }
}
