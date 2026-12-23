//
//  Zoba
//  glsl_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for reading GLSL.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use proptest::prelude::*;

use super::*;

/// The words of a shader with spaces between them.
fn words(source: &str) -> String {
    let tokens = read(source).unwrap();
    let words: Vec<_> = tokens.iter().map(|token| &*token.text).collect();
    words.join(" ")
}

fn wrong(source: &str) -> String {
    read(source).unwrap_err().to_string()
}

#[test]
fn a_shader_is_split_into_words() {
    assert_eq!(words("float a=b.x*2.;"), "float a = b . x * 2.0 ;");
    assert_eq!(words("i++;j<=k&&!l"), "i ++ ; j <= k && ! l");
    assert_eq!(words("a // gone\n/* gone\ntoo */ b"), "a b");
}

#[test]
fn numbers_are_written_as_skia_writes_them() {
    assert_eq!(
        words("1. .5 2.0f 1e3 1.E-3 0x1Fu 7u 3.lf"),
        "1.0 0.5 2.0 1e3 1.0e-3 0x1f 7 3.0"
    );
}

#[test]
fn words_know_their_lines() {
    let lines: Vec<_> = read("a\nb /*\n\n*/ c\\\nd\n\ne")
        .unwrap()
        .iter()
        .map(|token| token.line)
        .collect();
    assert_eq!(lines, [1, 2, 4, 5, 7]);
}

#[test]
fn macros_are_written_out() {
    assert_eq!(words("#define PI 3.14\nPI * PI"), "3.14 * 3.14");
    assert_eq!(
        words("#define SQ(x) ((x)*(x))\nSQ(a+b)"),
        "( ( a + b ) * ( a + b ) )"
    );
    assert_eq!(words("#define A B\n#define B C\nA"), "C");
    assert_eq!(
        words("#define ADD(a, b) a+b\nADD(f(x, y), 2)"),
        "f ( x , y ) + 2"
    );
    assert_eq!(words("#define NOTHING() 1\nNOTHING()"), "1");
    assert_eq!(
        words("#define F(x) x\nF + F(2)"),
        "F + 2",
        "a name alone is left"
    );
    assert_eq!(
        words("#define A (1)\nA"),
        "( 1 )",
        "a space means there are no values"
    );
    assert_eq!(words("#define A 1\n#undef A\nA"), "A");
    assert_eq!(words("#define LONG a + \\\n b\nLONG"), "a + b");
}

#[test]
fn a_macro_that_names_itself_stops() {
    assert_eq!(words("#define a a + 1\na"), "a + 1");
    assert_eq!(words("#define a b\n#define b a\na b"), "a b");
}

#[test]
fn macros_can_not_grow_for_ever() {
    let line = |at: usize| format!("#define A{at} {}\n", format!("A{} ", at - 1).repeat(10));
    let lines: String = (1..12).map(line).collect();
    let source = format!("#define A0 x x x x x x x x x x\n{lines}A11");
    assert!(wrong(&source).contains("never seem to end"));
}

#[test]
fn conditions_choose_what_counts() {
    let pick = |head: &str| words(&format!("{head}\nyes\n#else\nno\n#endif"));
    for head in [
        "#ifdef GL_ES",
        "#ifndef NOPE",
        "#if 1",
        "#if defined(GL_ES) && !defined NOPE",
        "#if __VERSION__ < 300",
        "#if (1 + 2) * 3 == 9 || NOPE",
        "#if 7 / 2 == 3 && 7 % 2 == 1 && -1 < +1",
        "#if 0x10 >= 16 && 3 <= 3 && 4 > 3 && 1 != 2 && 5 - 3 == 2",
    ] {
        assert_eq!(pick(head), "yes", "{head}");
    }
    for head in ["#ifdef NOPE", "#ifndef GL_ES", "#if 0", "#if NOPE"] {
        assert_eq!(pick(head), "no", "{head}");
    }
    let chain = "#if A == 1\none\n#elif A == 2\ntwo\n#elif A == 2\nagain\n#else\nmore\n#endif";
    assert_eq!(words(&format!("#define A 1\n{chain}")), "one");
    assert_eq!(words(&format!("#define A 2\n{chain}")), "two");
    assert_eq!(words(&format!("#define A 3\n{chain}")), "more");
    let nested = "#if 0\n#if 1\na\n#else\nb\n#endif\n#define X 1\n#elif 1\nc\n#endif\nX";
    assert_eq!(words(nested), "c X");
}

#[test]
fn what_browsers_ignore_is_ignored() {
    let source = "#version 100\n#extension GL_OES_standard_derivatives : enable\n#pragma x\n#\na";
    assert_eq!(words(source), "a");
}

#[test]
fn mistakes_say_where_they_are() {
    for (source, message) in [
        ("a\n/* b", "line 2: a comment that starts here never ends"),
        ("a\n#if 1\nb", "line 2: this #if has no #endif"),
        ("#endif", "line 1: this #endif has no #if"),
        ("#else", "line 1: this #else has no #if"),
        ("#elif 1", "line 1: this #elif has no #if"),
        ("#ifdef", "line 1: a name is missing here"),
        ("#define", "line 1: a macro looks like"),
        ("#define 1 2", "line 1: a macro looks like"),
        ("#error No way", "line 1: No way"),
        (
            "#inclde <a>",
            "line 1: `#inclde` isn't something GLSL knows",
        ),
        ("#if 1 +", "line 1: this condition can't be worked out"),
        ("#if (1", "line 1: this condition can't be worked out"),
        ("#if 1 / 0", "line 1: this condition can't be worked out"),
        ("#if defined", "line 1: `defined` needs a name"),
        (
            "#define F(a, b) a\nF(1)",
            "line 2: `F` takes 2 values, and was given 1",
        ),
        (
            "#define F(a) a\nF(1",
            "line 2: a bracket is never closed here",
        ),
    ] {
        assert!(
            wrong(source).starts_with(message),
            "{source:?}: {}",
            wrong(source)
        );
    }
}

proptest! {
    #![proptest_config(zoba_file::testing::config(256))]

    /// Nothing anyone writes breaks the reader, and it always finishes.
    #[test]
    fn anything_can_be_read(source in "[a-c0-9#\\n(){},.;/*\\\\ +-]{0,60}|\\PC{0,30}") {
        let _ = read(&source);
        let _ = read(&format!("#define a(b) b b\n#if {source}\n#endif"));
    }

    #[test]
    fn words_come_back_as_they_were(all in prop::collection::vec("[a-z_][a-z0-9_]{0,6}|[+*=;,(){}]", 0..30)) {
        prop_assert_eq!(words(&all.join(" ")), all.join(" "));
    }
}
