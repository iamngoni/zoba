//
//  Zoba
//  wear_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for giving a design a look.

#![allow(clippy::unwrap_used, reason = "tests may be blunt")]

use proptest::prelude::*;
use zoba_doc::{
    VarTable,
    testing::{blank, map},
};
use zoba_file::{Bind, Theme, testing::config};

use super::*;

fn color(doc: &Document, name: &str, mode: Option<&str>) -> Color {
    let table = VarTable::new(doc);
    let axis = doc.axes().iter().find(|axis| axis.name.starts_with("mode"));
    let asked = mode.zip(axis).map(|(mode, axis)| {
        let mode = axis
            .values
            .iter()
            .find(|own| own.eq_ignore_ascii_case(mode));
        (axis.name.clone(), mode.unwrap().clone())
    });
    let theme = table.theme(&Theme(asked.into_iter().collect()));
    table.color(&Bind::Var(name.into()), &theme).unwrap()
}

fn dressed(doc: &Document, look: &Look) -> Document {
    let mut draft = Draft::new(doc);
    look.dress(&mut draft, None, false).unwrap();
    draft.review();
    assert_eq!(draft.warnings(), &[] as &[String], "{}", look.name);
    draft.finish().0
}

#[test]
fn every_look_gives_a_design_the_same_variables() {
    let names = |doc: &Document| -> Vec<String> {
        doc.vars().iter().map(|var| var.name.to_string()).collect()
    };
    let first = names(&dressed(&blank(), &Look::all()[0]));
    assert_eq!(first.len(), 32);
    for look in Look::all() {
        let doc = dressed(&blank(), look);
        assert_eq!(names(&doc), first, "{}", look.name);
        assert!(doc.vars().iter().all(|var| var.about.is_some()));
        for var in doc.vars() {
            let wanted = match var.name.split('-').next() {
                Some("font") => "text",
                Some("weight" | "radius" | "border") => "number",
                _ => "color",
            };
            assert_eq!(var.value.type_name(), wanted, "{} {}", look.name, var.name);
        }
        let [light, dark] = look.tones(None);
        assert_eq!(color(&doc, "ground", Some("light")), light.ground);
        assert_eq!(color(&doc, "ground", Some("dark")), dark.ground);
        assert_eq!(color(&doc, "accent", Some("dark")), dark.accent);
        // Without a word about it, it is the way it is at home in.
        let usual = if look.is_dark_first { dark } else { light };
        assert_eq!(color(&doc, "ink", None), usual.ink, "{}", look.name);
        assert_eq!(doc.axes()[0].values[0].as_ref(), look.modes()[0]);
    }
}

#[test]
fn an_axis_that_is_there_is_used() {
    let look = Look::named("nightshift").unwrap();
    let [light, dark] = look.tones(None);
    let of = |axes: Json| {
        let mut draft = Draft::new(&blank());
        draft.set_axes(&map(&axes)).unwrap();
        draft.finish().0
    };
    // Whatever it is called, and however it writes them.
    let doc = dressed(&of(json!({"mode of day": ["Light", "Dark"]})), look);
    assert_eq!(doc.axes().len(), 1);
    assert_eq!(color(&doc, "ground", None), light.ground, "as it was");
    assert_eq!(color(&doc, "ground", Some("dark")), dark.ground);
    // A third value that comes first is the look's own.
    let doc = dressed(&of(json!({"mode": ["auto", "light", "dark"]})), look);
    assert_eq!(color(&doc, "ground", None), dark.ground);
    assert_eq!(color(&doc, "ground", Some("light")), light.ground);
    // An axis about something else stays as it is.
    let doc = dressed(&of(json!({"mode": ["walk", "drive"]})), look);
    let names: Vec<&str> = doc.axes().iter().map(|axis| axis.name.as_ref()).collect();
    assert_eq!(names, ["mode", "mode-2"]);
}

#[test]
fn what_is_there_is_only_changed_when_asked() {
    let ledger = Look::named("ledger").unwrap();
    let velvet = Look::named("velvet").unwrap();
    let doc = dressed(&blank(), ledger);
    // The same again changes nothing.
    assert_eq!(dressed(&doc, ledger), doc);
    let mut draft = Draft::new(&doc);
    let error = velvet.dress(&mut draft, None, false).unwrap_err();
    assert_eq!(error.why, Why::Taken);
    assert!(
        error
            .what
            .contains("ground, surface, sunken, line, ink and ")
    );
    assert_eq!(draft.finish().0, doc, "nothing was changed");
    let mut draft = Draft::new(&doc);
    let names = velvet.dress(&mut draft, None, true).unwrap();
    assert!(names.contains(&"accent") && names.contains(&"radius-m"));
    let doc = draft.finish().0;
    // The axis keeps its order, because others may count on it.
    let [light, _] = velvet.tones(None);
    assert_eq!(color(&doc, "accent", None), light.accent);
    // Something of one's own that isn't in the way.
    let mut draft = Draft::new(&blank());
    draft.set_vars(&map(&json!({"rust": "#A8330F"}))).unwrap();
    ledger.dress(&mut draft, None, false).unwrap();
    assert!(draft.doc().var("rust").is_some());
}

proptest! {
    #![proptest_config(config(400))]

    #[test]
    fn whatever_the_accent_is_it_can_be_read(
        at in 0..Look::all().len(),
        (r, g, b) in any::<(u8, u8, u8)>(),
    ) {
        let look = &Look::all()[at];
        for tone in look.tones(Some(Color::rgb(r, g, b))) {
            prop_assert_eq!(tone.unreadable(), Vec::<String>::new());
        }
    }
}
