//
//  Zoba
//  split_tests.rs
//
//  Created by Ngonidzashe Mangudya on 02/01/2027.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::prelude::*;

use super::*;

#[test]
fn sides_keep_room_for_the_canvas() {
    assert_eq!(sides(None, None, 1280.0), (LEFT, RIGHT));
    assert_eq!(sides(Some(320.0), Some(340.0), 1280.0), (320.0, 340.0));
    assert_eq!(
        sides(Some(50.0), Some(999.0), 1600.0),
        (LEFT_MIN, RIGHT_MAX)
    );
    // Non-finite or zero widths fall back cleanly.
    assert_eq!(
        sides(Some(f32::NAN), Some(f32::INFINITY), 0.0),
        (LEFT, RIGHT)
    );
    // When the window shrinks, both sides give way so the canvas stays usable.
    let (l, r) = sides(Some(500.0), Some(500.0), 900.0);
    assert!(l >= LEFT_MIN && r >= RIGHT_MIN);
    assert!((l + r - (900.0 - CANVAS_MIN)).abs() <= 1.0);
    // Even in an ultra-narrow window nothing goes negative or exceeds room.
    let (l, r) = sides(Some(400.0), Some(400.0), 300.0);
    assert!(l >= 0.0 && r >= 0.0 && l + r <= 300.0 - CANVAS_MIN + 0.01);
    assert_eq!(sides(Some(300.0), Some(300.0), 100.0), (0.0, 0.0));
}

#[test]
fn side_max_respects_the_other_panel() {
    assert_eq!(side_max(RIGHT, 1280.0, LEFT_MIN, LEFT_MAX), LEFT_MAX);
    assert_eq!(
        side_max(RIGHT, 800.0, LEFT_MIN, LEFT_MAX),
        800.0 - RIGHT - CANVAS_MIN
    );
    assert_eq!(side_max(400.0, 700.0, LEFT_MIN, LEFT_MAX), LEFT_MIN);
    assert_eq!(side_max(RIGHT, 0.0, LEFT_MIN, LEFT_MAX), LEFT_MAX);
    assert_eq!(side_max(f32::NAN, 800.0, LEFT_MIN, LEFT_MAX), LEFT_MAX);
}

#[test]
fn column_keeps_room_for_layers() {
    assert_eq!(column(None, None, 100.0, 80.0, 700.0), (None, None));
    assert_eq!(
        column(Some(200.0), None, 0.0, 80.0, 700.0),
        (Some(200.0), None)
    );
    assert_eq!(
        column(None, Some(150.0), 100.0, 0.0, 700.0),
        (None, Some(150.0))
    );
    // Before layout has measured the panel, minimums still hold.
    assert_eq!(
        column(Some(10.0), Some(10.0), 0.0, 0.0, 0.0),
        (Some(PAGES_MIN), Some(AGENTS_MIN))
    );
    // Non-finite inputs are ignored.
    assert_eq!(
        column(
            Some(f32::NAN),
            Some(f32::INFINITY),
            f32::NAN,
            f32::NAN,
            700.0
        ),
        (None, None)
    );
    // When both are tall and the window shrinks, both scale down together.
    let (p, a) = column(Some(400.0), Some(300.0), 0.0, 0.0, 500.0);
    let (p, a) = (p.unwrap(), a.unwrap());
    assert!(p >= PAGES_MIN && a >= AGENTS_MIN);
    assert!(p + a <= 500.0 - COLUMN_LINES - LAYERS_MIN + 1.0);
    // Even in a tiny window nothing overflows.
    let (p, a) = column(Some(300.0), Some(300.0), 0.0, 0.0, 200.0);
    let (p, a) = (p.unwrap(), a.unwrap());
    assert!(p >= 0.0 && a >= 0.0 && p + a <= 200.0 - COLUMN_LINES - LAYERS_MIN + 0.01);
    assert_eq!(
        section_max(100.0, 700.0, PAGES_MIN),
        700.0 - COLUMN_LINES - LAYERS_MIN - 100.0
    );
    assert_eq!(
        section_max(f32::NAN, 700.0, PAGES_MIN),
        700.0 - COLUMN_LINES - LAYERS_MIN
    );
    assert_eq!(section_max(100.0, 0.0, PAGES_MIN), PAGES_MIN);
}

#[test]
fn history_list_fits_its_modal() {
    assert_eq!(history_list(None, 330.0, 1120.0), 330.0);
    assert_eq!(history_list(Some(440.0), 330.0, 1120.0), 440.0);
    assert_eq!(history_list(Some(900.0), 330.0, 1120.0), HISTORY_MAX);
    assert_eq!(history_list(Some(100.0), 330.0, 1120.0), HISTORY_MIN);
    assert_eq!(
        history_list(Some(400.0), 228.0, 600.0),
        600.0 - HISTORY_PREVIEW_MIN
    );
    assert_eq!(history_max(0.0), HISTORY_MAX);
    assert_eq!(history_list(Some(300.0), 114.0, 300.0), 150.0);
}

#[test]
fn moved_clamps_and_rounds_both_directions() {
    assert_eq!(moved(252.0, 250.0, 300.4, 1.0, LEFT_MIN, LEFT_MAX), 302.0);
    assert_eq!(
        moved(276.0, 900.0, 840.0, -1.0, RIGHT_MIN, RIGHT_MAX),
        336.0
    );
    assert_eq!(moved(252.0, 250.0, 0.0, 1.0, LEFT_MIN, LEFT_MAX), LEFT_MIN);
    assert_eq!(
        moved(252.0, 250.0, 9999.0, 1.0, LEFT_MIN, LEFT_MAX),
        LEFT_MAX
    );
    assert_eq!(
        moved(252.0, f32::NAN, 300.0, 1.0, LEFT_MIN, LEFT_MAX),
        LEFT_MIN
    );
    // Inverted bounds still clamp safely.
    assert_eq!(moved(200.0, 0.0, 100.0, 1.0, 300.0, 100.0), 300.0);
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(0x5A0B_A517),
        ..ProptestConfig::default()
    })]

    #[test]
    fn sides_always_leave_canvas_room(
        left in prop::option::of(-500.0_f32..2000.0),
        right in prop::option::of(-500.0_f32..2000.0),
        wide in 1.0_f32..4000.0,
    ) {
        let (l, r) = sides(left, right, wide);
        let room = (wide - CANVAS_MIN).max(0.0);
        prop_assert!(l.is_finite() && r.is_finite());
        prop_assert!(l >= 0.0 && r >= 0.0);
        prop_assert!(l <= LEFT_MAX && r <= RIGHT_MAX);
        prop_assert!(l + r <= room + 0.01);
        if room >= LEFT_MIN + RIGHT_MIN {
            prop_assert!(l >= LEFT_MIN && r >= RIGHT_MIN);
        }
    }

    #[test]
    fn column_always_leaves_layers_room(
        pages in prop::option::of(-200.0_f32..1500.0),
        agents in prop::option::of(-200.0_f32..1500.0),
        pages_now in 0.0_f32..500.0,
        agents_now in 0.0_f32..500.0,
        tall in 1.0_f32..2400.0,
    ) {
        let (p, a) = column(pages, agents, pages_now, agents_now, tall);
        let room = (tall - COLUMN_LINES - LAYERS_MIN).max(0.0);
        prop_assert_eq!(p.is_some(), pages.is_some());
        prop_assert_eq!(a.is_some(), agents.is_some());
        if let Some(p) = p {
            prop_assert!(p.is_finite() && p >= 0.0 && p <= room + 0.01);
        }
        if let Some(a) = a {
            prop_assert!(a.is_finite() && a >= 0.0 && a <= room + 0.01);
        }
        if let (Some(p), Some(a)) = (p, a) {
            prop_assert!(p + a <= room + 0.01);
            if room >= PAGES_MIN + AGENTS_MIN {
                prop_assert!(p >= PAGES_MIN && a >= AGENTS_MIN);
            }
        }
    }

    #[test]
    fn moved_stays_within_bounds(
        start_size in 0.0_f32..1000.0,
        start_pos in -1000.0_f32..2000.0,
        now_pos in -1000.0_f32..2000.0,
        flip in any::<bool>(),
        a in 0.0_f32..600.0,
        b in 0.0_f32..600.0,
    ) {
        let sign = if flip { -1.0 } else { 1.0 };
        let out = moved(start_size, start_pos, now_pos, sign, a, b);
        let (lo, hi) = (a.min(b), a.max(b));
        prop_assert!(out.is_finite() && out >= lo && out <= hi);
    }

    #[test]
    fn history_list_stays_in_modal(
        wanted in prop::option::of(-200.0_f32..1500.0),
        wide in 100.0_f32..2000.0,
    ) {
        let default = 330.0_f32.min(wide * 0.38);
        let out = history_list(wanted, default, wide);
        prop_assert!(out.is_finite() && out >= 0.0 && out <= wide);
        prop_assert!(out <= HISTORY_MAX);
        if wide >= HISTORY_MIN + HISTORY_PREVIEW_MIN {
            prop_assert!(out >= HISTORY_MIN);
            prop_assert!(wide - out >= HISTORY_PREVIEW_MIN - 0.01);
        }
    }
}
