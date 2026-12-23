//
//  Zoba
//  tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for looking a whole design over.

use std::sync::Arc;

use serde_json::json;
use zoba_doc::testing::path;
use zoba_file::Id;

use crate::{
    Problem, Views, Weight,
    testing::{changed, page, screen, studio, view},
};
use zoba_draw::Look;

#[test]
fn a_good_design_has_nothing_wrong() {
    let view = view(&[screen("screen01", 0.0), screen("screen02", 300.0)]);
    let tops = view.doc().children(&page().into());
    assert_eq!(view.check(tops, &Look::default()), []);
    assert_eq!(view.leftovers(), []);
}

#[test]
fn what_is_surely_wrong_comes_first() {
    let view = view(&[json!({
        "id": "aaaaaaa1", "type": "frame", "w": 200, "h": 100, "fill": "#FFFFFF", "children": [
            {"id": "aaaaaaa2", "type": "text", "x": 10, "y": 10, "text": "tiny", "size": 6},
            {"id": "aaaaaaa3", "type": "text", "x": 10, "y": 40, "text": "faint", "fill": "#DDDDDD"},
            {"id": "aaaaaaa4", "type": "icon", "x": 90, "y": 10, "icon": "zzzz", "w": 20, "h": 20},
        ],
    })]);
    let found = view.check(&["aaaaaaa1".parse().unwrap()], &Look::default());
    let weights: Vec<_> = found.iter().map(crate::Finding::weight).collect();
    assert_eq!(weights, [Weight::Broken, Weight::Likely, Weight::Maybe]);
}

#[test]
fn parts_of_a_component_are_told_once() {
    let button = json!({
        "id": "button01", "type": "frame", "name": "Button", "component": true, "w": 120, "h": 40,
        "fill": "#FFFFFF", "children": [
            {"id": "labelaaa", "type": "text", "x": 10, "y": 10, "text": "Pay", "fill": "#CCCCCC"}],
    });
    let uses = (0..4).map(|at| {
        json!({"id": format!("useaaaa{at}"), "type": "use", "of": "button01", "x": 200 * (at + 1)})
    });
    let layers: Vec<_> = std::iter::once(button).chain(uses).collect();
    let view = view(&layers);
    let tops = view.doc().children(&page().into());
    let found = view.check(tops, &Look::default());
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].places.len(), 5);
}

#[test]
fn what_was_found_is_kept_until_something_changes() {
    let views = Views::new(&studio());
    let doc = crate::testing::view(&[screen("screen01", 0.0)])
        .doc()
        .clone();
    let tops: Vec<Id> = vec!["screen01".parse().unwrap()];
    let look = Look::default();
    let view = views.of(&doc);
    assert!(view.check(&tops, &look).is_empty());
    let kept = |view: &crate::View| {
        let laid = view.top(tops[0]).unwrap();
        let kept = laid.kept.0.lock().unwrap();
        Arc::clone(&kept.as_ref().unwrap().1)
    };
    let first = kept(&view);
    assert!(view.check(&tops, &look).is_empty());
    assert!(Arc::ptr_eq(&first, &kept(&view)));
    let after = changed(&doc, |draft| {
        let keys = json!({"fill": "#EEEEEE"});
        draft.update(&path("titlen01"), keys.as_object().unwrap())
    });
    let found = views.of(&after).check(&tops, &look);
    assert!(matches!(found[0].problem, Problem::Contrast { .. }));
    // The same words on another page colour are looked at again.
    let dark = changed(&doc, |draft| {
        let keys = json!({"background": "#000000"});
        draft.update(&path(zoba_doc::testing::PAGE), keys.as_object().unwrap())
    });
    let view = views.of(&dark);
    assert!(view.check(&tops, &look).is_empty());
    assert!(!Arc::ptr_eq(&first, &kept(&view)));
}

#[test]
fn what_nothing_uses_is_found() {
    let doc = changed(view(&[screen("screen01", 0.0)]).doc(), |draft| {
        let vars = json!({"ink": "#17231F", "old": "#FFFFFF"});
        draft.set_vars(vars.as_object().unwrap())?;
        let keys = json!({"fill": "$ink"});
        draft.update(&path("titlen01"), keys.as_object().unwrap())
    });
    let left = Views::new(&studio()).of(&doc).leftovers();
    assert_eq!(left.len(), 1, "{left:?}");
    assert_eq!(left[0].to_string(), "nothing follows the variable `$old`");
    assert!(left[0].places.is_empty());
}
