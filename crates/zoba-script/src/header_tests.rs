//
//  Zoba
//  header_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::fmt::Write as _;

use proptest::{collection::vec, prelude::*, test_runner::RngSeed};

use super::*;

fn header(source: &str) -> Header {
    Header::read(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn input(line: &str) -> ScriptInput {
    let mut inputs = header(&format!("/** @input {line} */")).inputs;
    assert_eq!(inputs.len(), 1, "{line}");
    inputs.remove(0)
}

fn mistake(line: &str) -> String {
    match Header::read(&format!("/**\n * {line}\n */\nreturn []")) {
        Err(error) => {
            assert_eq!((error.kind, error.line), (ScriptErrorKind::Header, Some(2)));
            error.message
        }
        Ok(header) => panic!("{line} gave {header:?}"),
    }
}

fn number(value: f64) -> Input {
    Input::Number(Real::new(value).expect("a number"))
}

fn plain() -> ScriptInputKind {
    ScriptInputKind::Number {
        min: None,
        max: None,
        step: None,
    }
}

#[test]
fn reads_what_a_script_takes() {
    let header = header(
        "/**
          * @schema 2.28
          * @input reps: string = \"92,95,|,h\"
          * @input mark: number = 8
          * @input slant: number = -.62
          * @input color: color = #14160E
          * @input hand: color = $brand/dark  Behind the bars
          * @input on: boolean = true
          * @input item: ref
          * @input shape: enum(\"round\", 'square', flat) = \"square\"
          */
         // Draws bars.
         const W = pencil.width; // @input late: number
         /* @input later: number */
         return [];",
    );
    assert_eq!(header.schema.as_deref(), Some("2.28"));
    let read: Vec<_> = header
        .inputs
        .iter()
        .map(|input| (&*input.name, &input.kind, input.default.as_ref()))
        .collect();
    let shapes = ["round", "square", "flat"].map(str::to_owned).to_vec();
    assert_eq!(
        read,
        [
            (
                "reps",
                &ScriptInputKind::Text,
                Some(&Input::Text("92,95,|,h".into()))
            ),
            ("mark", &plain(), Some(&number(8.0))),
            ("slant", &plain(), Some(&number(-0.62))),
            (
                "color",
                &ScriptInputKind::Color,
                Some(&Input::Text("#14160E".into()))
            ),
            (
                "hand",
                &ScriptInputKind::Color,
                Some(&Input::Var("brand/dark".into()))
            ),
            ("on", &ScriptInputKind::Toggle, Some(&Input::Toggle(true))),
            ("item", &ScriptInputKind::Component, None),
            (
                "shape",
                &ScriptInputKind::Choice(shapes),
                Some(&Input::Text("square".into()))
            ),
        ]
    );
    assert_eq!(header.inputs[4].about, "Behind the bars");
}

#[test]
fn reads_other_comments_too() {
    let lines = header("\n// @input a: number = 1\n\n//   @input b: text = Hello there\nlet c");
    assert_eq!(lines.schema, None);
    assert_eq!(lines.inputs.len(), 2);
    assert_eq!(
        lines.inputs[1].default,
        Some(Input::Text("Hello there".into()))
    );
    assert_eq!(header(""), Header::default());
    assert_eq!(header("return []"), Header::default());
    assert_eq!(header("/* nothing */ return []"), Header::default());
    assert_eq!(
        header("/** @schema 2.11 */").schema.as_deref(),
        Some("2.11")
    );
    let twice = header("/** @input a: number = 1\n@input a: string = \"x\" */");
    assert_eq!(twice.inputs.len(), 1, "the last one counts");
}

#[test]
fn reads_what_only_zoba_has() {
    let count = input("count: number = 12 [3, 40, 0.5]  How many bars there are");
    assert_eq!(
        count.kind,
        ScriptInputKind::Number {
            min: Some(3.0),
            max: Some(40.0),
            step: Some(0.5)
        }
    );
    assert_eq!(count.about, "How many bars there are");
    let open = input("count: number [0, 1] From none to all");
    assert_eq!(
        (open.default, open.about.as_str()),
        (None, "From none to all")
    );
    assert_eq!(
        input("count: number = 2 [see below]").about,
        "[see below]",
        "only numbers are a range"
    );
    let values = input("values: numbers = [4, 8.5, -15]  What to show");
    let numbers = [4.0, 8.5, -15.0].map(|value| Real::new(value).expect("a number"));
    assert_eq!(values.default, Some(Input::Numbers(numbers.to_vec())));
    assert_eq!(values.about, "What to show");
    assert_eq!(
        input("values: numbers = 4, 8.5, -15").default,
        Some(Input::Numbers(numbers.to_vec()))
    );
    assert_eq!(
        input("photo: image = p1cture1").kind,
        ScriptInputKind::Picture
    );
    assert_eq!(
        input("second: numbers = []  Compared with").default,
        Some(Input::Numbers(Vec::new()))
    );
    let color = input("color: color = $accent or #2F6BFF  Of the bars");
    assert_eq!(color.default, Some(Input::Var("accent".into())));
    assert_eq!(color.fallback, Some(Input::Text("#2F6BFF".into())));
    assert_eq!(color.about, "Of the bars");
    let count = input("count: number = $columns or 4 [1, 12]  Side by side");
    assert_eq!(count.fallback, Some(number(4.0)));
    assert_eq!(count.about, "Side by side");
    assert_eq!(input("a: number = 4 or more").about, "or more");
    let color = input("color: colour = rgb(10, 20, 30) Of the bars");
    assert_eq!(color.default, Some(Input::Text("rgb(10, 20, 30)".into())));
    assert_eq!(color.about, "Of the bars");
    let words = input(r#"words: text = "say \"hi\"\nthere" Said once"#);
    assert_eq!(words.default, Some(Input::Text("say \"hi\"\nthere".into())));
    assert_eq!(words.about, "Said once");
}

#[test]
fn says_what_is_wrong_with_a_line() {
    assert_eq!(
        mistake("@input count = 3"),
        "an input is written like `@input count: number = 12`, not `@input count = 3`"
    );
    assert_eq!(
        mistake("@input count: nmber = 3"),
        format!("`nmber` isn't a type. Use {KINDS}")
    );
    assert_eq!(
        mistake("@input count: number = many"),
        "`count` has to start as a number, not `many`"
    );
    assert_eq!(
        mistake("@input on: boolean = yes"),
        "`on` has to start as true or false, not `yes`"
    );
    assert_eq!(
        mistake("@input s: enum(\"a\", \"b\") = \"c\""),
        "`s` has to start as one of a, b, not `\"c\"`"
    );
    for line in [
        "@input : number",
        "@input a b: number",
        "@input a: enum",
        "@input a: enum()",
        "@input a: enum(\"a\"",
        "@input a: enum(\"a",
        "@input a: string = \"a",
        "@input a: color =",
        "@input a: numbers = 1, b",
        "@input a: numbers = [1",
        "@input a: number = $",
        "@input a: number = $b or c",
    ] {
        mistake(line);
    }
}

#[test]
fn gives_a_script_what_its_layer_says() {
    let header = header(
        "/**
          * @input count: number = 3
          * @input values: numbers
          * @input label: string = $greeting
          * @input on: boolean
          * @input color: color = $gone
          * @input ink: color = $gone or #6B7280
          * @input word: string = $greeting or \"Hello\"
          * @input shape: enum(\"round\", \"square\")
          * @input item: ref
          */",
    );
    let look_up = |name: &str| (name == "greeting").then(|| json!("Good morning"));
    let given = |inputs: &[(&str, Input)]| {
        let inputs = inputs
            .iter()
            .map(|(name, input)| ((*name).into(), input.clone()))
            .collect();
        let mut notes = Vec::new();
        let given = header.given(&inputs, look_up, &mut notes);
        (Json::Object(given), notes)
    };
    let (own, notes) = given(&[]);
    assert_eq!(
        own,
        json!({"count": 3, "values": [], "label": "Good morning", "on": false, "color": "#000000", "ink": "#6B7280", "word": "Good morning", "shape": "round", "item": ""})
    );
    assert_eq!(notes, [""; 0]);

    let text = |text: &str| Input::Text(text.into());
    let (asked, notes) = given(&[
        ("count", text(" 7 ")),
        ("values", text("1, 2 3")),
        ("label", number(12.0)),
        ("on", text("true")),
        ("color", text("#FF0000")),
        ("shape", text("square")),
    ]);
    assert_eq!(
        asked,
        json!({"count": 7, "values": [1, 2, 3], "label": "12", "on": true, "color": "#FF0000", "ink": "#6B7280", "word": "Good morning", "shape": "square", "item": ""})
    );
    assert_eq!(notes, [""; 0]);
    let (one, _) = given(&[("values", number(4.0)), ("on", text("false"))]);
    assert_eq!((&one["values"], &one["on"]), (&json!([4]), &json!(false)));

    let (odd, notes) = given(&[
        ("count", text("lots")),
        ("on", text("maybe")),
        ("shape", text("oval")),
        ("colour", text("#FF0000")),
        ("values", text("a")),
        ("color", number(1.0)),
        ("label", Input::Numbers(vec![Real::ZERO])),
    ]);
    assert_eq!(
        (&odd["count"], &odd["colour"]),
        (&json!(3), &json!("#FF0000"))
    );
    assert_eq!(
        notes,
        [
            "It has no `colour`, only count, values, label, on, color, ink, word, shape, item",
            "`count` has to be a number, not \"lots\"",
            "`values` has to be numbers such as [4, 8, 15], not \"a\"",
            "`label` has to be words, not [0]",
            "`on` has to be true or false, not \"maybe\"",
            "`color` has to be a colour, not 1",
            "`shape` has to be one of round, square, not \"oval\"",
        ]
    );
    let mut notes = Vec::new();
    let inputs = [("a".into(), number(1.0))].into_iter().collect();
    Header::default().given(&inputs, |_| None, &mut notes);
    assert_eq!(
        notes,
        ["It has no `a`: its first comment doesn't list any inputs"]
    );
}

#[test]
fn what_an_input_is_without_a_value_depends_on_its_kind() {
    let header = header(
        "/**
          * @input count: number
          * @input photo: image
          * @input row: ref
          * @input words: string = \"one\\ttwo\\nthree\"
          */",
    );
    let given = |inputs: &[(&str, Input)]| {
        let inputs = inputs
            .iter()
            .map(|(name, input)| ((*name).into(), input.clone()));
        let mut notes = Vec::new();
        let given = header.given(&inputs.collect(), |_| None, &mut notes);
        (Json::Object(given), notes)
    };
    assert_eq!(
        given(&[]).0,
        json!({"count": 0, "photo": "", "row": "", "words": "one\ttwo\nthree"})
    );
    let odd = [
        ("photo", number(1.0)),
        ("row", Input::Toggle(true)),
        ("count", Input::Var("n".into())),
    ];
    assert_eq!(
        given(&odd).1,
        [
            "`count` has to be a number, not \"$n\"",
            "`photo` has to be a picture in the file, not 1",
            "`row` has to be a component, not true",
        ]
    );
}

fn some_kind() -> impl Strategy<Value = (ScriptInputKind, String, Option<Input>, String)> {
    let word = "[a-z][a-z0-9 ,()\"']{0,12}";
    let quoted = |word: &str| format!("{word:?}");
    prop_oneof![
        (-1e6..1e6_f64, 0..100_i32).prop_map(|(value, max)| {
            let value = Real::new(value).expect("a number");
            let kind = ScriptInputKind::Number {
                min: Some(0.0),
                max: Some(f64::from(max)),
                step: None,
            };
            let range = format!("[0, {max}]");
            (kind, "number".into(), Some(Input::Number(value)), range)
        }),
        word.prop_map(|word| (
            ScriptInputKind::Text,
            "string".into(),
            Some(Input::Text(word.into())),
            String::new()
        )),
        any::<bool>().prop_map(|on| (
            ScriptInputKind::Toggle,
            "boolean".into(),
            Some(Input::Toggle(on)),
            String::new()
        )),
        Just((
            ScriptInputKind::Component,
            "ref".into(),
            None,
            String::new()
        )),
        vec(word, 1..4).prop_map(move |words| {
            let list: Vec<_> = words.iter().map(|word| quoted(word)).collect();
            let last = Input::Text(words[words.len() - 1].as_str().into());
            (
                ScriptInputKind::Choice(words),
                format!("enum({})", list.join(", ")),
                Some(last),
                String::new(),
            )
        }),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    /// Whatever is written down is read back.
    #[test]
    fn reads_what_was_written(all in vec((some_kind(), "[A-Z][a-z ]{0,20}[a-z]"), 0..6)) {
        let mut source = "/**\n * Bars.\n".to_owned();
        for (index, ((_, kind, default, range), about)) in all.iter().enumerate() {
            write!(source, " * @input in{index}: {kind}").expect("room");
            if let Some(default) = default {
                write!(source, " = {}", json_of(default)).expect("room");
            }
            writeln!(source, " {range} {about}").expect("room");
        }
        source.push_str(" */\nreturn [];");
        let read = Header::read(&source).map_err(|error| TestCaseError::fail(format!("{source}{error}")))?;
        prop_assert_eq!(read.inputs.len(), all.len());
        for (input, ((kind, _, default, _), about)) in read.inputs.iter().zip(&all) {
            prop_assert_eq!(&input.kind, kind);
            prop_assert_eq!(&input.default, default);
            prop_assert_eq!(&input.about, about);
        }
    }

    /// No comment makes it fail in any other way than by saying so.
    #[test]
    fn survives_anything(text in "(//|/\\*\\*?|\\*|\\*/| |\n|@input |@schema |[a-z:=\"'$\\[\\](),0-9.#]){0,60}") {
        let _ = Header::read(&text);
    }
}
