//
//  Zoba
//  sizes_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for making layers larger and smaller from a snippet.

use serde_json::json;

use super::*;
use crate::testing::{Asks as _, office, screen};

/// A mark of 60 × 40, whose box starts left of where its layers are placed
/// from.
fn mark() -> Json {
    json!({"id": "mark0001", "type": "group", "name": "Mark", "x": 100, "y": 50, "children": [
        {"id": "disc0001", "type": "ellipse", "name": "Disc", "x": 0, "y": 0, "w": 40, "h": 40,
         "stroke": {"paint": "#17231F", "width": 2}},
        {"id": "bar00001", "type": "rect", "name": "Bar", "x": -10, "y": 10, "w": 60, "h": 5},
    ]})
}

/// What `box` says about a layer, without what a page adds.
const BOX: &str = "const at = (id) => { const {x, y, w, h} = box(id); return [x, y, w, h]; };";

#[test]
fn a_group_that_gets_a_size_is_stretched() {
    let (_office, _, agent) = office(&[mark()]);
    let ask = |code: &str| agent.value(&format!("{BOX} {code}"));
    assert_eq!(ask("return at('Mark')"), json!([90, 50, 60, 40]));
    // One side, by another name, and both.
    assert_eq!(
        ask("update('Mark', {width: 120}); return at('Mark')"),
        json!([90, 50, 120, 40])
    );
    assert_eq!(
        ask("update('Mark', {size: [60, '20px'], fill: '#FF0000'}); return at('Mark')"),
        json!([90, 50, 60, 20])
    );
    // With a place as well, that is what it says about its own.
    assert_eq!(
        ask("update('Mark', {x: 200, w: 120}); return [...at('Mark'), get('Mark').x]"),
        json!([180, 50, 120, 20, 200])
    );
    agent.run("update('Mark', {w: 60})");
    let own = "const {w, h, fill} = get('Mark'); return [w ?? null, h ?? null, fill]";
    assert_eq!(ask(own), json!([null, null, "#FF0000"]));
    assert_eq!(ask("return get('Disc').stroke.width"), json!(2));
    // It is that size already, and hugging is all it does anyway.
    assert_eq!(
        agent.run("update('Mark', {w: 'hug', h: 20}); print(box('Mark').h)"),
        "20"
    );
    let why = agent.fail("update('Mark', {w: 'fill'})");
    assert!(
        why.contains("group \"Mark\" (mark0001) is a group, which is as big as what is in it"),
        "{why}"
    );
}

#[test]
fn a_copy_of_a_group_can_have_another_size() {
    let (_office, _, agent) = office(&[mark()]);
    let boxes = agent.value(&format!(
        "{BOX} const small = copy('Mark', {{x: 300, y: 50, w: 30, h: 20}}); return [at(small), at('mark0001')]"
    ));
    assert_eq!(boxes, json!([[295, 50, 30, 20], [90, 50, 60, 40]]));
}

#[test]
fn a_hidden_group_has_no_size_to_change() {
    let (_office, _, agent) = office(&[mark()]);
    let why = agent.fail("update('Mark', {hidden: true}); update('Mark', {w: 30})");
    assert!(why.contains("is hidden, so it isn't anywhere"), "{why}");
    let why = agent.fail("update('Mark', {hidden: true}); scale('Mark', {w: 30})");
    assert!(why.contains("is hidden, so it has no size"), "{why}");
}

#[test]
fn a_use_of_a_group_can_have_another_size() {
    let mut component = mark();
    component["component"] = json!(true);
    let (_office, _, agent) = office(&[component]);
    let sizes = agent.value(
        "const size = (id) => { const {w, h} = box(id); return [w, h]; };
         const small = insert({type: 'use', of: 'Mark', name: 'Small', w: 30, h: 20});
         const row = insert({type: 'frame', layout: 'row', children: [{type: 'use', of: 'Mark', name: 'Wide', w: 180}]});
         const other = copy('Mark', null, {name: 'Other', h: 80});
         const first = [size(small), size('Wide'), size(other)];
         update(small, {w: 60}); update('Wide', {w: 60});
         return [...first, size(small), size('Wide'), size('Mark')]",
    );
    assert_eq!(
        sizes,
        json!([[30, 20], [180, 40], [60, 80], [60, 20], [60, 40], [60, 40]])
    );
}

#[test]
fn a_new_group_says_when_it_is_not_as_big_as_it_should_be() {
    let (_office, _, agent) = office(&[]);
    let right = agent.run(
        "insert({type: 'group', name: 'Right', w: 40, h: 40, children: [{type: 'ellipse', w: 40, h: 40}]})",
    );
    assert!(!right.contains("not the size"), "{right}");
    let wrong = agent.run(
        "insert({type: 'frame', name: 'Row', layout: 'row', children: [
            {type: 'group', name: 'Wrong', w: 48, h: 40, children: [{type: 'ellipse', w: 40, h: 40}]},
        ]})",
    );
    assert!(
        wrong.contains("group \"Wrong\"")
            && wrong.contains("is 40 × 40, not the size it was given"),
        "{wrong}"
    );
    // What comes into it later counts, and so does a size it gets later.
    let later = agent.run(
        "const later = insert({type: 'group', name: 'Later', w: 80, h: 40});
         insert(later, {type: 'rect', w: 80, h: 40});
         const other = insert({type: 'group', name: 'Other', w: 80, children: [{type: 'rect', w: 10, h: 10}]});
         update(other, {w: 20});
         const gone = insert({type: 'group', name: 'Gone', w: 80, children: [{type: 'rect', w: 10, h: 10}]});
         remove(gone)",
    );
    assert!(!later.contains("not the size"), "{later}");
    let instead = agent.run(
        "replace('Right', {type: 'group', name: 'Instead', w: 12, children: [{type: 'rect', w: 10, h: 10}]})",
    );
    assert!(instead.contains("is 10 × 10, not the size"), "{instead}");
}

#[test]
fn a_layer_is_scaled_with_all_in_it() {
    let (_office, _, agent) = office(&[mark(), screen()]);
    let made = agent.value(&format!(
        "{BOX}
         scale('Mark', 0.5); const half = at('Mark');
         scale('Mark', {{w: 120}}); const wide = at('Mark');
         scale('Mark', {{w: 60, h: 60}}); const inside = at('Mark');
         scale(['Mark', 'Disc'], 2);
         return [half, wide, inside, get('Disc').stroke.width]"
    ));
    assert_eq!(
        made,
        json!([[90, 50, 30, 20], [90, 50, 120, 80], [90, 50, 60, 40], 8])
    );
    let screen = agent.value(
        "scale('Home', {h: 200}); const {w, h, padding, gap} = get('Home');
         return [w, h, padding, gap, get('Heading').size, get('Rent').size, get('Card').radius]",
    );
    assert_eq!(screen, json!([150, 200, 10, 6, 12, 8, 6]));
}

#[test]
fn a_copy_gets_its_place_once_it_is_scaled() {
    let (_office, _, agent) = office(&[screen()]);
    let boxes = agent.value(&format!(
        "{BOX} const small = copy('Home', null, {{name: 'Small'}}); scale(small, 0.5);
         const next = copy('Home', null, {{name: 'Next'}}, {{after: small}});
         return [at(small), at(next)]"
    ));
    let [small, next] = [&boxes[0], &boxes[1]];
    assert_eq!(small, &json!([380, 0, 150, 200]));
    assert_eq!(next, &json!([610, 0, 300, 400]));
}

#[test]
fn nonsense_is_refused_with_what_would_work() {
    let (_office, _, agent) = office(&[mark()]);
    let why = agent.fail("scale('Mark')");
    assert!(
        why.contains("scale takes how many times as large, such as 0.5"),
        "{why}"
    );
    let why = agent.fail("scale('Mark', {})");
    assert!(why.contains("is 60 × 40, and scale takes a width"), "{why}");
    let why = agent.fail("scale('Mark', {depth: 4})");
    assert!(
        why.contains("scale takes a number, {w: 64} or {h: 64}, not `depth`"),
        "{why}"
    );
    let why = agent.fail("scale('Mark', 0)");
    assert!(why.contains("0.001 to 1000 times as large, not 0"), "{why}");
    let why = agent.fail("scale(currentPage(), 2)");
    assert!(why.contains("page"), "{why}");
}
