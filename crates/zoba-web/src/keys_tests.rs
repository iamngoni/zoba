//
//  Zoba
//  keys_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for keys.

use proptest::prelude::*;

use super::*;

fn read(words: &str) -> (String, u8) {
    let combo = Combo::read(words).unwrap();
    (combo.key, combo.held.bits())
}

#[test]
fn keys_are_read_as_people_write_them() {
    for (words, key, held) in [
        ("Enter", "Enter", 0),
        ("return", "Enter", 0),
        ("a", "a", 0),
        ("A", "A", 0),
        ("cmd+a", "a", 4),
        ("Cmd + Shift + Z", "Z", 12),
        ("⌘⇧Z", "Z", 12),
        ("⌘A", "a", 4),
        ("Ctrl-K", "k", 2),
        ("Mod+Enter", "Enter", 4),
        ("alt+ArrowLeft", "ArrowLeft", 1),
        ("option+left", "ArrowLeft", 1),
        ("+", "+", 0),
        ("-", "-", 0),
        ("cmd++", "+", 4),
        ("cmd+-", "-", 4),
        ("space", " ", 0),
        (" ", " ", 0),
        ("f5", "F5", 0),
        ("é", "é", 0),
        ("PgDn", "PageDown", 0),
    ] {
        assert_eq!(read(words), (key.to_owned(), held), "{words}");
    }
    assert_eq!(Combo::read("cmd+enterr"), Err("enterr".to_owned()));
    assert_eq!(Combo::read("f99"), Err("f99".to_owned()));
    assert_eq!(
        Combo::read("  "),
        Ok(Combo {
            held: Held::default(),
            key: " ".to_owned()
        })
    );
    assert!(Combo::read("").is_err());
}

#[test]
fn a_key_that_writes_brings_its_letter() {
    let events = |words: &str| Combo::read(words).unwrap().events();
    let [down, up] = events("a");
    assert_eq!(
        (&down["type"], &down["text"]),
        (&json!("keyDown"), &json!("a"))
    );
    assert_eq!(
        (&down["code"], &down["windowsVirtualKeyCode"]),
        (&json!("KeyA"), &json!(65))
    );
    assert_eq!((&up["type"], &up["text"]), (&json!("keyUp"), &Json::Null));
    assert_eq!(events("enter")[0]["text"], "\r");
    assert_eq!(events("7")[0]["code"], "Digit7");
    assert_eq!(events("tab")[0]["type"], "rawKeyDown");
    assert_eq!(events("space")[0]["code"], "Space");
    let [down, _] = events("f5");
    assert_eq!(
        (&down["windowsVirtualKeyCode"], &down["text"]),
        (&json!(116), &Json::Null)
    );
}

#[test]
fn shortcuts_do_in_a_field_what_a_mac_does() {
    let does = |words: &str| Combo::read(words).unwrap().events()[0]["commands"].clone();
    if cfg!(target_os = "macos") {
        assert_eq!(does("cmd+a"), json!(["selectAll"]));
        assert_eq!(does("cmd+shift+z"), json!(["redo"]));
        assert_eq!(does("cmd+z"), json!(["undo"]));
        assert_eq!(does("alt+backspace"), json!(["deleteWordBackward"]));
    } else {
        // The browser knows by itself what Ctrl does.
        assert_eq!(does("cmd+a"), Json::Null);
        let [down, _] = Combo::read("cmd+shift+z").unwrap().events();
        assert_eq!(down["modifiers"], 0b1010);
    }
    assert_eq!(does("a"), Json::Null);
    let [down, _] = Combo::read("cmd+a").unwrap().events();
    assert_eq!(
        (&down["type"], &down["text"]),
        (&json!("rawKeyDown"), &Json::Null)
    );
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 256,
        rng_seed: proptest::test_runner::RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    #[test]
    fn any_words_are_read_or_refused(words in "\\PC{0,12}") {
        if let Ok(combo) = Combo::read(&words) {
            let [down, up] = combo.events();
            prop_assert_eq!(&down["key"], &json!(combo.key));
            prop_assert_eq!(&up["key"], &json!(combo.key));
        }
    }
}
