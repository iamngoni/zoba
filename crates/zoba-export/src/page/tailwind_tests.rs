//
//  Zoba
//  tailwind_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for styles as Tailwind's classes.

use proptest::prelude::*;
use serde_json::json;
use zoba_file::testing::config;

use super::*;
use crate::{
    Kind,
    testing::{Site, home, look_at, themed},
};

fn style(all: &[(&'static str, &str)]) -> Style {
    let mut style = Style::default();
    for (property, value) in all {
        style.put(property, *value);
    }
    style
}

/// The classes for a style, on a page that has variables with these names.
fn with(own: &[&str], all: &[(&'static str, &str)]) -> String {
    let own = own.iter().map(|name| (*name).to_owned()).collect();
    Dresser::new(own, None).classes(&style(all), "").join(" ")
}

fn said(all: &[(&'static str, &str)]) -> String {
    with(&[], all)
}

/// Checks a list of declarations of one kind.
fn each(property: &'static str, all: &[(&str, &str)]) {
    for (value, classes) in all {
        assert_eq!(said(&[(property, value)]), *classes, "{property}: {value}");
    }
}

#[test]
fn lengths_are_steps_when_they_can_be() {
    let widths = [
        ("16px", "w-4"),
        ("0", "w-0"),
        ("1px", "w-px"),
        ("2px", "w-0.5"),
        ("3px", "w-0.75"),
        ("19px", "w-4.75"),
        ("384px", "w-96"),
        // Nobody counts in hundreds of steps.
        ("385px", "w-[385px]"),
        ("402px", "w-[402px]"),
        ("12.5px", "w-[12.5px]"),
        ("100%", "w-full"),
        ("50%", "w-1/2"),
        ("33%", "w-[33%]"),
        ("max-content", "w-max"),
        ("calc(100% - 24px)", "w-[calc(100%_-_24px)]"),
        ("var(--spacing-card)", "w-card"),
        ("var(--width)", "w-[var(--width)]"),
        ("calc(var(--n) * 1px)", "w-[calc(var(--n)_*_1px)]"),
    ];
    each("width", &widths);
    each(
        "top",
        &[
            ("-8px", "-top-2"),
            ("-1px", "-top-px"),
            ("-0.5px", "top-[-0.5px]"),
            ("0", "top-0"),
        ],
    );
    each("max-width", &[("none", "max-w-none")]);
    each("inset", &[("0", "inset-0")]);
}

#[test]
fn space_takes_as_few_classes_as_it_can() {
    let paddings = [
        ("8px", "p-2"),
        ("8px 16px", "px-4 py-2"),
        ("8px 16px 0", "px-4 pt-2"),
        ("0 16px", "px-4"),
        ("1px 2px 3px 4px", "pl-1 pr-0.5 pt-px pb-0.75"),
        ("0 0 0 16px", "pl-4"),
        ("var(--spacing-pad) 0", "py-pad"),
    ];
    each("padding", &paddings);
    each(
        "margin",
        &[
            ("0 auto", "mx-auto"),
            ("0 -0.5px", "mx-[-0.5px]"),
            ("-8px 0 0", "-mt-2"),
        ],
    );
    each(
        "gap",
        &[
            ("8px", "gap-2"),
            ("8px 16px", "gap-y-2 gap-x-4"),
            ("var(--spacing-gap)", "gap-gap"),
        ],
    );
}

#[test]
fn layouts_have_words() {
    assert_eq!(
        said(&[
            ("display", "flex"),
            ("flex-direction", "column"),
            ("flex-wrap", "wrap"),
            ("align-items", "center"),
            ("justify-content", "space-between")
        ]),
        "flex flex-col flex-wrap justify-between items-center"
    );
    each("flex", &[("1", "flex-1"), ("1 1 24px", "flex-[1_1_24px]")]);
    let columns = [
        ("repeat(3, minmax(0, 1fr))", "grid-cols-3"),
        ("minmax(0, 1fr)", "grid-cols-1"),
        ("100px minmax(0, 1fr)", "grid-cols-[100px_minmax(0,1fr)]"),
        ("repeat(2, 100px)", "grid-cols-[repeat(2,100px)]"),
    ];
    each("grid-template-columns", &columns);
    each(
        "grid-template-rows",
        &[("repeat(2, minmax(0, 1fr))", "grid-rows-2")],
    );
    each(
        "grid-column",
        &[("span 2", "col-span-2"), ("1 / 3", "[grid-column:1_/_3]")],
    );
    each("grid-row", &[("span 2", "row-span-2")]);
    each("z-index", &[("1", "z-[1]")]);
}

#[test]
fn a_square_has_one_size() {
    assert_eq!(said(&[("width", "16px"), ("height", "16px")]), "size-4");
    assert_eq!(said(&[("width", "100%"), ("height", "100%")]), "size-full");
    assert_eq!(said(&[("width", "16px"), ("height", "20px")]), "w-4 h-5");
    assert_eq!(said(&[("height", "20px")]), "h-5");
}

#[test]
fn words_have_sizes_with_names() {
    // Tailwind's own sizes also say how tall lines are, unless something else
    // does.
    assert_eq!(
        said(&[("font-size", "14px"), ("line-height", "1.5")]),
        "text-sm leading-normal"
    );
    assert_eq!(said(&[("font-size", "14px")]), "text-[14px]");
    assert_eq!(
        said(&[("font-size", "15px"), ("line-height", "20px")]),
        "text-[15px] leading-5"
    );
    assert_eq!(said(&[("font-size", "var(--text-title)")]), "text-title");
    each(
        "line-height",
        &[
            ("1.4", "leading-[1.4]"),
            ("var(--leading-body)", "leading-body"),
            ("var(--lh)", "leading-[var(--lh)]"),
            ("1", "leading-none"),
        ],
    );
    each(
        "font-weight",
        &[
            ("600", "font-semibold"),
            ("650", "font-[650]"),
            ("400", "font-normal"),
            ("var(--font-weight-strong)", "font-strong"),
        ],
    );
    each(
        "letter-spacing",
        &[
            ("-0.5px", "tracking-[-0.5px]"),
            ("normal", "tracking-normal"),
            ("var(--tracking-wide)", "tracking-wide"),
        ],
    );
    each(
        "vertical-align",
        &[
            ("6px", "align-[6px]"),
            ("baseline", "align-baseline"),
            ("var(--spacing-lift)", "align-[var(--spacing-lift)]"),
        ],
    );
    each(
        "font-variant-numeric",
        &[
            ("tabular-nums", "tabular-nums"),
            (
                "tabular-nums slashed-zero",
                "[font-variant-numeric:tabular-nums_slashed-zero]",
            ),
        ],
    );
}

#[test]
fn lines_that_are_cut_off_have_one_class() {
    let one = [
        ("overflow", "hidden"),
        ("text-overflow", "ellipsis"),
        ("white-space", "nowrap"),
    ];
    assert_eq!(said(&one), "truncate");
    assert_eq!(said(&one[..1]), "overflow-hidden");
    let two = [
        ("display", "-webkit-box"),
        ("overflow", "hidden"),
        ("-webkit-box-orient", "vertical"),
        ("-webkit-line-clamp", "2"),
    ];
    assert_eq!(said(&two), "line-clamp-2");
}

#[test]
fn colours_are_short() {
    let colors = [
        ("#17231F", "text-[#17231F]"),
        ("#17231F80", "text-[#17231F80]"),
        ("#FFFFFF", "text-white"),
        ("#000000", "text-black"),
        ("transparent", "text-transparent"),
        ("var(--color-ink)", "text-ink"),
        (
            "color-mix(in srgb, var(--color-ink) 35%, transparent)",
            "text-ink/35",
        ),
        (
            "color-mix(in srgb, var(--color-ink) 12.5%, transparent)",
            "text-ink/[12.5%]",
        ),
    ];
    each("color", &colors);
    let backgrounds = [
        ("#17231F", "bg-[#17231F]"),
        ("var(--color-paper)", "bg-paper"),
        (
            "linear-gradient(90deg, #FF0000, var(--color-ink) 50%)",
            "bg-[linear-gradient(90deg,#FF0000,var(--color-ink)_50%)]",
        ),
        (
            "url(\"assets/my_photo.png\") 0 0 / cover",
            "[background:url('assets/my_photo.png')_0_0_/_cover]",
        ),
    ];
    each("background", &backgrounds);
}

#[test]
fn what_is_about_a_background_comes_after_it() {
    let photo = "url(\"assets/a.png\") 0 0 / cover, #FF0000";
    let all = [
        ("background", photo),
        ("background-blend-mode", "multiply"),
        ("background-clip", "text"),
    ];
    let written = "[background:url('assets/a.png')_0_0_/_cover,#FF0000]";
    assert_eq!(
        said(&all),
        format!("{written} [&]:bg-clip-text [&]:bg-blend-multiply")
    );
    let fade = [
        ("background", "linear-gradient(#FF0000, #0000FF)"),
        ("background-clip", "text"),
    ];
    assert_eq!(
        said(&fade),
        "bg-[linear-gradient(#FF0000,#0000FF)] bg-clip-text"
    );
    each(
        "background-blend-mode",
        &[(
            "multiply, normal",
            "[background-blend-mode:multiply,normal]",
        )],
    );
}

#[test]
fn borders_are_said_side_by_side() {
    let borders: [(&[(&'static str, &str)], &str); 8] = [
        (
            &[("border", "1px solid #111111")],
            "border border-[#111111]",
        ),
        (
            &[("border", "2px dashed var(--color-line)")],
            "border-2 border-dashed border-line",
        ),
        (
            &[("border", "1.5px solid #111111")],
            "border-[length:1.5px] border-[#111111]",
        ),
        (
            &[("border", "var(--w) solid #111111")],
            "border-[length:var(--w)] border-[#111111]",
        ),
        (
            &[("border", "0 solid #111111"), ("border-width", "0 0 5px")],
            "border-b-5 border-[#111111]",
        ),
        (
            &[
                ("border", "0 solid #111111"),
                ("border-width", "1px 2px 5px"),
            ],
            "border-t border-x-2 border-b-5 border-[#111111]",
        ),
        (
            &[
                ("border", "0 solid #111111"),
                ("border-width", "1px 2px 3px 4px"),
            ],
            "border-t border-r-2 border-b-3 border-l-4 border-[#111111]",
        ),
        (
            &[("border", "0 solid #111111"), ("border-width", "1px 0")],
            "border-y border-[#111111]",
        ),
    ];
    for (all, classes) in borders {
        assert_eq!(said(all), classes);
    }
    // None at all, and one that nobody knows how to split.
    each("border", &[("0", "border-0"), ("thick", "[border:thick]")]);
    let mixed = "1px solid color-mix(in lab, red, blue)";
    assert_eq!(
        said(&[("border", mixed)]),
        "border border-[color:color-mix(in_lab,red,blue)]"
    );
    let outlines = [
        ("5px solid #111111", "outline-5 outline-[#111111]"),
        ("2px solid var(--color-line)", "outline-2 outline-line"),
        ("2px dotted #111111", "[outline:2px_dotted_#111111]"),
    ];
    each("outline", &outlines);
    let offsets = [
        ("-5px", "-outline-offset-5"),
        ("2px", "outline-offset-2"),
        (
            "calc(var(--w) * -1)",
            "outline-offset-[length:calc(var(--w)_*_-1)]",
        ),
    ];
    each("outline-offset", &offsets);
}

#[test]
fn corners_take_as_few_classes_as_they_can() {
    let corners = [
        ("8px", "rounded-lg"),
        ("10px", "rounded-[10px]"),
        ("999px", "rounded-full"),
        ("50%", "rounded-full"),
        ("var(--radius-card)", "rounded-card"),
        ("8px 8px 0 0", "rounded-t-lg"),
        ("0 0 8px 8px", "rounded-b-lg"),
        ("8px 0 0 8px", "rounded-l-lg"),
        ("8px 4px 4px 8px", "rounded-l-lg rounded-r-sm"),
        (
            "8px 4px",
            "rounded-tl-lg rounded-tr-sm rounded-br-lg rounded-bl-sm",
        ),
        (
            "8px 4px 2px",
            "rounded-tl-lg rounded-tr-sm rounded-br-xs rounded-bl-sm",
        ),
        (
            "8px / 4px",
            "rounded-tl-lg rounded-tr-[/] rounded-br-sm rounded-bl-[/]",
        ),
        ("0", "rounded-none"),
    ];
    for (value, classes) in corners
        .into_iter()
        .filter(|(value, _)| !value.contains('/'))
    {
        assert_eq!(said(&[("border-radius", value)]), classes, "{value}");
    }
}

#[test]
fn a_ring_is_a_shadow_with_a_name() {
    let shadows = [
        ("inset 0 0 0 1px #111111", "inset-ring inset-ring-[#111111]"),
        ("0 0 0 2px var(--color-line)", "ring-2 ring-line"),
        ("0 0 0 1.5px #111111", "ring-[1.5px] ring-[#111111]"),
        ("0 1px 2px #00000040", "shadow-[0_1px_2px_#00000040]"),
        (
            "inset 0 0 0 1px #111111, 0 1px 2px #00000040, 0 8px 24px #00000020",
            "inset-ring inset-ring-[#111111] shadow-[0_1px_2px_#00000040,0_8px_24px_#00000020]",
        ),
        // One on the inside that is under another has to stay there.
        (
            "0 0 0 1px #111111, inset 0 1px 2px #00000040",
            "shadow-[0_0_0_1px_#111111,inset_0_1px_2px_#00000040]",
        ),
    ];
    each("box-shadow", &shadows);
    each(
        "text-shadow",
        &[("0 1px 2px #00000040", "text-shadow-[0_1px_2px_#00000040]")],
    );
}

#[test]
fn effects_and_turns_have_names() {
    each(
        "opacity",
        &[
            ("0.5", "opacity-50"),
            ("0.125", "opacity-[0.125]"),
            ("var(--o)", "opacity-[var(--o)]"),
        ],
    );
    each("mix-blend-mode", &[("multiply", "mix-blend-multiply")]);
    each(
        "filter",
        &[
            ("blur(8px)", "blur-sm"),
            ("blur(5px)", "blur-[5px]"),
            (
                "blur(8px) drop-shadow(0 1px 1px #000000)",
                "[filter:blur(8px)_drop-shadow(0_1px_1px_#000000)]",
            ),
            ("blur(var(--b))", "[filter:blur(var(--b))]"),
        ],
    );
    each(
        "backdrop-filter",
        &[
            ("blur(12px)", "backdrop-blur-md"),
            ("saturate(2)", "[backdrop-filter:saturate(2)]"),
        ],
    );
    each(
        "rotate",
        &[
            ("45deg", "rotate-45"),
            ("-10deg", "-rotate-10"),
            ("12.5deg", "rotate-[12.5deg]"),
        ],
    );
    each(
        "translate",
        &[
            ("-50%", "-translate-x-1/2"),
            ("0 -50%", "-translate-y-1/2"),
            ("-50% -50%", "-translate-1/2"),
        ],
    );
    each("scale", &[("-1 1", "-scale-x-100"), ("0.5", "[scale:0.5]")]);
    each(
        "clip-path",
        &[(
            "inset(10px 0 0 0 round 8px)",
            "[clip-path:inset(10px_0_0_0_round_8px)]",
        )],
    );
}

#[test]
fn a_name_the_page_has_itself_is_not_tailwinds() {
    // Here `rounded-lg` would be whatever the page says.
    let own = [
        "radius-lg",
        "text-sm",
        "font-weight-bold",
        "color-white",
        "leading-normal",
        "blur-sm",
    ];
    let all = [
        ("font-size", "14px"),
        ("font-weight", "700"),
        ("line-height", "1.5"),
        ("color", "#FFFFFF"),
        ("border-radius", "8px"),
        ("filter", "blur(8px)"),
    ];
    assert_eq!(
        with(&own, &all),
        "text-[14px] font-[700] leading-[1.5] text-[#FFFFFF] rounded-[8px] blur-[8px]"
    );
    assert_eq!(
        with(&[], &all),
        "text-sm font-bold leading-normal text-white rounded-lg blur-sm"
    );
}

#[test]
fn fonts_get_names() {
    let own = HashSet::from(["font-lato".to_owned()]);
    let mut dresser = Dresser::new(own, Some("\"Inter\", sans-serif"));
    let mut class = |font: &str| {
        dresser
            .classes(&style(&[("font-family", font)]), "")
            .join(" ")
    };
    assert_eq!(class("\"Inter\", sans-serif"), "font-sans");
    assert_eq!(class("\"Geist Mono\", monospace"), "font-geist-mono");
    assert_eq!(class("\"Geist Mono\", monospace"), "font-geist-mono");
    assert_eq!(class("\"Lato\", sans-serif"), "font-lato-2");
    assert_eq!(class("var(--font-body)"), "font-body");
    assert_eq!(
        dresser.fonts(),
        "@theme static {\n  --font-sans: \"Inter\", sans-serif;\n  \
         --font-geist-mono: \"Geist Mono\", monospace;\n  --font-lato-2: \"Lato\", sans-serif;\n}\n"
    );
    // A font that is a variable has a name already.
    assert_eq!(
        Dresser::new(HashSet::new(), Some("var(--font-body)")).fonts(),
        ""
    );
}

#[test]
fn sheets_are_said_before_and_after() {
    let fade = json!({"paint": "linear", "from": [0, 0.5], "to": [1, 0.5],
        "stops": [["#FF0000", 0], ["#0000FF", 1]]});
    let card = json!({"type": "rect", "name": "It", "w": 80, "h": 40,
        "stroke": [{"paint": fade, "width": 4}, {"paint": "#111111", "width": 1, "dash": [2, 2]}]});
    let page = Site::tailwind(&[home(&json!({}), &[card])]);
    let line = page.line("before:");
    assert!(
        line.contains(" before:absolute before:inset-0 before:p-1 before:bg-[linear-gradient("),
        "{line}"
    );
    assert!(
        line.contains(
            " after:absolute after:inset-0 after:border after:border-dashed after:border-[#111111]"
        ),
        "{line}"
    );
    assert!(line.contains(" before:pointer-events-none "), "{line}");
}

#[test]
fn classes_use_the_names_of_the_page() {
    let words =
        json!({"type": "text", "name": "It", "text": "Hi", "fill": "$ink", "size": "$title"});
    let card = home(
        &json!({"fill": "$paper", "padding": "$pad", "radius": "$radius-card"}),
        &[words],
    );
    let vars =
        json!({"ink": "#17231F", "paper": "#FFFFFF", "pad": 12, "radius-card": 16, "title": 24});
    let page = Site::new(
        &look_at(&themed(&json!({}), &vars, &[card])),
        Kind::Tailwind,
    );
    assert!(
        page.line("<main").contains(" bg-paper rounded-card"),
        "{}",
        page.line("<main")
    );
    assert_eq!(
        page.line(">Hi<"),
        "<p class=\"absolute top-0 left-0 text-title leading-7.25 text-ink\">Hi</p>"
    );
    assert_eq!(
        page.rule("@theme static"),
        "--color-ink: #17231F; --color-paper: #FFFFFF; --radius-card: 16px; --text-title: 24px"
    );
}

proptest! {
    #![proptest_config(config(256))]

    /// Whatever somebody writes, a class has no spaces in it, or it would be
    /// two.
    #[test]
    fn a_class_is_one_word(value in "[a-z0-9 _,.%#()\"-]{0,24}", at in 0..ANY.len()) {
        let own = ANY[at];
        let mut dresser = Dresser::new(HashSet::new(), None);
        for class in dresser.classes(&style(&[(own, &value)]), "") {
            prop_assert!(!class.is_empty());
            prop_assert!(!class.contains([' ', '"', '\n']), "{class:?} from {own}: {value:?}");
        }
    }

    #[test]
    fn steps_come_back_as_pixels(quarters in -384_i32..=384) {
        let pixels = f64::from(quarters);
        let class = length("w", &super::super::style::px(pixels));
        let (sign, steps) = match class.strip_prefix('-') {
            Some(rest) => (-1.0, rest),
            None => (1.0, &*class),
        };
        let back = match steps.strip_prefix("w-").unwrap() {
            "px" => 1.0,
            steps => steps.parse::<f64>().unwrap() * STEP,
        };
        prop_assert!((sign * back - pixels).abs() < 1e-9, "{class}");
    }
}

/// Properties whose values can be anything.
const ANY: [&str; 14] = [
    "width",
    "padding",
    "margin",
    "gap",
    "background",
    "color",
    "border-radius",
    "box-shadow",
    "font-size",
    "line-height",
    "letter-spacing",
    "clip-path",
    "font-variation-settings",
    "outline-offset",
];
