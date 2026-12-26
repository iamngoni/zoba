//
//  Zoba
//  screens_tests.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::prelude::*;
use serde_json::json;
use zoba_doc::{
    Rect,
    testing::{design, id, map},
};

use super::*;
use crate::testing::{page, studio};

/// A frame with something in it, which makes it a screen.
fn frame(id: &str, [x, y, w, h]: [i32; 4]) -> Json {
    json!({"id": id, "type": "frame", "x": x, "y": y, "w": w, "h": h, "children": [
        {"type": "rect", "w": 10, "h": 10}
    ]})
}

/// A screen from elsewhere that is as high as what is in it.
fn screen(name: &str, w: i32, h: i32) -> Screen {
    let layer = json!({"type": "frame", "name": name, "w": w, "layout": "column", "children": [
        {"type": "rect", "w": 10, "h": h}
    ]});
    Screen {
        layer: map(&layer),
        assets: Vec::new(),
    }
}

/// Where these are once they are on a page.
fn places(doc: &Document, made: &[Id]) -> Vec<Rect> {
    let view = Views::new(&studio()).of(doc);
    let all = made.iter().map(|own| view.top(*own).unwrap().node.bounds());
    all.collect()
}

#[test]
fn screens_stand_beside_those_that_are_there() {
    let doc = design(&[
        frame("screen01", [0, 0, 200, 300]),
        frame("screen02", [260, 0, 200, 300]),
    ]);
    let all = [screen("Wide", 1440, 5000), screen("Narrow", 402, 9000)];
    let (doc, made) = with_screens(&doc, &studio(), Some(page()), &all).unwrap();
    // With the space that is between the others.
    assert_eq!(
        places(&doc, &made),
        [
            Rect::new(520.0, 0.0, 1440.0, 5000.0),
            Rect::new(2020.0, 0.0, 402.0, 9000.0)
        ]
    );
    assert_eq!(doc.children(&page().into())[2..], made);
    // The first ones begin where a page does.
    let (doc, made) = with_screens(&design(&[]), &studio(), Some(page()), &all).unwrap();
    let places = places(&doc, &made);
    assert_eq!((places[0].x, places[0].y, places[1].x), (0.0, 0.0, 1540.0));
}

#[test]
fn screens_bring_their_pictures() {
    let picture = Asset::from_picture("red.svg", b"<svg viewBox='0 0 4 2'/>".to_vec()).unwrap();
    let fill = json!({"paint": "image", "asset": picture.id.as_str()});
    let mut own = screen("With one", 300, 200);
    own.layer.insert("fill".to_owned(), fill);
    own.assets.push(picture.clone());
    let (doc, made) =
        with_screens(&design(&[]), &studio(), Some(page()), &[own.clone(), own]).unwrap();
    assert!(doc.asset(&picture.id).is_some());
    assert_eq!(made.len(), 2);
    // One that a design can't have says so, and nothing is half done.
    let odd = Screen {
        layer: map(&json!({"type": "frame", "w": "wide"})),
        assets: Vec::new(),
    };
    with_screens(&doc, &studio(), Some(page()), &[odd]).unwrap_err();
}

#[test]
fn a_page_that_has_gone_isnt_missed() {
    let one = [screen("One", 100, 100)];
    let gone = id("gone0000");
    let (doc, made) = with_screens(&design(&[]), &studio(), Some(gone), &one).unwrap();
    assert_eq!(doc.children(&page().into()), made);
    let (same, none) = with_screens(&doc, &studio(), None, &[]).unwrap();
    assert_eq!((same.layer_count(), none), (doc.layer_count(), vec![]));
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0x26C1),
        ..ProptestConfig::default()
    })]

    /// Wherever the others are, new screens lie over nothing and stand side by
    /// side, in the order they came.
    #[test]
    fn screens_lie_over_nothing(
        there in proptest::collection::vec(
            [-900..900_i32, -900..900_i32, 1..500_i32, 1..500_i32], 0..6,
        ),
        new in proptest::collection::vec((1..900_i32, 1..900_i32), 1..4),
    ) {
        let others = there.iter().enumerate();
        let others: Vec<Json> = others
            .map(|(at, place)| frame(&format!("screen0{at}"), *place))
            .collect();
        let new: Vec<Screen> = new.iter().map(|(w, h)| screen("New", *w, *h)).collect();
        let (doc, made) = with_screens(&design(&others), &studio(), Some(page()), &new).unwrap();
        let places = places(&doc, &made);
        for [x, y, w, h] in there {
            let other = Rect::new(x.into(), y.into(), w.into(), h.into());
            prop_assert!(!places.iter().any(|own| own.overlaps(&other)));
        }
        for both in places.windows(2) {
            prop_assert!(both[0].right() < both[1].x);
            prop_assert!((both[0].y - both[1].y).abs() < f64::EPSILON);
        }
    }
}
