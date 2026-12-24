//
//  Zoba
//  shelf_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for ready-made shaders and scripts.

#![allow(clippy::unwrap_used, reason = "tests may be blunt")]

use std::{collections::HashSet, fs};

use zoba_draw::{InputKind, ShaderInput, shader_inputs};
use zoba_file::Input;
use zoba_script::{Header, ScriptInput, ScriptInputKind};

use super::*;

fn of(sort: Sort) -> impl Iterator<Item = &'static Ready> {
    Ready::all().iter().filter(move |ready| ready.sort == sort)
}

#[test]
fn every_file_is_in_the_list() {
    let mut names = HashSet::new();
    for (folder, files) in [("shaders", SHADERS), ("scripts", SCRIPTS)] {
        let folder = format!("{}/{folder}", env!("CARGO_MANIFEST_DIR"));
        assert_eq!(fs::read_dir(folder).unwrap().count(), files.len());
        for (name, _) in files {
            assert!(names.insert(*name), "{name} is there twice");
            assert!(Ready::named(name).is_some(), "{name} can't be read");
        }
    }
    assert_eq!(names.len(), Ready::all().len());
    for sort in Sort::ALL {
        assert!(of(sort).count() > 4, "{sort:?}");
        assert!(!sort.title().is_empty());
    }
}

#[test]
fn everything_says_what_it_is() {
    for ready in Ready::all() {
        let name = ready.name;
        assert!(!ready.title.is_empty() && ready.title.len() < 24, "{name}");
        assert!((40..220).contains(&ready.about.len()), "{name}");
        assert!(ready.about.ends_with('.'), "{name}: {}", ready.about);
        assert!(!ready.takes.is_empty(), "{name}");
        for given in &ready.takes {
            assert!(!given.about.is_empty(), "{name}: {}", given.name);
            assert!(!given.about.ends_with('.'), "{name}: {}", given.about);
        }
        let is_script = ready.sort == Sort::Script;
        assert_eq!(ready.mime() == "text/javascript", is_script);
        let ending = if is_script { "js" } else { "glsl" };
        assert_eq!(ready.file_name(), format!("{}.{ending}", ready.name));
        let asset = ready.asset();
        assert_eq!(asset.id.name(), ready.name);
    }
}

/// What a shader takes the way it is listed: name, usual value and range.
fn listed(input: &ShaderInput) -> (String, String) {
    let range = match &input.kind {
        InputKind::Number {
            min: Some(min),
            max: Some(max),
            ..
        } => format!("{min}, {max}"),
        _ => String::new(),
    };
    (input.name.to_string(), range)
}

#[test]
fn every_shader_runs_and_takes_what_the_list_says() {
    for ready in Ready::all().iter().filter(|one| one.sort != Sort::Script) {
        let inputs = shader_inputs(ready.text);
        let inputs = inputs.unwrap_or_else(|error| panic!("{}: {error}", ready.name));
        let own: Vec<_> = inputs.iter().map(listed).collect();
        let said: Vec<_> = ready
            .takes
            .iter()
            .map(|given| (given.name.to_owned(), given.range.to_owned()))
            .collect();
        assert_eq!(said, own, "{}", ready.name);
        for (input, given) in inputs.iter().zip(&ready.takes) {
            assert!(input.default.is_some(), "{}: {}", ready.name, input.name);
            assert_eq!(&*input.label, given.about, "{}", ready.name);
            assert!(given.variable.is_empty());
        }
    }
}

/// A value the way the list has it.
fn written(input: Option<&Input>) -> String {
    match input {
        None => String::new(),
        Some(Input::Number(number)) => number.get().to_string(),
        Some(Input::Toggle(is_on)) => is_on.to_string(),
        Some(Input::Text(text)) => text.to_string(),
        Some(Input::Numbers(all)) => {
            let all: Vec<String> = all.iter().map(|one| one.get().to_string()).collect();
            format!("[{}]", all.join(", "))
        }
        Some(Input::Var(name)) => format!("${name}"),
    }
}

#[test]
fn every_script_takes_what_the_list_says() {
    let is_color = |input: &ScriptInput| input.kind == ScriptInputKind::Color;
    for ready in of(Sort::Script) {
        let header = Header::read(ready.text);
        let header = header.unwrap_or_else(|error| panic!("{}: {error}", ready.name));
        assert_eq!(header.schema, None);
        assert_eq!(header.inputs.len(), ready.takes.len(), "{}", ready.name);
        for (input, given) in header.inputs.iter().zip(&ready.takes) {
            let what = format!("{}: {}", ready.name, given.name);
            assert_eq!(&*input.name, given.name);
            assert_eq!(input.about, given.about, "{what}");
            let first = written(input.default.as_ref());
            let (variable, usual) = match &input.fallback {
                Some(other) => (first, written(Some(other))),
                None => (String::new(), first),
            };
            assert_eq!(given.variable, variable, "{what}");
            assert_eq!(given.usual.trim(), usual.trim(), "{what}");
            // Whatever follows a variable works in a design without it.
            assert!(!is_color(input) || !usual.starts_with('$'), "{what}");
        }
    }
}

#[test]
fn things_are_found_by_name_and_by_what_they_look_like() {
    for name in ["paper", " Paper ", "paper.glsl", "PAPER"] {
        assert_eq!(Ready::named(name).unwrap().name, "paper", "{name}");
    }
    for name in ["round-words", "Round words", "round_words.js"] {
        assert_eq!(Ready::named(name).unwrap().name, "round-words", "{name}");
    }
    assert!(Ready::named("marble").is_none());
    let names = |words: &str| -> Vec<&str> {
        let found = Ready::for_words(words);
        found.iter().map(|ready| ready.name).collect()
    };
    assert!(names("a pane of glass").contains(&"frosted"));
    assert!(names("mountains").contains(&"contours"));
    assert!(names("the and for").is_empty());
}

#[test]
fn a_wrong_name_gets_an_offer() {
    assert_eq!(Ready::meant("papper"), ". Did you mean `paper`?");
    let glass = Ready::meant("glass");
    assert!(glass.starts_with(". Close to it: "), "{glass}");
    assert_eq!(Ready::meant("knitting"), "");
}
