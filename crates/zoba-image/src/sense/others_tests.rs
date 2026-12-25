//
//  Zoba
//  others_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what words are where the system says nothing about them.

use super::{
    super::super::{Class, pair},
    *,
};

fn classes(text: &str) -> Vec<Class> {
    let words: Vec<_> = text.split(' ').collect();
    Sense::new().classes(text, &words)
}

#[test]
fn names_say_most() {
    use Class::{Name, Noun, Other, Verb};
    assert_eq!(classes("Harare skyline"), [Name, Noun]);
    assert_eq!(classes("harare city"), [Name, Noun]);
    assert_eq!(classes("Skyline of Bulawayo")[2], Name);
    assert_eq!(classes("a street in Mbare")[3], Name);
    assert_eq!(classes("Laptop on a desk")[0], Noun);
    assert_eq!(classes("woman working on a laptop")[..2], [Noun, Verb]);
    assert_eq!(classes("team meeting in an office")[..2], [Noun, Noun]);
    assert_eq!(classes("modern paintings"), [Other, Noun]);
    assert_eq!(classes("bread 42"), [Noun, Other]);
}

#[test]
fn british_words_are_known_too() {
    let sense = Sense::new();
    for (british, american) in [
        ("cosy", Some("cozy")),
        ("Lorry's", Some("truck")),
        ("Farmers", Some("farmers")),
        ("Mbare", None),
    ] {
        assert_eq!(sense.plain(british).as_deref(), american, "{british}");
    }
}

#[test]
fn some_words_belong_together() {
    assert_eq!(pair("living", "room"), Some("living_room"));
    assert_eq!(pair("solar", "panels"), Some("solar_panel"));
    assert_eq!(pair("fresh", "bread"), None);
}
