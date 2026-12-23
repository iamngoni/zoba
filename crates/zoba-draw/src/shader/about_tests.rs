//
//  Zoba
//  about_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the notes on uniforms.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use super::*;

fn of(source: &str) -> Notes {
    let (_, notes) = notes(source).pop().unwrap();
    notes
}

#[test]
fn notes_are_read_from_the_comment_above() {
    let notes =
        of("/**\n * @label Dot size\n * @default 32\n * @range 1, 64\n */\nuniform float u_size;");
    assert_eq!(notes.label.as_deref(), Some("Dot size"));
    assert_eq!(notes.default.as_deref(), Some("32"));
    assert_eq!((notes.min, notes.max), (Some(1.0), Some(64.0)));
    assert_eq!(notes.numbers(), [32.0]);
}

#[test]
fn notes_can_be_beside_a_uniform_or_in_plain_comments() {
    let beside = of("uniform float u_a; // @default 2 @range [0, 5]");
    assert_eq!((beside.numbers(), beside.max), (vec![2.0], Some(5.0)));
    let above = of("// @min 1\n// @max: 4\nuniform float u_a;");
    assert_eq!((above.min, above.max), (Some(1.0), Some(4.0)));
    let one = of("/** @color */ uniform vec3 u_a;");
    assert!(one.is_color);
}

#[test]
fn notes_are_about_one_uniform_only() {
    let source = "/** @default 1 */ uniform float a;\nuniform float b;\nfloat c;\n\
        /** @default 2 */\nfloat d() { return 1.; }\nuniform float e, f; // @default 3\n\
        // a remark\nuniform highp float g[2];";
    let all = notes(source);
    let all: Vec<_> = all
        .iter()
        .map(|(name, notes)| (name.as_str(), notes.numbers()))
        .collect();
    let wanted = [
        ("a", vec![1.0]),
        ("b", vec![]),
        ("e", vec![3.0]),
        ("f", vec![3.0]),
        ("g", vec![]),
    ];
    assert_eq!(all, wanted);
}

#[test]
fn a_default_can_be_written_in_many_ways() {
    let numbers = |text: &str| of(&format!("/** @default {text} */ uniform vec3 a;")).numbers();
    assert_eq!(numbers("#FF0000"), [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(numbers("\"#00f\""), [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(numbers("vec3(1.0, 2, .5)"), [1.0, 2.0, 0.5]);
    assert_eq!(numbers("1, 2, 3"), [1.0, 2.0, 3.0]);
    assert_eq!(numbers("[1 2 3]"), [1.0, 2.0, 3.0]);
    assert_eq!((numbers("true"), numbers("false")), (vec![1.0], vec![0.0]));
    assert_eq!(numbers("something"), [0.0; 0]);
    assert_eq!(of("uniform float a;").numbers(), [0.0; 0]);
}

#[test]
fn some_uniforms_are_filled_in_by_zoba() {
    let role = |note: &str| of(&format!("/** @{note} */ uniform vec2 a;")).role("a");
    assert_eq!(role("resolution"), Some(Role::Size));
    assert_eq!(role("time"), Some(Role::Time));
    assert_eq!(role("mouse"), Some(Role::Pointer));
    assert_eq!(role("content"), Some(Role::Object));
    assert_eq!(role("backdrop"), Some(Role::Backdrop));
    assert_eq!(role("sdf"), Some(Role::Field));
    assert_eq!(role("nothing"), None);
    let named = |name: &str| Notes::default().role(name);
    for name in ["u_resolution", "uResolution", "iResolution", "resolution"] {
        assert_eq!(named(name), Some(Role::Size), "{name}");
    }
    assert_eq!(
        (named("u_time"), named("iMouse")),
        (Some(Role::Time), Some(Role::Pointer))
    );
    assert_eq!(named("u_size"), None);
    let own = of("/** @default 3 */ uniform float u_time;");
    assert_eq!(own.role("u_time"), None, "it has a value of its own");
}

#[test]
fn odd_comments_do_no_harm() {
    assert!(notes("").is_empty());
    assert!(notes("/* never ends").is_empty());
    assert!(notes("uniform").is_empty());
    assert_eq!(notes("é uniform float a; uniform float b;").len(), 1);
    assert_eq!(of("/* @label */ uniform float a;").label, None);
    assert_eq!(
        of("/* me@home.org @default 4 */ uniform float a;").numbers(),
        [4.0]
    );
}
