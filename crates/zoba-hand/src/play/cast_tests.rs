//
//  Zoba
//  cast_tests.rs
//
//  Created by Ngonidzashe Mangudya on 02/01/2027.
//  Copyright (c) 2027 Codecraft Solutions.
//

//! Tests for clicking through screens, and for what is where meanwhile.

use std::{sync::Arc, time::Duration};

use proptest::{prelude::*, test_runner::RngSeed};
use serde_json::{Value as Json, json};
use skia_safe::{AlphaType, ColorType, ImageInfo, surfaces};
use zoba_doc::Rect;

use super::{super::*, held};
use crate::testing::{page, view};

/// A phone screen with one button at the top, in a window of its size.
fn phone(own: &str, at: i32, high: i32, go: &Json, more: &[Json]) -> Json {
    let button = json!({"id": format!("b{}", &own[1..]), "type": "frame", "name": "Button", "locked": true,
        "x": 20, "y": 100, "w": 100, "h": 40, "go": go});
    let inside: Vec<Json> = std::iter::once(button)
        .chain(more.iter().cloned())
        .collect();
    json!({"id": own, "type": "frame", "name": own, "x": at * 500, "w": 400, "h": high, "fill": "#FFFFFF", "children": inside})
}

const WINDOW: (f64, f64) = (400.0, 800.0);
const BUTTON: (f64, f64) = (50.0, 120.0);
const NOTHING: (f64, f64) = (200.0, 400.0);

fn play(layers: &[Json]) -> Play {
    let mut play = Play::new(&view(layers), page(), None).unwrap();
    play.resize(WINDOW);
    play
}

/// Home leads to a list, and that to a sheet over it.
fn app() -> Vec<Json> {
    vec![
        phone(
            "shome001",
            0,
            800,
            &json!({"to": "slist001", "move": "push"}),
            &[],
        ),
        phone(
            "slist001",
            1,
            800,
            &json!({"to": "ssheet01", "as": "over", "move": "up"}),
            &[],
        ),
        phone(
            "ssheet01",
            2,
            300,
            &json!("sdone001"),
            &[
                json!({"id": "cancel01", "type": "rect", "x": 20, "y": 200, "w": 100, "h": 40, "go": "back"}),
            ],
        ),
        phone("sdone001", 3, 800, &json!("slost001"), &[]),
    ]
}

fn finish(play: &mut Play) {
    play.pass(Duration::from_secs(5));
    assert!(!play.is_moving());
}

fn on(play: &Play) -> Vec<String> {
    play.now.screens().map(|id| id.to_string()).collect()
}

/// Where each layer on the canvas is in the window.
fn places(play: &Play) -> Vec<(String, f64, f64)> {
    let cast = play.cast();
    let all = cast.tops.iter().zip(&cast.shifts);
    all.map(|(laid, shift)| {
        let area = laid.node.bounds().moved(shift.0, shift.1);
        let area = play.camera().on_canvas(&area);
        (laid.node.path.to_string(), area.x.round(), area.y.round())
    })
    .collect()
}

#[test]
fn a_click_leads_where_the_design_says() {
    let mut play = play(&app());
    assert!(play.can_click(BUTTON) && !play.can_click(NOTHING));
    assert_eq!(play.click(NOTHING), Clicked::Missed);
    assert!(play.is_moving(), "what can be clicked is seen for a moment");
    assert_eq!(play.click(BUTTON), Clicked::Went);
    finish(&mut play);
    assert_eq!(on(&play), ["slist001"]);
    play.click(BUTTON);
    finish(&mut play);
    assert_eq!(on(&play), ["slist001", "ssheet01"]);
    assert_eq!(play.place(), Place { at: 2, of: 4 });
    assert_eq!(play.name(), "ssheet01");
    // The sheet is at the bottom, and its button with it.
    assert!(!play.can_click(BUTTON));
    assert!(play.can_click((50.0, 620.0)));
    play.click((50.0, 720.0));
    assert_eq!(on(&play), ["slist001"]);
    play.click(BUTTON);
    // Beside it, a click closes it, and leaves no way back to it.
    play.click(NOTHING);
    assert_eq!(on(&play), ["slist001"]);
    assert_eq!(play.past.len(), 1);
    play.click(BUTTON);
    play.click((50.0, 620.0));
    assert_eq!(on(&play), ["sdone001"]);
    // That leads to a screen that isn't there.
    assert!(!play.can_click(BUTTON));
    assert_eq!(play.click(BUTTON), Clicked::Missed);
    // And back to the sheet, as it was.
    play.back();
    assert_eq!(on(&play), ["slist001", "ssheet01"]);
    play.back();
    play.back();
    assert_eq!(on(&play), ["shome001"]);
}

#[test]
fn a_click_outside_of_everything_closes_what_is_on_top() {
    let mut play = play(&app());
    play.resize((800.0, 800.0));
    play.click((250.0, 120.0));
    play.click((250.0, 120.0));
    assert_eq!(on(&play).len(), 2);
    assert_eq!(play.click((20.0, 20.0)), Clicked::Went);
    assert_eq!(on(&play), ["slist001"]);
    assert_eq!(play.click((20.0, 20.0)), Clicked::Missed);
    // The arrows leave it behind as well.
    play.click((250.0, 120.0));
    play.step(1);
    assert_eq!(on(&play), ["ssheet01"]);
}

#[test]
fn slides_go_on_with_a_click() {
    let mut play = play(&[
        phone("sone0001", 0, 800, &Json::Null, &[]),
        phone("stwo0001", 1, 800, &Json::Null, &[]),
    ]);
    assert_eq!(play.click(BUTTON), Clicked::Went);
    assert_eq!(on(&play), ["stwo0001"]);
}

#[test]
fn a_screen_pushes_the_other_away_and_comes_back() {
    let mut play = play(&app());
    play.click(BUTTON);
    let at = |play: &Play, own: &str| {
        places(play)
            .into_iter()
            .find(|(path, ..)| path == own)
            .map(|(_, x, y)| (x, y))
    };
    assert_eq!(at(&play, "shome001"), Some((0.0, 0.0)));
    assert_eq!(at(&play, "slist001"), Some((400.0, 0.0)));
    assert!(play.pass(Duration::from_millis(150)));
    let (old, new) = (
        at(&play, "shome001").unwrap(),
        at(&play, "slist001").unwrap(),
    );
    assert!(new.0 > 0.0 && new.0 < 200.0, "{new:?}");
    assert!((new.0 - old.0 - 400.0).abs() <= 1.0);
    finish(&mut play);
    assert!(!play.pass(Duration::from_millis(16)));
    assert_eq!(places(&play), [("slist001".into(), 0.0, 0.0)]);
    play.back();
    assert_eq!(at(&play, "shome001"), Some((-400.0, 0.0)));
    assert_eq!(at(&play, "slist001"), Some((0.0, 0.0)));
    finish(&mut play);
    // Who wants nothing to move sees nothing move.
    play.calm(true);
    play.click(BUTTON);
    assert!(!play.is_moving());
}

#[test]
fn a_sheet_comes_up_over_what_is_there() {
    let mut play = play(&app());
    play.calm(true);
    play.click(BUTTON);
    play.calm(false);
    play.click(BUTTON);
    let sheet = |play: &Play| places(play).last().cloned().unwrap();
    assert_eq!(places(&play).len(), 3, "the list, the shade and the sheet");
    assert_eq!(sheet(&play), ("ssheet01".into(), 0.0, 1300.0));
    finish(&mut play);
    assert_eq!(sheet(&play), ("ssheet01".into(), 0.0, 500.0));
    play.click(NOTHING);
    assert_eq!(
        sheet(&play),
        ("ssheet01".into(), 0.0, 500.0),
        "it goes again"
    );
    play.pass(Duration::from_millis(100));
    assert!(sheet(&play).2 > 500.0);
}

#[test]
fn a_dialog_fades_in_in_the_middle() {
    let mut all = app();
    all[0] = phone(
        "shome001",
        0,
        800,
        &json!({"to": "ssheet01", "as": "over", "move": "fade"}),
        &[],
    );
    all[2] = phone(
        "ssheet01",
        2,
        300,
        &json!({"to": "slist001", "move": "fade"}),
        &[],
    );
    let mut play = play(&all);
    play.click(BUTTON);
    assert_eq!(play.cast().fade, Some((2, 0.0)));
    finish(&mut play);
    assert_eq!(play.cast().fade, None);
    assert_eq!(places(&play).last(), Some(&("ssheet01".into(), 0.0, 250.0)));
    play.click((50.0, 370.0));
    assert_eq!(on(&play), ["slist001"]);
    assert_eq!(play.cast().fade, Some((3, 0.0)));
    play.back();
    let (from, solid) = play.cast().fade.unwrap();
    assert_eq!((from, solid), (3, 1.0));
}

#[test]
fn bars_stay_while_a_screen_scrolls() {
    let bars = [
        json!({"id": "header01", "type": "frame", "y": 0, "w": 400, "h": 60, "fill": "#EEEEEE", "stay": true}),
        json!({"id": "section1", "type": "rect", "y": 900, "w": 400, "h": 30, "stay": true}),
        json!({"id": "tabs0001", "type": "frame", "y": 1920, "w": 400, "h": 80, "fill": "#EEEEEE", "stay": true, "children": [
            {"id": "tab00001", "type": "rect", "x": 10, "y": 10, "w": 60, "h": 60, "go": "stwo0001"},
        ]}),
    ];
    let mut play = play(&[
        phone("sone0001", 0, 2000, &json!("stwo0001"), &bars),
        phone("stwo0001", 1, 800, &json!("back"), &[]),
    ]);
    let high = play.size.1 / play.zoom();
    let tops = |play: &Play| -> Vec<f64> {
        let camera = play.camera();
        let all = play.cast();
        let all = all.tops.iter().zip(&all.shifts);
        all.skip(1)
            .map(|(laid, shift)| (laid.node.rect.y + shift.1 - camera.y).round())
            .collect()
    };
    assert_eq!(tops(&play), [0.0, 900.0, (high - 80.0).round()]);
    play.scroll(600.0 * play.zoom());
    assert_eq!(tops(&play), [0.0, 300.0, (high - 80.0).round()]);
    play.scroll(1e9);
    assert_eq!(tops(&play), [0.0, 0.0, (high - 80.0).round()]);
    // What is in them can be clicked where they are.
    let on_tab = (
        play.camera().on_canvas(&play.area(play.now())).x + 30.0,
        760.0,
    );
    assert!(play.can_click(on_tab));
    play.click(on_tab);
    assert_eq!(on(&play), ["stwo0001"]);
    // And one is as far down as one was.
    play.back();
    assert!(play.now.base.down > 1000.0);
}

fn switches(go_on_use: &Json) -> Vec<Json> {
    vec![
        json!({"id": "switch01", "type": "frame", "name": "Switch", "y": 2000, "variants": {"state": ["off", "on"]}, "children": [
            {"id": "switch02", "type": "frame", "component": true, "variant": {"state": "off"}, "w": 60, "h": 40, "go": {"show": {"state": "on"}}, "children": [{"id": "knob0001", "type": "rect", "w": 20, "h": 20}]},
            {"id": "switch03", "type": "frame", "component": true, "variant": {"state": "on"}, "w": 60, "h": 40, "go": {"show": {"state": "off"}}, "children": [{"id": "knob0002", "type": "rect", "w": 20, "h": 20}]},
        ]}),
        phone(
            "shome001",
            0,
            800,
            &Json::Null,
            &[
                json!({"id": "use00001", "type": "use", "of": "switch01", "x": 300, "y": 300, "go": go_on_use}),
            ],
        ),
    ]
}

#[test]
fn a_switch_turns_on_and_off() {
    let knob = |play: &Play| {
        let laid = play.view.top(play.now()).unwrap();
        let own = laid.node.find(&"use00001".parse().unwrap()).unwrap();
        own.children[0].path.last().to_string()
    };
    let spot = (330.0, 320.0);
    for go in [Json::Null, json!({"show": {"state": "on"}})] {
        let mut play = play(&switches(&go));
        for wanted in ["knob0002", "knob0001", "knob0002"] {
            assert_eq!(play.click(spot), Clicked::Went);
            assert_eq!(knob(&play), wanted, "{go}");
        }
        assert!(play.past.is_empty(), "one is where one was");
        // It stays so while others change the design, and the design doesn't.
        let mut others = switches(&go);
        others.push(json!({"id": "loose001", "type": "rect", "x": 900, "w": 9, "h": 9}));
        assert!(play.meet(&view(&others)));
        assert_eq!(knob(&play), "knob0002");
        let real = play.real.top(play.now()).unwrap();
        assert!(real.find(&"use00001/knob0001".parse().unwrap()).is_some());
    }
}

#[test]
fn a_screen_is_dark_behind_another_and_links_light_up() {
    let mut play = play(&app());
    let pixel = |play: &Play, at: (i32, i32)| {
        let info = ImageInfo::new((400, 800), ColorType::RGBA8888, AlphaType::Premul, None);
        let mut surface = surfaces::raster(&info, None, None).unwrap();
        surface.canvas().clear(skia_safe::Color::WHITE);
        play.draw(surface.canvas());
        let mut pixels = vec![0; 4];
        let one = info.with_dimensions((1, 1));
        assert!(surface.read_pixels(&one, &mut pixels, 4, at));
        pixels[0]
    };
    assert_eq!(pixel(&play, (50, 120)), 255);
    play.click(NOTHING);
    assert!(pixel(&play, (50, 120)) < 250);
    assert_eq!(pixel(&play, (200, 400)), 255);
    play.calm(true);
    play.click(BUTTON);
    play.click(BUTTON);
    play.click((200.0, 780.0));
    assert!(pixel(&play, (50, 620)) < 250);
    let shade = &play.cast().tops[1];
    assert_eq!(
        shade.node.path.to_string(),
        Id::from_hash("shade").to_string()
    );
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 40,
        rng_seed: RngSeed::Fixed(53),
        ..ProptestConfig::default()
    })]

    /// Any walk through any links ends on a screen that exists, and back
    /// always leads to where one was.
    #[test]
    fn back_leads_to_where_one_was(
        links in prop::collection::vec((0..5_usize, any::<bool>(), 0..4_usize, 300..2400_i32), 1..5),
        clicks in prop::collection::vec((any::<bool>(), 0..400_i32, 0..800_i32, 0..500_u64), 0..20),
    ) {
        let name = |at: usize| format!("scrn{at:04}");
        let layers: Vec<Json> = links.iter().enumerate().map(|(at, (to, over, motion, high))| {
            let motion = ["none", "fade", "push", "up"][*motion];
            let go = json!({"to": name(*to), "as": if *over { "over" } else { "screen" }, "move": motion});
            phone(&name(at), i32::try_from(at).unwrap(), *high, &go, &[])
        }).collect();
        let mut play = play(&layers);
        let mut way = vec![on(&play)];
        for (is_back, x, y, time) in clicks {
            let count = play.past.len();
            if is_back {
                play.back();
            } else {
                play.click((f64::from(x), f64::from(y)));
            }
            match play.past.len() {
                now if now > count => way.push(on(&play)),
                now if now < count => {
                    drop(way.pop());
                    prop_assert_eq!(way.last(), Some(&on(&play)));
                }
                _ => prop_assert_eq!(way.last(), Some(&on(&play))),
            }
            play.pass(Duration::from_millis(time));
            prop_assert!(play.now.screens().all(|own| play.view.can_show(own)));
            let cast = play.cast();
            prop_assert!(!cast.tops.is_empty() && cast.tops.len() == cast.shifts.len());
            prop_assert!(cast.fade.is_none_or(|(from, solid)| from < cast.tops.len() && (0.0..=1.0).contains(&solid)));
        }
    }

    /// Whatever stays is in the window whenever it fits there.
    #[test]
    fn what_stays_is_never_lost(
        top in 0..2000_i32, high in 10..300_i32, seen in 400..900_i32, share in 0.0..1.0_f64,
    ) {
        let screen = Rect::new(0.0, 70.0, 400.0, 2300.0);
        let own = Rect::new(0.0, 70.0 + f64::from(top), 400.0, f64::from(high));
        let down = (screen.h - f64::from(seen)) * share;
        let at = own.y - screen.y + held(&own, &screen, f64::from(seen), down) - down;
        // It is never above the window, and only below it until one gets there.
        prop_assert!(at >= -1e-6, "{at}");
        let was = own.y - screen.y - down;
        prop_assert!(at + own.h <= f64::from(seen) + 1e-6 || (at - was).abs() < 1e-6);
    }
}

#[test]
fn a_view_is_used_again_when_nothing_was_turned() {
    let mut play = play(&app());
    let other = view(&app());
    assert!(play.meet(&other));
    assert!(Arc::ptr_eq(&play.view, &other));
}
