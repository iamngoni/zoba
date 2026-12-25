//
//  Zoba
//  text_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for words and how they are set.

use proptest::prelude::*;
use serde_json::{Value as Json, json};
use zoba_file::testing::config;

use super::*;
use crate::{
    Kind,
    testing::{Site, home, look_at, themed},
};

const LONG: &str = "Hello there you all of you people out there";

fn words(keys: &Json) -> Json {
    let mut own = json!({"type": "text", "name": "It", "text": "Hello"});
    for (key, value) in keys.as_object().unwrap() {
        own[key] = value.clone();
    }
    if keys.get("runs").is_some() {
        own.as_object_mut().unwrap().remove("text");
    }
    own
}

/// A page with these words in a column.
fn page(keys: &Json) -> Site {
    Site::of(&[column(&[words(keys)])])
}

fn column(layers: &[Json]) -> Json {
    home(&json!({"w": 300, "layout": "column"}), layers)
}

/// What the style sheet says about words, without what all of them say.
fn said(keys: &Json) -> String {
    let rule = page(keys).rule(".it");
    let rule = rule.replacen("font-size: 16px; ", "", 1);
    let rule = rule.replacen("line-height: 19px; ", "", 1);
    let rule = rule.trim_end_matches("color: #000000");
    rule.trim_end_matches("; ").to_owned()
}

/// The line with the words.
fn line(keys: &Json) -> String {
    page(keys).line("class=\"it\"").to_owned()
}

#[test]
fn words_say_how_they_look() {
    let looks = [
        (
            json!({}),
            "font-size: 16px; line-height: 19px; color: #000000",
        ),
        (
            json!({"size": 24, "weight": 700, "italic": true, "lineHeight": 1.5, "tracking": -0.5,
                "fill": "#17231F", "underline": true}),
            "font-size: 24px; font-weight: 700; font-style: italic; line-height: 1.5; \
             letter-spacing: -0.5px; text-decoration-line: underline; color: #17231F",
        ),
        // Zoba makes every line a whole number of units tall.
        (
            json!({"size": 12.5, "lineHeight": 1.4}),
            "font-size: 12.5px; line-height: 18px; color: #000000",
        ),
        (
            json!({"features": ["tnum", "zero", "ss01"]}),
            "font-size: 16px; font-variant-numeric: tabular-nums slashed-zero; \
             font-feature-settings: \"ss01\"; line-height: 19px; color: #000000",
        ),
        (
            json!({"axes": {"wght": 650, "opsz": 20}}),
            "font-size: 16px; font-weight: 650; font-variation-settings: \"opsz\" 20; \
             line-height: 19px; color: #000000",
        ),
        (
            json!({"underline": true, "strike": true}),
            "font-size: 16px; line-height: 19px; text-decoration-line: underline line-through; \
             color: #000000",
        ),
    ];
    for (keys, rule) in looks {
        assert_eq!(page(&keys).rule(".it"), rule);
    }
}

#[test]
fn words_follow_variables() {
    let vars = json!({"size": 16, "heavy": 600, "leading": 1.5, "loose": 1, "ink": "#17231F",
        "body": "Inter"});
    let keys = json!({"size": "$size", "weight": "$heavy", "lineHeight": "$leading",
        "tracking": "$loose", "fill": "$ink", "font": "$body"});
    let doc = themed(&json!({}), &vars, &[column(&[words(&keys)])]);
    let page = Site::new(&look_at(&doc), Kind::Html);
    assert_eq!(
        page.rule(".it"),
        "font-size: var(--size); font-weight: var(--heavy); line-height: var(--leading); \
         letter-spacing: var(--loose); color: var(--ink)"
    );
    assert!(page.rule("body").starts_with("font-family: var(--body)"));
    // A height that was rounded can't follow anything.
    let keys = json!({"size": 12.5, "lineHeight": "$leading"});
    let vars = json!({"leading": 1.4});
    let doc = themed(&json!({}), &vars, &[column(&[words(&keys)])]);
    let page = Site::new(&look_at(&doc), Kind::Html);
    assert_eq!(
        page.rule(".it"),
        "font-size: 12.5px; line-height: 18px; color: #000000"
    );
}

#[test]
fn some_words_only_say_what_differs() {
    let red = page(&json!({"runs": [
        {"text": "Pay "}, {"text": "$450", "weight": 700, "fill": "#FF0000"},
        {"text": " by Friday, please"}]}));
    assert_eq!(
        red.line("Pay"),
        "<p class=\"it\">Pay <span class=\"it-part\">$450</span> by Friday, please</p>"
    );
    assert_eq!(red.rule(".it-part"), "font-weight: 700; color: #FF0000");
    // What most letters say is said for all, so others have to take it back.
    let light = page(
        &json!({"weight": 700, "italic": true, "tracking": 2, "features": ["tnum", "ss01"],
        "axes": {"opsz": 20}, "runs": [
        {"text": "Everything heavy but "},
        {"text": "this", "weight": 400, "italic": false, "tracking": 0, "features": [], "axes": {}}]}),
    );
    assert_eq!(
        light.rule(".it-part"),
        "font-weight: 400; font-style: normal; font-variant-numeric: normal; \
         font-feature-settings: normal; font-variation-settings: \"opsz\" 14; letter-spacing: normal"
    );
    let under = page(&json!({"runs": [
        {"text": "Hello "}, {"text": "you there", "underline": true}]}));
    assert_eq!(under.rule(".it-part"), "text-decoration-line: underline");
    assert!(!under.rule(".it").contains("underline"));
}

#[test]
fn raised_letters_stand_above_their_line() {
    let price = page(&json!({"size": 40, "lineHeight": 1.2, "runs": [
        {"text": "$", "size": 20, "raise": 14}, {"text": "450"}]}));
    assert_eq!(
        price.rule(".it-part"),
        "font-size: 20px; vertical-align: 14px"
    );
    assert!(!price.rule(".it").contains("vertical-align"));
    // Of a whole block it would say nothing, so it is said of the letters
    // that are raised, even when most of them are.
    let most = page(&json!({"runs": [
        {"text": "x"}, {"text": "many of them", "raise": -3}, {"text": "y"}]}));
    assert_eq!(
        most.line("many"),
        "<p class=\"it\">x<span class=\"it-part\">many of them</span>y</p>"
    );
    assert_eq!(most.rule(".it-part"), "vertical-align: -3px");
    // Together they move in the room they have.
    let all = page(&json!({"raise": 3}));
    assert_eq!(
        all.line("Hello"),
        "<p class=\"it\"><span class=\"it-part\">Hello</span></p>"
    );
    assert_eq!(all.rule(".it-part"), "line-height: 0; vertical-align: 3px");
    assert_eq!(
        all.rule(".it"),
        "font-size: 16px; line-height: 19px; color: #000000"
    );
}

#[test]
fn links_lead_somewhere() {
    let whole = page(&json!({"text": "Terms", "link": "https://example.com/terms?a=1&b=2"}));
    let line = "<a class=\"it\" href=\"https://example.com/terms?a=1&amp;b=2\">Terms</a>";
    assert_eq!(whole.line("Terms"), line);
    let some = page(&json!({"runs": [{"text": "Read "},
        {"text": "the terms", "link": "/terms", "underline": true}, {"text": " first"}]}));
    assert_eq!(
        some.line("Read"),
        "<p class=\"it\">Read <a class=\"it-link\" href=\"/terms\">the terms</a> first</p>"
    );
    let two = page(&json!({"runs": [{"text": "Terms", "link": "/a"},
        {"text": "More", "link": "/b", "weight": 700}]}));
    assert_eq!(
        two.line("Terms"),
        "<p class=\"it\"><a href=\"/a\">Terms</a><a class=\"it-link\" href=\"/b\">More</a></p>"
    );
    let bad = page(&json!({"text": "Terms", "link": "javascript:alert(1)"}));
    assert_eq!(bad.line("Terms"), "<p class=\"it\">Terms</p>");
}

#[test]
fn what_is_pressed_has_no_links_in_it() {
    let keys = json!({"runs": [{"text": "Read "}, {"text": "more", "link": "/more"}]});
    let button = json!({"type": "frame", "name": "Read button", "layout": "row",
        "children": [words(&keys)]});
    let page = Site::of(&[column(&[button])]);
    assert_eq!(page.line("Read"), "<span class=\"it\">Read more</span>");
    let whole = words(&json!({"text": "Read", "link": "/more"}));
    let button =
        json!({"type": "frame", "name": "Read button", "layout": "row", "children": [whole]});
    let page = Site::of(&[column(&[button])]);
    assert_eq!(page.line("Read<"), "<span class=\"it\">Read</span>");
}

#[test]
fn an_address_is_safe() {
    let safe = [
        "https://example.com",
        "HTTP://example.com",
        "mailto:you@example.com",
        "tel:+263771234567",
        "/terms",
        "terms.html",
        "#top",
        "?page=2",
        "//example.com/a:b",
        "a/b:c",
    ];
    for link in safe {
        assert_eq!(address(link), Some(link));
        assert_eq!(address(&format!(" {link}\n")), Some(link));
    }
    let others = [
        "",
        "  ",
        "javascript:alert(1)",
        "JavaScript:alert(1)",
        "data:text/html,x",
        "file:///etc/hosts",
        "java\nscript:alert(1)",
        "java\tscript:alert(1)",
        "\u{1}javascript:alert(1)",
        "vbscript:x",
        ":x",
    ];
    for link in others {
        assert_eq!(address(link), None, "{link:?}");
    }
}

#[test]
fn letters_that_mean_something_to_a_page_are_only_letters() {
    let page = page(&json!({"text": "<b>\"Bold\" & more</b>"}));
    let line = "<p class=\"it\">&lt;b&gt;&quot;Bold&quot; &amp; more&lt;/b&gt;</p>";
    assert_eq!(page.line("Bold"), line);
}

#[test]
fn lines_end_where_they_do() {
    let ends = [
        ("One\nTwo\n\nFour", "One<br>Two<br><br>Four"),
        // Browsers make nothing of a last line without anything in it.
        ("One\n", "One<br><br>"),
        ("", "<br>"),
        ("One\u{2028}Two", "One<br>Two"),
    ];
    for (text, inside) in ends {
        assert_eq!(
            line(&json!({"text": text})),
            format!("<p class=\"it\">{inside}</p>")
        );
    }
}

#[test]
fn spaces_stay() {
    assert_eq!(said(&json!({"text": "a  b"})), "white-space: pre-wrap");
    assert_eq!(said(&json!({"text": " x"})), "white-space: pre-wrap");
    assert_eq!(said(&json!({"text": "Total: "})), "white-space: pre-wrap");
    // They hang over the side of a box that has a width.
    assert_eq!(said(&json!({"text": "Total: ", "w": 100})), "width: 100px");
    let tight = said(&json!({"text": "a  b", "w": 28}));
    assert_eq!(tight, "width: 28px; white-space: pre");
    let is_kept = |text: &str| has_spaces(text, false);
    assert!(is_kept("a\tb") && is_kept("One\n Two") && !is_kept("One \nTwo"));
    assert!(!is_kept("a\u{a0}\u{a0}b") && !is_kept("a b c"));
    assert!(has_spaces("One \nTwo", true));
}

#[test]
fn words_stand_where_they_are_told() {
    let places = [
        (
            json!({"w": "fill", "textAlign": "center"}),
            "text-align: center",
        ),
        (
            json!({"w": 100, "textAlign": "right"}),
            "width: 100px; text-align: right",
        ),
        // One line that is as wide as its letters has no other place.
        (json!({"textAlign": "center"}), ""),
        (
            json!({"text": "Hello\nyou", "textAlign": "center"}),
            "text-align: center",
        ),
        (
            json!({"text": "x ", "textAlign": "right"}),
            "text-align: right; white-space: pre-wrap",
        ),
        (
            json!({"w": 100, "h": 60, "vAlign": "middle"}),
            "align-content: center; width: 100px; height: 60px",
        ),
        (
            json!({"w": 100, "h": 60, "vAlign": "bottom"}),
            "align-content: end; width: 100px; height: 60px",
        ),
        (json!({"vAlign": "bottom"}), ""),
    ];
    for (keys, rule) in places {
        assert_eq!(said(&keys), rule, "{keys}");
    }
    let justified = json!({"text": LONG, "w": 100, "textAlign": "justify"});
    assert_eq!(said(&justified), "width: 100px; text-align: justify");
}

#[test]
fn only_as_many_lines_as_somebody_said() {
    assert_eq!(
        said(&json!({"text": LONG, "w": 100, "lines": 1})),
        "width: 100px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap"
    );
    assert_eq!(
        page(&json!({"text": LONG, "w": 100, "lines": 2})).rule(".it"),
        "display: -webkit-box; width: 100px; overflow: hidden; font-size: 16px; line-height: 19px; \
         -webkit-box-orient: vertical; -webkit-line-clamp: 2; color: #000000"
    );
}

#[test]
fn words_break_like_in_the_design() {
    // The letters of a browser may be a hair wider.
    let wide = page(&json!({"w": 100})).text;
    assert!(!wide.contains("nowrap"));
    let words = json!({"type": "text", "text": "Hello", "name": "It", "w": 38.7});
    assert_eq!(
        Site::of(&[column(&[words])]).rule(".it"),
        "width: 38.7px; font-size: 16px; line-height: 19px; white-space: nowrap; color: #000000"
    );
    let long = json!({"text": "Donaudampfschifffahrtsgesellschaft", "w": 100});
    assert_eq!(said(&long), "width: 100px; overflow-wrap: anywhere");
    assert_eq!(said(&json!({"text": LONG, "w": 100})), "width: 100px");
}

#[test]
fn some_words_are_read_from_the_right() {
    let arabic = json!({"text": "مرحبا", "w": "fill"});
    assert_eq!(line(&arabic), "<p class=\"it\" dir=\"rtl\">مرحبا</p>");
    assert!(page(&arabic).rule(".it").contains("text-align: left"));
    assert!(is_from_right("123 שלום") && !is_from_right("Hello שלום") && !is_from_right("123"));
}

#[test]
fn letters_are_written_the_way_they_are_shown() {
    assert_eq!(line(&json!({"case": "upper"})), "<p class=\"it\">HELLO</p>");
}

#[test]
fn letters_can_be_cut_out_of_a_fill() {
    let fade = json!({"paint": "linear", "from": [0, 0.5], "to": [1, 0.5],
        "stops": [["#FF0000", 0], ["#0000FF", 1]]});
    let half = json!({"paint": "solid", "color": "#0000FF", "opacity": 0.5});
    let shadow = json!({"effect": "shadow", "x": 0, "y": 1, "blur": 2, "color": "#00000040"});
    let cut = "color: transparent; background: linear-gradient(90deg, #FF0000, #0000FF); \
               background-clip: text";
    let looks = [
        (json!({"fill": fade}), cut.to_owned()),
        (
            json!({"fill": ["#FF0000", half]}),
            "color: transparent; background: linear-gradient(#0000FF80, #0000FF80), #FF0000; \
             background-clip: text"
                .to_owned(),
        ),
        (json!({"fill": []}), "color: transparent".to_owned()),
        // A shadow of its own would lie over what they are cut out of.
        (
            json!({"fill": fade, "effects": [shadow]}),
            format!("{cut}; filter: drop-shadow(0 1px 1px #00000040)"),
        ),
    ];
    for (keys, rule) in looks {
        assert_eq!(said(&keys), rule);
    }
}

#[test]
fn letters_have_edges_and_shadows() {
    let edge = |align: &str| json!({"stroke": {"paint": "#FF0000", "width": 1, "align": align}});
    let middle = "color: #000000; -webkit-text-stroke: 1px #FF0000";
    assert_eq!(said(&edge("center")), middle);
    let outside = "color: #000000; -webkit-text-stroke: 2px #FF0000; paint-order: stroke fill";
    assert_eq!(said(&edge("outside")), outside);
    // Browsers have nothing for the inside, so that is a drawing.
    let inside = page(&edge("inside"));
    assert!(
        inside
            .line("<svg")
            .contains("viewBox=\"0 0 39 19\" fill=\"none\" role=\"img\" aria-label=\"Hello\"")
    );
    assert_eq!(
        inside.rule(".it"),
        "width: 39px; height: 19px; overflow: visible"
    );
    // The last one is on top.
    let shadow =
        |y: u8, color: &str| json!({"effect": "shadow", "x": 0, "y": y, "blur": 2, "color": color});
    let both = json!({"effects": [shadow(1, "#00000040"), shadow(3, "#FF0000")]});
    let said = said(&both);
    assert_eq!(
        said,
        "color: #000000; text-shadow: 0 3px 2px #FF0000, 0 1px 2px #00000040"
    );
}

#[test]
fn only_words_that_browsers_can_set_are_words() {
    let shadow = |keys: Json| {
        let mut own = json!({"effect": "shadow", "x": 0, "y": 1, "blur": 2, "color": "#00000040"});
        for (key, value) in keys.as_object().unwrap() {
            own[key] = value.clone();
        }
        json!({"effects": [own]})
    };
    let is_drawn = |keys: &Json| page(keys).text.contains("<svg");
    let line = json!({"paint": "#FF0000", "width": 1, "align": "center"});
    assert!(!is_drawn(&shadow(json!({}))));
    assert!(is_drawn(&shadow(json!({"inner": true}))));
    assert!(is_drawn(&json!({"stroke": [line, line]})));
    assert!(is_drawn(
        &json!({"stroke": {"paint": "#FF0000", "width": 1, "align": "center", "dash": [2, 2]}})
    ));
    assert!(is_drawn(
        &json!({"fill": {"paint": "solid", "color": "#FF0000", "blend": "multiply"}})
    ));
}

#[test]
fn headings_are_known_by_their_name() {
    let named = |name: &str| words(&json!({"name": name, "text": name}));
    let names = ["Heading 1", "Page title", "Card heading", "H4", "Rent"];
    let page = Site::of(&[column(&names.map(named))]);
    let tags = names.map(|name| {
        let line = page.line(&format!(">{name}<"));
        line[1..].split(' ').next().unwrap()
    });
    assert_eq!(tags, ["h1", "h1", "h2", "h4", "p"]);
}

#[test]
fn words_can_be_all_there_is() {
    let page = Site::of(&[words(&json!({"w": 100}))]);
    assert_eq!(
        page.rule(".it"),
        "width: 100px; margin: 0 auto; font-size: 16px; line-height: 19px; color: #000000"
    );
    let link = Site::of(&[words(&json!({"link": "/terms"}))]);
    assert!(
        link.rule(".it")
            .starts_with("display: block; width: max-content; margin: 0 auto; ")
    );
}

#[test]
fn a_line_is_as_tall_as_its_letters() {
    // Arabic letters come from another font, which makes the line taller.
    let page = page(&json!({"text": "مرحبا"}));
    let rule = page.rule(".it");
    let height = rule
        .split_once("line-height: ")
        .unwrap()
        .1
        .split_once("px")
        .unwrap()
        .0;
    let height: f64 = height.parse().unwrap();
    // How much taller depends on the fonts that are there.
    let least = if cfg!(target_os = "macos") {
        20.0
    } else {
        19.0
    };
    assert!(height >= least, "{rule}");
}

#[test]
fn most_letters_decide() {
    let style = |size: f32| TextStyle {
        size,
        ..TextStyle::default()
    };
    let run = |text: &str, size: f32| zoba_doc::TextRun {
        text: text.into(),
        style: style(size).into(),
    };
    let words = |runs: Vec<zoba_doc::TextRun>| Words {
        runs,
        ..Words::plain("".into(), style(1.0))
    };
    let of = |runs| main_run(&words(runs));
    assert_eq!(of(vec![run("ab", 1.0), run("cde", 2.0)]), 1);
    assert_eq!(of(vec![run("ab", 1.0), run("cde", 2.0), run("fg", 1.0)]), 0);
    // The first of several with as many.
    assert_eq!(of(vec![run("ab", 1.0), run("cd", 2.0)]), 0);
    assert_eq!(of(vec![run("", 1.0)]), 0);
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn no_letter_is_lost(text in "[a-z \n\u{2028}]{0,24}") {
        let mut back = String::new();
        for piece in pieces(&text) {
            match piece {
                Inside::Break => back.push('\n'),
                Inside::Words(words) => {
                    prop_assert!(!words.is_empty());
                    back.push_str(&words);
                }
                _ => prop_assert!(false, "only words and ends of lines"),
            }
        }
        prop_assert_eq!(back, text.replace('\u{2028}', "\n"));
    }

    /// Whatever somebody typed, what is left of it never runs anything.
    #[test]
    fn no_address_runs_anything(
        before in "[ \t\n\u{1}]{0,3}",
        scheme in "[a-zA-Z]{1,12}",
        rest in ".{0,12}",
    ) {
        let link = format!("{before}{scheme}:{rest}");
        if let Some(own) = address(&link) {
            let own = own.to_ascii_lowercase();
            let is_known = ["http:", "https:", "mailto:", "tel:"].iter().any(|start| own.starts_with(start));
            prop_assert!(is_known, "{own:?} is not an address");
            prop_assert!(!own.contains(char::is_control));
        }
    }
}
