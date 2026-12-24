//
//  Zoba
//  agent_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for one agent's connection.

use std::fs;

use proptest::prelude::*;
use serde_json::json;

use super::*;
use crate::testing::{Asks as _, HOME, Office, office, screen};

#[test]
fn a_tool_that_is_not_there_is_named_with_those_that_are() {
    let (_office, _, agent) = office(&[]);
    let why = agent.refused("execute", json!({}));
    assert!(
        why.starts_with("there is no tool `execute`. There are guide, style, files, "),
        "{why}"
    );
    assert!(format!("{agent:?}").starts_with("Agent(Claude"));
}

#[test]
fn a_design_is_found_however_it_is_named() {
    let (office, design, agent) = office(&[screen()]);
    let folder = office.folder.clone();
    let at = |name: &str| office.at(name).display().to_string();
    let same = |agent: &Agent, name: &str| {
        let found = agent
            .open(name)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(found, design, "{name}");
    };
    for name in ["home.zob", "./home.zob", "home", " home.zob ", "Test"] {
        same(&agent, name);
    }
    same(&agent, &at("home.zob"));
    same(&agent, &at("home"));
    same(&agent, &format!("file://{}", at("home.zob")));
    // One that is open is found by its name from anywhere.
    let elsewhere = Agent::new(&office.desk, "Codex", Some(folder.clone()));
    same(&elsewhere, "home.zob");
    same(&elsewhere, "project/home.zob");
    let nowhere = Agent::new(&office.desk, "Codex", None);
    same(&nowhere, "home");
    // Without a project there is a folder for designs that have none.
    let documents = folder.join("home/Documents/Zoba");
    assert_eq!(nowhere.place("a/b.zob"), documents.join("a/b.zob"));
    let home = std::env::home_dir().unwrap();
    assert_eq!(agent.place("~/b.zob"), home.join("b.zob"));
    assert_eq!(elsewhere.place("a.zob"), folder.join("a.zob"));
}

#[test]
fn a_design_that_is_not_there_is_said_with_those_that_are() {
    let office = Office::new();
    let agent = office.agent("Claude");
    let gone = office.at("gone.zob").display().to_string();
    assert_eq!(
        agent.refused("read", json!({"file": "gone.zob"})),
        format!(
            "there is no design at {gone}. No design is open. To make one, use `files` with \
             `action: \"new\"`"
        )
    );
    office.add(HOME, &[]);
    let why = agent.refused("read", json!({"file": "gone.zob"}));
    let open = format!("These are open: `{}`", office.at(HOME).display());
    assert!(why.contains(&open), "{why}");
    let why = agent.refused("read", json!({}));
    assert!(
        why.starts_with("`file` is missing: the path of a .zob file"),
        "{why}"
    );
    fs::write(office.at("odd.zob"), "not a design").unwrap();
    let why = agent.refused("read", json!({"file": "odd.zob"}));
    assert!(why.contains("odd.zob can't be opened: "), "{why}");
    let why = agent.refused("read", json!({"file": "app.pen"}));
    assert!(why.ends_with("is a Pen file. Bring it in with `import`, which makes a .zob file and leaves this one as it is"));
}

#[test]
fn two_designs_with_one_name_are_not_guessed_between() {
    let office = Office::new();
    for folder in ["a", "b"] {
        fs::create_dir(office.at(folder)).unwrap();
        office.add(&format!("{folder}/{HOME}"), &[]);
    }
    let agent = office.agent("Claude");
    let why = agent.refused("read", json!({"file": HOME}));
    assert!(why.starts_with("there is no design at "), "{why}");
    assert!(agent.open("a/home").is_ok());
}

#[test]
fn arguments_that_do_nothing_are_mentioned() {
    let (_office, _, agent) = office(&[screen()]);
    let said = agent.told("read", json!({"file": HOME, "deep": 3}));
    assert!(
        said.ends_with("Take note: `read` doesn't take `deep`, so that did nothing."),
        "{said}"
    );
    // When something else is wrong already, that is enough to know.
    let why = agent.refused("read", json!({"file": HOME, "layers": "Gone", "deep": 3}));
    assert!(!why.contains("doesn't take"), "{why}");
}

#[test]
fn every_reply_has_what_others_did() {
    let (office, _, claude) = office(&[screen()]);
    let codex = office.agent("Codex");
    claude.told("read", json!({"file": HOME}));
    codex.run("update('Rent', {text: 'Rent, due Friday'})");
    let said = claude.told("read", json!({"file": HOME, "layers": "Heading"}));
    assert!(
        said.contains("\nChanged by others since you last looked:\n- Codex changed text \"Rent\""),
        "{said}"
    );
    assert!(
        !claude
            .told("read", json!({"file": HOME}))
            .contains("since you last looked")
    );
    codex.run("update('Rent', {text: 'Rent'})");
    // It is there when something went wrong, too.
    let why = claude.refused("read", json!({"file": HOME, "layers": "Gone"}));
    assert!(why.contains("Changed by others"), "{why}");
}

#[test]
fn what_is_wrong_with_the_file_is_told() {
    let (office, design, agent) = office(&[screen()]);
    design.save().unwrap();
    agent.run("update('Rent', {text: 'Mine'})");
    fs::write(office.at(HOME), "<<<<<<< HEAD\n=======\n>>>>>>> other\n").unwrap();
    assert!(design.save().is_err());
    let said = agent.told("read", json!({"file": HOME}));
    assert!(said.contains("\nNot right with the file:\n- "), "{said}");
}

#[test]
fn snippets_have_a_place_for_each_design() {
    let (office, design, agent) = office(&[screen()]);
    let other = office.add("other.zob", &[]);
    // Both have to be open for it.
    agent.open(HOME).unwrap();
    agent.open("other.zob").unwrap();
    let bench = agent.bench(&design);
    assert!(Arc::ptr_eq(&bench, &agent.bench(&design)));
    assert!(!Arc::ptr_eq(&bench, &agent.bench(&other)));
    office.desk.engine().close(&other, agent.author()).unwrap();
    drop(agent.bench(&design));
    assert_eq!(lock(&agent.benches).len(), 1);
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        rng_seed: proptest::test_runner::RngSeed::Fixed(20_261_224),
        ..ProptestConfig::default()
    })]

    /// Whatever an agent sends, it gets an answer in words, and only `edit`
    /// and the like change anything.
    #[test]
    fn nonsense_gets_an_answer(
        tool in 0..Tool::ALL.len(),
        args in proptest::collection::btree_map(
            proptest::sample::select(&[
                "action", "layers", "find", "code", "text", "name", "version", "size", "area",
                "theme", "depth", "to", "format", "changes", "id", "comment", "fix", "steps",
            ][..]),
            prop_oneof![
                Just(json!(null)), Just(json!(-1)), Just(json!(1e300)), Just(json!([])),
                Just(json!([[1]])), Just(json!({})), Just(json!({"a": 1})), Just(json!("Home")),
                Just(json!("undo")), Just(json!("\u{0}/../é")), Just(json!(true)), Just(json!([{"id": 3}])),
            ],
            0..5,
        ),
    ) {
        let (_office, design, agent) = office(&[screen()]);
        let before = design.now().revision;
        let tool = Tool::ALL[tool];
        let mut map: JsonMap = args.into_iter().map(|(name, value)| (name.to_owned(), value)).collect();
        map.insert("file".to_owned(), json!(HOME));
        let reply = agent.call(tool.name, map);
        prop_assert!(!reply.parts.is_empty());
        prop_assert!(!reply.words().trim().is_empty());
        if tool.only_reads || reply.is_error {
            prop_assert_eq!(design.now().revision, before);
        }
    }
}
