//
//  Zoba
//  space_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for finding room.

use proptest::prelude::*;
use serde_json::{Value as Json, json};
use zoba_doc::testing::path;

use super::*;
use crate::testing::{page, view};

fn frame(id: &str, [x, y, w, h]: [i32; 4]) -> Json {
    json!({"id": id, "type": "frame", "x": x, "y": y, "w": w, "h": h, "fill": "#FFFFFF"})
}

fn room(side: Side, near: Option<&str>) -> Room {
    Room {
        w: 200.0,
        h: 300.0,
        gap: 40.0,
        side,
        near: near.map(path),
        moving: Vec::new(),
    }
}

#[test]
fn an_empty_page_has_room_at_its_start() {
    assert_eq!(view(&[]).room(page(), &room(Side::Right, None)), (0.0, 0.0));
}

#[test]
fn a_new_screen_goes_after_the_last_one() {
    let view = view(&[
        frame("screen01", [0, 0, 200, 300]),
        frame("screen02", [240, 0, 200, 300]),
    ]);
    let at = |side, near| view.room(page(), &room(side, near));
    assert_eq!(at(Side::Right, None), (480.0, 0.0));
    // Past whatever is in the way.
    assert_eq!(at(Side::Right, Some("screen01")), (480.0, 0.0));
    assert_eq!(at(Side::Below, Some("screen01")), (0.0, 340.0));
    assert_eq!(at(Side::Left, Some("screen02")), (-240.0, 0.0));
    assert_eq!(at(Side::Above, Some("screen02")), (240.0, -340.0));
    // One that isn't there is as good as none.
    assert_eq!(at(Side::Right, Some("n0ne0001")), (480.0, 0.0));
}

#[test]
fn a_layer_isnt_in_its_own_way() {
    let view = view(&[
        frame("screen01", [0, 0, 200, 300]),
        frame("screen02", [0, 0, 200, 300]),
    ]);
    let mut room = room(Side::Right, None);
    room.moving = vec!["screen02".parse().unwrap()];
    assert_eq!(view.room(page(), &room), (240.0, 0.0));
}

#[test]
fn a_layer_inside_a_screen_can_be_the_one_to_go_next_to() {
    let mut screen = frame("screen01", [0, 0, 200, 300]);
    screen["children"] = json!([frame("card0001", [10, 100, 50, 50])]);
    let view = view(&[screen]);
    let at = view.room(page(), &room(Side::Right, Some("card0001")));
    assert_eq!(at, (240.0, 100.0));
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0x20C3),
        ..ProptestConfig::default()
    })]

    /// Whatever is on a page, the room found is free, with the gap around it.
    #[test]
    fn nothing_is_in_the_room(
        boxes in proptest::collection::vec(
            [-900..900_i32, -900..900_i32, 0..500_i32, 0..500_i32], 1..9,
        ),
        side in prop_oneof![
            Just(Side::Right), Just(Side::Left), Just(Side::Below), Just(Side::Above),
        ],
        near in 0_usize..9,
        gap in 0..80_u8,
    ) {
        let layers: Vec<Json> = boxes
            .iter()
            .enumerate()
            .map(|(at, place)| frame(&format!("screen0{at}"), *place))
            .collect();
        let near = format!("screen0{}", near % boxes.len());
        let room = Room { gap: gap.into(), ..room(side, Some(&near)) };
        let (x, y) = view(&layers).room(page(), &room);
        let found = Rect::new(x, y, room.w, room.h);
        for [x, y, w, h] in boxes {
            let other = Rect::new(x.into(), y.into(), w.into(), h.into());
            prop_assert!(!other.grown(f64::from(gap) - 0.5).overlaps(&found));
        }
    }
}
