//
//  Zoba
//  snippet_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for running snippets: what is kept, what is forgotten, and what can
//! be mended.

use serde_json::json;

use super::*;
use crate::testing::{Asks as _, HOME, office, screen};

#[test]
fn a_global_is_there_for_the_next_snippet() {
    let (_office, _, agent) = office(&[screen()]);
    agent.run("ids = {rent: find('Rent').id}; const gone = 1");
    assert_eq!(agent.value("ids"), json!({"rent": "rent0001"}));
    assert_eq!(agent.value("typeof gone"), json!("undefined"));
    // A copy is kept, so what is done to it in vain is forgotten.
    let why = agent.fail("ids.rent = 'x'; ids.more = [1]; other = 2; update('Nothing', {})");
    assert!(why.starts_with("Line 1: "), "{why}");
    assert_eq!(agent.value("ids"), json!({"rent": "rent0001"}));
    assert_eq!(agent.value("typeof other"), json!("undefined"));
}

#[test]
fn kept_values_of_every_kind_are_put_back() {
    let (_office, _, agent) = office(&[screen()]);
    agent.run(
        "shared = [1]; all = {map: new Map([['a', {n: 1}]]), set: new Set(['x']), shared, day: new Date(5)};
         all.self = all; double = (n) => n * 2",
    );
    agent.fail(
        "all.map.get('a').n = 9; all.set.add('y'); shared.push(2); double = null; throw new Error('no')",
    );
    let value = agent.value(
        "[all.map.get('a').n, [...all.set], shared, all.shared === shared, all.self === all, double(4), all.day.getTime()]",
    );
    assert_eq!(value, json!([1, ["x"], [1], true, true, 8, 5]));
}

#[test]
fn a_function_that_was_overwritten_is_back_for_the_next_one() {
    let (_office, _, agent) = office(&[screen()]);
    agent.run("find = () => 3; JSON = null");
    assert_eq!(agent.value("find('Rent').id"), json!("rent0001"));
    assert_eq!(agent.value("JSON.stringify([1])"), json!([1]));
}

#[test]
fn a_snippet_that_never_ends_is_stopped() {
    let (_office, design, agent) = office(&[screen()]);
    agent.run("kept = 1");
    let before = design.now().revision;
    let why = agent
        .fail("update('Rent', {text: 'x'}); let many = []; for (;;) many.push('a'.repeat(1e6))");
    assert!(why.contains("Nothing was changed."), "{why}");
    assert!(
        why.contains("What earlier snippets kept in globals is gone too."),
        "{why}"
    );
    assert_eq!(design.now().revision, before);
    assert_eq!(agent.value("typeof kept"), json!("undefined"));
}

#[test]
fn a_failed_snippet_can_be_mended() {
    let (_office, design, agent) = office(&[screen()]);
    let why = agent.fail("const size = 30;\nupdate('Rnt', {size})");
    assert!(why.starts_with("Line 2: "), "{why}");
    assert!(why.contains("\n2 | update('Rnt', {size})\n"), "{why}");
    assert!(
        why.contains("`fix: {edit: 1, changes: [{find, replace}]}`"),
        "{why}"
    );
    let fix = |fix: Json| json!({"file": HOME, "fix": fix});
    let mended = json!({"edit": 1, "changes": [{"find": "Rnt", "replace": "Rent"}]});
    agent.told("edit", fix(mended.clone()));
    let size = |name: &str| {
        let doc = design.now().doc;
        let layer = doc.layers().find(|layer| layer.name() == name).cloned();
        layer.unwrap().to_json()["size"].clone()
    };
    assert_eq!(size("Rent"), json!(30));
    // As Pen has it, and without a number it is the last one.
    agent.fail("update('Fibr', {size: 40})");
    let edits = json!([{"old_string": "Fibr", "new_string": "Fibre"}]);
    agent.told("edit", json!({"file": HOME, "edits": edits}));
    assert_eq!(size("Fibre"), json!(40));
    agent.told(
        "edit",
        json!({"file": HOME, "editId": 1, "edits": mended["changes"]}),
    );
    let why = agent.refused("edit", fix(json!({"edit": 7, "changes": []})));
    assert_eq!(why, "that snippet isn't kept any more. These are: 1, 2");
    let why = agent.refused(
        "edit",
        fix(json!({"changes": [{"find": "Gas", "replace": ""}]})),
    );
    assert_eq!(why, "`\"Gas\"` isn't in it");
}

#[test]
fn only_the_last_failures_are_kept() {
    let mut bench = Bench::default();
    let nothing = json!([]);
    assert_eq!(
        bench.mended(None, &nothing).unwrap_err(),
        "there is no snippet that failed, so there is nothing to fix. Give `code`"
    );
    for number in 1..=KEPT + 2 {
        assert_eq!(bench.failed(format!("print({number})")), number);
    }
    assert_eq!(bench.mended(None, &nothing), Ok("print(22)".to_owned()));
    assert_eq!(bench.mended(Some(3), &nothing), Ok("print(3)".to_owned()));
    assert!(
        bench
            .mended(Some(2), &nothing)
            .unwrap_err()
            .contains("These are: 3, 4,")
    );
}

#[test]
fn the_line_of_an_error_is_shown_short() {
    let code = "one\n   two  \n\n".to_owned() + &"x".repeat(200);
    assert_eq!(line_of(&code, 1), Some("1 | one".to_owned()));
    assert_eq!(line_of(&code, 2), Some("2 | two".to_owned()));
    assert_eq!(line_of(&code, 3), None);
    assert_eq!(line_of(&code, 4), Some(format!("4 | {}…", "x".repeat(160))));
    assert_eq!(line_of(&code, 0), None);
    assert_eq!(line_of(&code, 9), None);
}
