//
//  Zoba
//  news_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for telling an agent what others changed.

use proptest::prelude::*;
use serde_json::json;
use zoba_doc::testing::{edits, play};

use super::*;
use crate::testing::{Asks as _, HOME, Office, button, office, screen};

/// What Claude hears after Codex ran a snippet.
fn heard(code: &str) -> Vec<String> {
    let (office, design, claude) = office(&[screen(), button()[0].clone(), button()[1].clone()]);
    let codex = office.agent("Codex");
    assert!(design.look(claude.author()).is_none(), "it has just looked");
    codex.run(code);
    let news = design.look(claude.author()).map(|news| told(&news));
    // It is only news once.
    assert!(design.look(claude.author()).is_none());
    news.unwrap_or_default()
}

#[test]
fn a_change_is_told_with_what_was_there() {
    assert_eq!(
        heard(
            "update('Rent', {text: 'Rent, due Friday', fill: '#17231F'}); update('Card', {gap: null})"
        ),
        [
            "Codex changed frame \"Card\" (card0001): `gap` was `8` and is gone",
            "Codex changed text \"Rent\" (rent0001): `text` was `\"Rent\"` and is `\"Rent, due \
             Friday\"`, `fill` is `\"#17231F\"`",
        ]
    );
}

#[test]
fn a_new_layer_is_told_once_with_all_that_is_in_it() {
    let added = heard(
        "insert('Card', {type: 'frame', name: 'Row', children: [{type: 'text', text: 'Gas'}]})",
    );
    assert_eq!(added.len(), 1, "{added:?}");
    assert!(
        added[0].starts_with("Codex added frame \"Row\" ("),
        "{added:?}"
    );
    assert!(
        added[0].ends_with("to frame \"Card\" (card0001)"),
        "{added:?}"
    );
    let gone = heard("remove('Card')");
    assert_eq!(gone, ["Codex removed frame \"Card\" (card0001)"]);
}

#[test]
fn a_layer_in_another_place_is_told() {
    assert_eq!(
        heard("move('Rent', 'Home')"),
        ["Codex changed text \"Rent\" (rent0001): it is in `screen01` now"]
    );
}

#[test]
fn variables_and_comments_are_told() {
    let (office, design, claude) = office(&[screen()]);
    assert!(design.look(claude.author()).is_none());
    let codex = office.agent("Codex");
    codex.run("setVariables({ink: '#17231F', gap: 12})");
    codex.run("setVariables({gap: null, ink: '#000000'})");
    codex.told(
        "comments",
        json!({"file": HOME, "action": "add", "layer": "Rent", "text": "Is this right?"}),
    );
    let news = design
        .look(claude.author())
        .map(|news| told(&news))
        .unwrap();
    assert_eq!(news.len(), 3, "{news:?}");
    // What is said is how it is now.
    assert_eq!(news[0], "Codex removed the variable `$gap`");
    assert_eq!(news[1], "Codex set the variable `$ink` to `\"#000000\"`");
    assert!(news[2].starts_with("Codex wrote on text \"Rent\" (rent0001), in comment `"));
    assert!(news[2].ends_with("`: Is this right?"));
    drop(office);
}

#[test]
fn whoever_was_last_is_who_is_named() {
    let (office, design, claude) = office(&[screen()]);
    assert!(design.look(claude.author()).is_none());
    office.agent("Codex").run("update('Rent', {text: 'One'})");
    office.agent("Gemini").run("update('Rent', {text: 'Two'})");
    let news = design
        .look(claude.author())
        .map(|news| told(&news))
        .unwrap();
    assert_eq!(
        news,
        ["Gemini changed text \"Rent\" (rent0001): `text` was `\"Rent\"` and is `\"Two\"`"]
    );
}

#[test]
fn a_lot_of_news_is_cut_short() {
    let news =
        heard("for (let i = 0; i < 40; i++) insert({type: 'rect', name: `R${i}`, w: 5, h: 5})");
    assert_eq!(news.len(), MOST + 1);
    assert_eq!(
        news.last().map(String::as_str),
        Some("and 16 more changes. `read` shows how it is now")
    );
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 48,
        rng_seed: proptest::test_runner::RngSeed::Fixed(20_261_224),
        ..ProptestConfig::default()
    })]

    /// Whatever others do, it is told in lines that aren't too many, and
    /// something is said whenever a layer is different.
    #[test]
    fn anything_that_changed_is_told(all in edits(12), seed in any::<u64>()) {
        let office = Office::new();
        let design = office.add(HOME, &[screen(), button()[0].clone(), button()[1].clone()]);
        let claude = office.agent("Claude");
        prop_assert!(design.look(claude.author()).is_none());
        let codex = office.agent("Codex");
        for (at, edit) in (0..).zip(&all) {
            let _ = design.edit(codex.author(), "Something", |now| {
                play(&now.doc, edit, seed.wrapping_add(at)).map(|(doc, _)| doc).ok_or(())
            });
        }
        let Some(news) = design.look(claude.author()) else { return Ok(()) };
        let lines = told(&news);
        prop_assert!(lines.len() <= MOST + 1);
        prop_assert!(lines.iter().all(|line| !line.is_empty()));
        let layers = |doc: &Document| doc.layers().map(|layer| (layer.id, layer.to_json())).collect::<BTreeMap<_, _>>();
        if layers(&news.seen.doc) != layers(&news.now.doc) {
            prop_assert!(!lines.is_empty());
        }
    }
}
