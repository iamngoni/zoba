//
//  Zoba
//  css_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for variables as a style sheet.

use proptest::prelude::*;
use serde_json::{Value as Json, json};
use zoba_doc::Document;
use zoba_file::testing::config;

use super::*;
use crate::testing::themed;

const SYSTEM: Wishes = Wishes {
    follows_system: true,
    has_nested_themes: false,
};

fn sheet(doc: &Document, flavour: Flavour, wishes: Wishes) -> String {
    Sheet::new(Tokens::new(doc), flavour).write(None, wishes)
}

fn plain(axes: &Json, vars: &Json, layers: &[Json]) -> String {
    sheet(&themed(axes, vars, layers), Flavour::Plain, SYSTEM)
}

fn brand() -> Document {
    let vars = json!({
        "ink": {"light": "#17231F", "dark": "#E6EDEA", "about": "Words  on\npaper */"},
        "paper": {"light": "#FFFFFF", "dark": "#0E1512"},
        "brand": "#3A6FD0",
        "accent": "$brand",
        "text/soft": "$ink",
        "space/4": 16,
        "radius-card": 12,
        "leading": 1.5,
        "font-body": "Lora",
        "greeting": "Say \"hi\"",
        "is-round": true,
    });
    let layer =
        json!({"type": "frame", "layout": "row", "gap": "$space/4", "radius": "$radius-card"});
    themed(&json!({"mode": ["light", "dark"]}), &vars, &[layer])
}

#[test]
fn a_style_sheet_has_every_theme() {
    assert_eq!(
        sheet(&brand(), Flavour::Plain, SYSTEM),
        "\
:root,
[data-mode=\"light\"] {
  --ink: #17231F; /* Words on paper * / */
  --paper: #FFFFFF;
  --brand: #3A6FD0;
  --accent: var(--brand);
  --text-soft: var(--ink);
  --space-4: 16px;
  --radius-card: 12px;
  --leading: 1.5;
  --font-body: \"Lora\", serif;
  --greeting: \"Say \\\"hi\\\"\";
  --is-round: 1;
}

[data-mode=\"dark\"] {
  --ink: #E6EDEA;
  --paper: #0E1512;
  --text-soft: var(--ink);
}

@media (prefers-color-scheme: dark) {
  :root:not([data-mode]) {
    --ink: #E6EDEA;
    --paper: #0E1512;
    --text-soft: var(--ink);
  }
}
"
    );
}

#[test]
fn tailwind_gets_names_it_makes_classes_from() {
    assert_eq!(
        sheet(&brand(), Flavour::Tailwind, SYSTEM),
        "\
@theme static {
  --color-ink: #17231F; /* Words on paper * / */
  --color-paper: #FFFFFF;
  --color-brand: #3A6FD0;
  --color-accent: var(--color-brand);
  --color-text-soft: var(--color-ink);
  --spacing-space-4: 16px;
  --radius-card: 12px;
  --leading-leading: 1.5;
  --font-body: \"Lora\", serif;
  --greeting: \"Say \\\"hi\\\"\";
  --is-round: 1;
}

[data-mode=\"dark\"] {
  --color-ink: #E6EDEA;
  --color-paper: #0E1512;
  --color-text-soft: var(--color-ink);
}

@media (prefers-color-scheme: dark) {
  :root:not([data-mode]) {
    --color-ink: #E6EDEA;
    --color-paper: #0E1512;
    --color-text-soft: var(--color-ink);
  }
}
"
    );
    let nested = Wishes {
        has_nested_themes: true,
        ..Wishes::default()
    };
    let nested = sheet(&brand(), Flavour::Tailwind, nested);
    assert!(
        nested.contains("}\n\n[data-mode=\"light\"] {\n  --color-ink: #17231F;\n"),
        "{nested}"
    );
}

#[test]
fn a_number_has_the_unit_that_suits_what_uses_it() {
    let layers = [
        json!({"type": "frame", "layout": "row", "gap": "$both", "opacity": "$both", "padding": "$b",
                         "radius": "$c"}),
    ];
    let vars = json!({"both": 0.5, "a": 4, "b": "$a", "c": "$both", "zero": 0});
    assert_eq!(
        plain(&json!({}), &vars, &layers),
        "\
:root {
  --both: 0.5;
  --a: 4px;
  --b: var(--a);
  --c: calc(var(--both) * 1px);
  --zero: 0px;
}
"
    );
    // Tailwind has a name for each of them.
    let doc = themed(&json!({}), &vars, &layers);
    let sheet = Sheet::new(Tokens::new(&doc), Flavour::Tailwind);
    let written = sheet.write(None, Wishes::default());
    for line in [
        "  --both: 0.5;\n",
        "  --spacing-both: 0.5px;\n",
        "  --radius-both: 0.5px;\n",
        "  --radius-c: var(--radius-both);\n",
    ] {
        assert!(written.contains(line), "{written}");
    }
    let name = |own: Use| sheet.property(0, Some(own)).unwrap().name.as_str();
    assert_eq!(name(Use::Space), "spacing-both");
    assert_eq!(name(Use::Radius), "radius-both");
    assert_eq!(name(Use::Opacity), "both");
    // Nothing there suits it, so the first will do.
    assert_eq!(name(Use::Weight), "both");
}

#[test]
fn a_name_is_shortened_unless_that_says_something_else() {
    let vars = json!({
        "color/ink": "#000000", "color/ice": "#FFFFFF", "ice": "#EEEEEE", "colors/2": "#111111",
        "font-size-lg": 20, "font-family-ui": "Inter", "weight-bold": 700,
    });
    let doc = themed(&json!({}), &vars, &[]);
    let written = sheet(&doc, Flavour::Tailwind, Wishes::default());
    let names: Vec<&str> = written
        .lines()
        .filter_map(|line| line.trim().strip_prefix("--")?.split(':').next())
        .collect();
    assert_eq!(
        names,
        [
            "color-ink",
            "color-color-ice",
            "color-ice",
            "color-2",
            "text-lg",
            "font-ui",
            "font-weight-bold"
        ]
    );
}

#[test]
fn axes_can_be_said_together_or_apart() {
    let axes = json!({"mode": ["light", "dark"], "size": ["cosy", "tight"]});
    let vars = json!({
        "ink": {"light": "#111111", "dark": "#EEEEEE"},
        "gap": {"value": 16, "when": [
            {"size": "tight", "value": 8},
            {"size": "tight", "mode": "dark", "value": 6},
        ]},
        "odd": {"value": 1, "when": [{"size": "tight", "mode": "dark", "value": 2}]},
    });
    assert_eq!(
        plain(&axes, &vars, &[]),
        "\
:root {
  --ink: #111111;
  --gap: 16px;
  --odd: 1px;
}

[data-mode=\"light\"] {
  --ink: #111111;
}

[data-mode=\"dark\"] {
  --ink: #EEEEEE;
}

[data-size=\"cosy\"] {
  --gap: 16px;
}

[data-size=\"tight\"] {
  --gap: 8px;
}

[data-mode=\"dark\"][data-size=\"tight\"],
[data-mode=\"dark\"] [data-size=\"tight\"],
[data-size=\"tight\"] [data-mode=\"dark\"] {
  --gap: 6px;
  --odd: 2px;
}

@media (prefers-color-scheme: dark) {
  :root:not([data-mode]) {
    --ink: #EEEEEE;
  }
}
"
    );
}

#[test]
fn the_computer_only_has_a_say_when_an_axis_is_light_and_dark() {
    let scheme = |values: &[&str]| {
        let values: Vec<Name> = values.iter().map(|value| (*value).into()).collect();
        system(&values).map(|(scheme, value)| (scheme, value.to_string()))
    };
    assert_eq!(scheme(&["light", "dark"]), Some(("dark", "dark".into())));
    assert_eq!(
        scheme(&["Dark", "dim", "Light"]),
        Some(("light", "Light".into()))
    );
    assert_eq!(scheme(&["day", "night"]), Some(("dark", "night".into())));
    assert_eq!(scheme(&["day", "uv"]), None);
    assert_eq!(scheme(&["uv", "day"]), None);
    assert_eq!(scheme(&[]), None);
}

#[test]
fn only_what_is_used_is_written_with_what_it_follows() {
    let doc = brand();
    let sheet = Sheet::new(Tokens::new(&doc), Flavour::Plain);
    let used = sheet.with_followed(&BTreeSet::from([4, 5]));
    assert_eq!(used, BTreeSet::from([0, 4, 5]));
    let written = sheet.write(Some(&used), Wishes::default());
    assert_eq!(
        written,
        "\
:root,
[data-mode=\"light\"] {
  --ink: #17231F; /* Words on paper * / */
  --text-soft: var(--ink);
  --space-4: 16px;
}

[data-mode=\"dark\"] {
  --ink: #E6EDEA;
  --text-soft: var(--ink);
}
"
    );
}

proptest! {
    #![proptest_config(config(256))]

    /// Whatever words are put in quotes, nothing gets out of them.
    #[test]
    fn quotes_hold_everything(words in any::<String>()) {
        let quoted = quoted(&words);
        let inside = &quoted[1..quoted.len() - 1];
        let mut letters = inside.chars();
        while let Some(letter) = letters.next() {
            prop_assert!(letter != '"' && !letter.is_control(), "{}", quoted);
            if letter == '\\' {
                letters.next();
            }
        }
    }
}
