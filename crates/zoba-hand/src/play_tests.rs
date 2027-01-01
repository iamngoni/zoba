//
//  Zoba
//  play_tests.rs
//
//  Created by Ngonidzashe Mangudya on 31/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for playing a page.

use proptest::{prelude::*, test_runner::RngSeed};
use serde_json::{Value as Json, json};
use skia_safe::{AlphaType, ColorType, ImageInfo, surfaces};

use super::*;
use crate::testing::{page, view};

const WINDOW: (f64, f64) = (1440.0, 900.0);

fn screen(id: &str, x: i32, (w, h): (i32, i32)) -> Json {
    json!({"id": id, "type": "frame", "x": x, "y": 0, "w": w, "h": h, "fill": "#FFFFFF", "children": [
        {"type": "rect", "w": 10, "h": 10},
    ]})
}

/// Three slides, not in the order they lie in, and what isn't a screen.
fn deck() -> Vec<Json> {
    vec![
        screen("slide002", 2000, (1920, 1080)),
        json!({"id": "loose001", "type": "rect", "x": 0, "y": 2000, "w": 50, "h": 50}),
        screen("slide001", 0, (1920, 1080)),
        screen("slide003", 4000, (1920, 1080)),
    ]
}

fn play(layers: &[Json], from: Option<&str>) -> Play {
    let from = from.map(|from| from.parse().unwrap());
    let mut play = Play::new(&view(layers), page(), from).unwrap();
    play.resize(WINDOW);
    play
}

/// The part of the screen that can be seen, from its own top left.
fn seen(play: &Play) -> Rect {
    let (area, seen) = (play.area(play.now()), play.camera().seen(play.size));
    seen.moved(-area.x, -area.y)
}

#[track_caller]
fn near(one: f64, other: f64) {
    assert!((one - other).abs() < 1e-6, "{one} isn't {other}");
}

#[test]
fn a_page_is_played_in_the_order_one_reads_it() {
    let mut play = play(&deck(), None);
    assert_eq!(play.now().as_str(), "slide001");
    assert_eq!(play.place(), Place { at: 1, of: 3 });
    let on = |play: &mut Play, by| {
        play.step(by);
        play.now().to_string()
    };
    assert_eq!(on(&mut play, -1), "slide001", "there is nothing before it");
    assert_eq!(on(&mut play, 1), "slide002");
    assert_eq!(on(&mut play, 1), "slide003");
    assert_eq!(on(&mut play, 1), "slide003", "there is nothing after it");
    assert_eq!(on(&mut play, -1), "slide002");
    assert_eq!(play.cast().tops.len(), 1);
    assert_eq!(play.cast().tops[0].node.path.first(), play.now());
}

#[test]
fn it_begins_where_somebody_is() {
    assert_eq!(play(&deck(), Some("slide003")).place().at, 3);
    // However deep that is.
    let inside = json!({"id": "slide009", "type": "frame", "x": 6000, "w": 90, "h": 90, "children": [
        {"id": "group001", "type": "group", "children": [{"id": "inner001", "type": "rect", "w": 9, "h": 9}]},
    ]});
    let all = [deck(), vec![inside]].concat();
    assert_eq!(play(&all, Some("inner001")).place().at, 4);
    // That isn't a screen, so it begins with the first.
    assert_eq!(play(&deck(), Some("loose001")).place().at, 1);
    assert!(Play::new(&view(&deck()[1..2]), page(), None).is_none());
}

#[test]
fn components_are_no_screens() {
    let mut all = deck();
    let mut part = screen("button01", 6000, (90, 40));
    part["component"] = json!(true);
    all.push(part);
    all.push(json!({"id": "variants", "type": "frame", "x": 7000, "variants": {"tone": ["one"]}, "children": [
        {"type": "frame", "component": true, "variant": {"tone": "one"}, "w": 90, "h": 40},
    ]}));
    assert_eq!(play(&all, None).place().of, 3);
    assert_eq!(play(&all, Some("button01")).place().at, 1);
    assert!(Play::new(&view(&all[4..]), page(), None).is_none());
}

#[test]
fn back_goes_the_way_one_came() {
    let mut play = play(&deck(), None);
    play.back();
    assert_eq!(play.place().at, 1, "one came from nowhere");
    play.go_to_last();
    play.step(-1);
    play.go_to_first();
    play.go_to_first();
    let mut way = Vec::new();
    for _ in 0..4 {
        play.back();
        way.push(play.place().at);
    }
    assert_eq!(way, [2, 3, 1, 1]);
}

#[test]
fn a_slide_fills_the_window() {
    let play = play(&deck(), None);
    near(play.camera().zoom, 0.75);
    let seen = seen(&play);
    near(seen.x, 0.0);
    near(seen.w, 1920.0);
    // It is in the middle, with the same above and below.
    near(seen.y, -60.0);
    near(seen.h, 1200.0);
}

#[test]
fn a_phone_is_as_high_as_the_window() {
    let short = play(&[screen("phone001", 0, (402, 874))], None);
    near(short.camera().zoom, 900.0 / 874.0);
    near(short.most_down(short.now()), 0.0);
    // A long page is as large as that, and moves.
    let mut long = play(&[screen("phone001", 0, (400, 2000))], None);
    near(long.camera().zoom, 900.0 / 868.0);
    near(seen(&long).y, 0.0);
    long.scroll(90.0);
    near(seen(&long).y, 90.0 * 868.0 / 900.0);
    long.scroll(1e9);
    near(seen(&long).bottom(), 2000.0);
    long.scroll(-1e9);
    near(seen(&long).y, 0.0);
}

#[test]
fn a_long_page_is_as_wide_as_the_window() {
    let mut play = play(
        &[
            screen("page0001", 0, (1440, 2000)),
            screen("page0002", 2000, (1440, 900)),
        ],
        None,
    );
    // It isn't long enough for that to be a page.
    near(play.zoom(), 900.0 / 2000.0);
    let long = [
        screen("page0001", 0, (1440, 2500)),
        screen("page0002", 2000, (1440, 900)),
    ];
    assert!(play.meet(&view(&long)));
    near(play.zoom(), 1.0);
    // Reading on goes down first, and then to the next screen.
    let mut way = Vec::new();
    for _ in 0..4 {
        play.read_on(1.0);
        way.push((play.place().at, play.now.base.down.round()));
    }
    assert_eq!(way, [(1, 810.0), (1, 1600.0), (2, 0.0), (2, 0.0)]);
    play.read_on(-1.0);
    assert_eq!((play.place().at, play.now.base.down), (1, 0.0));
    play.read_on(1.0);
    play.read_on(-0.5);
    near(play.now.base.down, 405.0);
    // A window that becomes larger shows no more than there is.
    play.scroll(1e9);
    play.resize((1440.0, 2400.0));
    near(play.now.base.down, 100.0);
}

#[test]
fn others_go_on_changing_it() {
    let mut play = play(&deck(), None);
    play.step(1);
    play.step(1);
    let all = deck();
    // Another screen goes: the same one is shown, and counted anew.
    let mut less = all.clone();
    drop(less.remove(2));
    assert!(play.meet(&view(&less)));
    assert_eq!(play.now().as_str(), "slide003");
    assert_eq!(play.place(), Place { at: 2, of: 2 });
    // The one that is shown goes: back to where one came from.
    assert!(play.meet(&view(&less[..2])));
    assert_eq!(play.now().as_str(), "slide002");
    // Without that it is the one in its place.
    assert!(play.meet(&view(&[all[2].clone(), all[3].clone()])));
    assert_eq!(play.now().as_str(), "slide001");
    // The same version again is nothing new.
    let same = Arc::clone(&play.real);
    assert!(play.meet(&same));
    assert!(!play.meet(&view(&[])), "nothing is left");
}

#[test]
fn what_sticks_out_of_a_screen_is_not_shown() {
    let mut play = play(&[screen("small001", 0, (100, 100))], None);
    play.resize((40.0, 20.0));
    let info = ImageInfo::new((40, 20), ColorType::RGBA8888, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None).unwrap();
    surface.canvas().clear(skia_safe::Color::WHITE);
    play.draw(surface.canvas());
    let mut pixels = vec![0; 40 * 20 * 4];
    assert!(surface.read_pixels(&info, &mut pixels, 40 * 4, (0, 0)));
    let is_white = |x: usize, y: usize| pixels[(y * 40 + x) * 4] == 255;
    for y in [0, 19] {
        assert!(!is_white(9, y) && is_white(10, y));
        assert!(is_white(29, y) && !is_white(30, y));
    }
    assert_eq!(play.ground(), Color::rgb(0, 0, 0));
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 60,
        rng_seed: RngSeed::Fixed(31),
        ..ProptestConfig::default()
    })]

    /// Whatever one does, a screen that exists is shown, as large as it can be
    /// and no further down than it goes, and the way back ends at the first.
    #[test]
    fn there_is_always_a_screen(
        sizes in prop::collection::vec((40..2000_i32, 40..5000_i32), 1..5),
        window in (50..3000_i32, 50..2000_i32),
        steps in prop::collection::vec((0..8_u8, -900..900_i32), 0..24),
        gone in 0..5_usize,
    ) {
        let layers: Vec<Json> = sizes.iter().zip(0..).map(|(size, at)| {
            screen(&format!("screen{at:02}"), at * 2100, *size)
        }).collect();
        let mut play = play(&layers, None);
        play.resize((f64::from(window.0), f64::from(window.1)));
        for (what, by) in steps {
            let (was, count) = (play.now(), play.past.len());
            match what {
                0 => play.step(1),
                1 => play.step(-1),
                2 => play.back(),
                3 => play.go_to_first(),
                4 => play.go_to_last(),
                5 => play.read_on(1.0),
                6 => play.read_on(-1.0),
                _ => play.scroll(f64::from(by)),
            }
            if play.past.len() > count {
                prop_assert_eq!(play.past.last().map(|spot| spot.base.screen), Some(was));
            }
            prop_assert_eq!(play.cast().tops.len(), 1);
            let seen = seen(&play);
            let area = play.area(play.now());
            prop_assert!(play.now.base.down >= 0.0 && play.now.base.down <= play.most_down(play.now()));
            prop_assert!(seen.w >= area.w - 1e-6, "all of its width is there");
            prop_assert!(seen.h >= area.h - 1e-6 || seen.bottom() <= area.h + 1e-6);
        }
        let mut left = layers;
        if gone < left.len() {
            drop(left.remove(gone));
        }
        let is_left = play.meet(&view(&left));
        prop_assert_eq!(is_left, !left.is_empty());
        if is_left {
            prop_assert_eq!(play.cast().tops.len(), 1);
            let count = play.past.len();
            for _ in 0..=count {
                play.back();
            }
            prop_assert!(play.past.is_empty());
        }
    }
}
