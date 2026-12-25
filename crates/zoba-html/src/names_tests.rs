//
//  Zoba
//  names_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the names of layers.

use super::*;
use crate::tree::{Kid, Text};

fn element(tag: &str, attributes: &[(&str, &str)], kids: Vec<Kid>) -> Element {
    let attributes = attributes.iter();
    Element {
        tag: tag.to_owned(),
        attributes: attributes
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
        kids,
        ..Element::default()
    }
}

fn words(text: &str) -> Kid {
    let written: Vec<u16> = text.encode_utf16().collect();
    Kid::Text(Text {
        shown: written.clone(),
        written,
        ..Text::default()
    })
}

#[test]
fn names_are_spoken_as_people_would() {
    for (name, wanted) in [
        ("site-header__inner", "Site header inner"),
        ("PriceCard", "Price card"),
        ("Header_container__x7Gh2", "Header container"),
        ("css-1a2b3c", ""),
        ("sc-kYxDKI", ""),
        ("faqSection", "Faq section"),
        ("step-2", "Step"),
        ("API-keys", "API keys"),
    ] {
        assert_eq!(spoken(name), wanted, "{name}");
    }
    let long = short("A headline that goes on and on, until nobody wants to read it");
    assert_eq!(long, "A headline that goes on and on, until…");
}

#[test]
fn what_says_most_becomes_the_name() {
    let called = |own: &Element| name(own).words;
    let heading = element("h2", &[], vec![words("  Simple,\n honest prices ")]);
    let mut section = element(
        "section",
        &[("class", "py-24")],
        vec![Kid::Element(heading)],
    );
    assert_eq!(called(&section), "Simple, honest prices");
    section.attributes[0].1 = "section".to_owned();
    assert_eq!(called(&section), "Simple, honest prices");
    section.attributes[0].1 = "pricing".to_owned();
    assert_eq!(called(&section), "Pricing");
    section.extra.component = Some("PricingTable".to_owned());
    assert_eq!(called(&section), "Pricing table");
    for (tag, attributes, wanted) in [
        ("div", &[][..], ""),
        ("header", &[], "Header"),
        ("div", &[("role", "navigation")], "Navigation"),
        ("nav", &[("aria-label", "Main menu")], "Main menu"),
        ("div", &[("class", "flex items-center gap-4 px-6")], ""),
        ("div", &[("class", "hero dark:bg-black")], "Hero"),
        ("div", &[("data-slot", "card-header")], "Card header"),
        ("price-card", &[], "Price card"),
        (
            "img",
            &[("alt", "Tariro in the kitchen")],
            "Tariro in the kitchen",
        ),
        (
            "input",
            &[("placeholder", "Your email")],
            "Your email field",
        ),
        ("input", &[("type", "submit")], "Button"),
        ("li", &[], "Item"),
        ("div", &[("id", "root")], "Root"),
    ] {
        assert_eq!(
            called(&element(tag, attributes, Vec::new())),
            wanted,
            "{tag}"
        );
    }
}

#[test]
fn the_headings_of_parts_dont_name_the_whole() {
    let card = |title: &str| {
        let heading = element("h3", &[], vec![words(title)]);
        Kid::Element(element("article", &[], vec![Kid::Element(heading)]))
    };
    let cards = vec![card("Lunch"), card("Dinner")];
    let mut all = element("section", &[], cards.clone());
    assert_eq!(name(&all).words, "Section");
    let Kid::Element(first) = &cards[0] else {
        panic!("a card");
    };
    assert_eq!(name(first).words, "Lunch");
    // One that weighs more than theirs is that of the whole.
    let title = element("h2", &[], vec![words("What we cook")]);
    all.kids.insert(0, Kid::Element(title));
    assert_eq!(name(&all).words, "What we cook");
}

#[test]
fn what_it_was_in_the_code_is_kept() {
    let mut own = element(
        "article",
        &[("id", "pro"), ("class", "card card--wide p-4")],
        Vec::new(),
    );
    assert_eq!(about(&own), "article#pro.card.card--wide");
    own.extra.component = Some("PriceCard".to_owned());
    assert_eq!(about(&own), "<PriceCard> article#pro.card.card--wide");
}

#[test]
fn tags_and_roles_say_what_something_is() {
    let called = |tag: &str, role: &str| {
        let attributes = [("role", role)];
        let some = if role.is_empty() {
            &[][..]
        } else {
            &attributes
        };
        name(&element(tag, some, Vec::new())).words
    };
    for (tag, wanted) in [
        ("main", "Main"),
        ("footer", "Footer"),
        ("aside", "Aside"),
        ("dialog", "Dialog"),
        ("search", "Search"),
        ("form", "Form"),
        ("figure", "Figure"),
        ("blockquote", "Quote"),
        ("menu", "List"),
        ("thead", "Head"),
        ("td", "Cell"),
        ("video", "Video"),
        ("iframe", "Embedded page"),
        ("hr", "Line"),
        ("textarea", "Field"),
        ("span", ""),
    ] {
        assert_eq!(called(tag, ""), wanted, "{tag}");
    }
    for (role, wanted) in [
        ("banner", "Header"),
        ("main", "Main"),
        ("contentinfo", "Footer"),
        ("complementary", "Aside"),
        ("alertdialog", "Dialog"),
        ("tablist", "Tabs"),
        ("toolbar", "Toolbar"),
        ("search", "Search"),
        ("status", "Notice"),
        ("button", "Button"),
        ("list", "List"),
        ("none", ""),
    ] {
        assert_eq!(called("div", role), wanted, "{role}");
    }
}

#[test]
fn fields_are_called_what_they_are_for() {
    let called = |attributes: &[(&str, &str)]| name(&element("input", attributes, vec![])).words;
    assert_eq!(called(&[("name", "firstName")]), "First name field");
    assert_eq!(
        called(&[("name", "firstName"), ("aria-label", "What to call you")]),
        "What to call you field"
    );
    assert_eq!(called(&[("name", "x7f3a9b2")]), "Field");
}
