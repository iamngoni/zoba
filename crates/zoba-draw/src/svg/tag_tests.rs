//
//  Zoba
//  tag_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the elements of an SVG.

#![allow(clippy::unwrap_used, reason = "tests may be blunt")]

use proptest::prelude::*;

use super::*;

fn written(tag: &Tag) -> String {
    let mut out = String::new();
    tag.write(&mut out, 0);
    out
}

#[test]
fn elements_are_written_in_each_other() {
    let tag = Tag::new("g").with("id", "a \"b\" <c> & d\ne").holding(vec![
        Tag::new("rect").at("width", 1.5),
        Tag::new("text").saying("1 < 2 & \"3\"\u{0}"),
        Tag::new("text").holding(vec![
            Tag::new("tspan").saying("One "),
            Tag::new("a").holding(vec![Tag::new("tspan").saying("two")]),
        ]),
    ]);
    assert_eq!(
        written(&tag),
        "<g id=\"a &quot;b&quot; &lt;c&gt; &amp; d&#10;e\">\n\
         \u{20} <rect width=\"1.5\"/>\n\
         \u{20} <text>1 &lt; 2 &amp; \"3\"</text>\n\
         \u{20} <text><tspan>One </tspan><a>\n  <tspan>two</tspan>\n</a></text>\n\
         </g>\n"
    );
}

#[test]
fn what_is_said_twice_is_said_once() {
    let mut tag = Tag::new("rect").with("fill", "#000").with("x", "1");
    tag.put("fill", "#FFF");
    tag.put_first("id", "a");
    tag.put_first("id", "b");
    assert_eq!(written(&tag), "<rect id=\"b\" fill=\"#FFF\" x=\"1\"/>\n");
    let tag = Tag::new("rect")
        .unless(1.0, "opacity", 0.999_999)
        .unless(1.0, "fill-opacity", 0.5);
    assert_eq!(written(&tag), "<rect fill-opacity=\"0.5\"/>\n");
}

#[test]
fn numbers_are_short() {
    for (value, said) in [
        (0.0, "0"),
        (-0.0, "0"),
        (-0.000_1, "0"),
        (12.0, "12"),
        (1.0 / 3.0, "0.333"),
        (-7.25, "-7.25"),
        (123_456.0, "123456"),
        (f32::NAN, "0"),
        (f32::INFINITY, "0"),
    ] {
        assert_eq!(number(value), said);
    }
    assert_eq!(factor(1.0 / 3.0), "0.333333");
}

#[test]
fn a_move_is_said_as_one() {
    assert_eq!(matrix(&Matrix::translate((1.0, 2.5))), "translate(1 2.5)");
    let mut turned = Matrix::translate((3.0, 4.0));
    turned.pre_rotate(90.0, None).pre_scale((2.0, 1.0), None);
    assert_eq!(matrix(&turned), "matrix(0 2 -1 0 3 4)");
}

#[test]
fn definitions_that_are_the_same_are_written_once() {
    let mut defs = Defs::new("use00001/part0001");
    let clip = |w: f32| Tag::new("clipPath").holding(vec![Tag::new("rect").at("width", w)]);
    assert_eq!(defs.add("clip", clip(1.0)), "clip1-use00001-part0001");
    assert_eq!(defs.add("clip", clip(2.0)), "clip2-use00001-part0001");
    assert_eq!(defs.add("clip", clip(1.0)), "clip1-use00001-part0001");
    assert_eq!(defs.add("fill", clip(3.0)), "fill1-use00001-part0001");
    assert!(!defs.has("hero"));
    let id = defs.keyed("picture", "hero", || Tag::new("image"));
    assert!(defs.has("hero"));
    assert_eq!(defs.keyed("picture", "hero", || unreachable!()), id);
    assert_eq!(defs.tags.len(), 4);
    assert_eq!(defs.tags[3].get("id"), Some(&*id));
    assert_eq!(url(&id), "url(#picture1-use00001-part0001)");
}

#[test]
fn layers_get_ids_that_can_be_written() {
    let mut defs = Defs::new("home");
    for (name, id) in [
        ("Card title", "card-title"),
        ("card  TITLE", "card-title-2"),
        ("Card title 2", "card-title-2-2"),
        ("2024", "layer-2024"),
        ("Größe / Maß", "größe-maß"),
        ("---", "layer"),
        ("\u{1F600}", "layer-2"),
    ] {
        assert_eq!(defs.name(name), id, "{name}");
    }
}

proptest! {
    #![proptest_config(zoba_file::testing::config(256))]

    /// Whatever a layer is called and says, the file can be read, and says it
    /// too.
    #[test]
    fn anything_can_be_written(name in ".{0,40}", words in ".{1,40}") {
        let mut defs = Defs::new(&name);
        let tag = Tag::new("svg")
            .with("xmlns", "http://www.w3.org/2000/svg")
            .with("id", defs.name(&name))
            .with("aria-label", name.clone())
            .saying(&words);
        let tag = written(&tag);
        let read = resvg::usvg::roxmltree::Document::parse(&tag);
        let read = read.map_err(|error| TestCaseError::fail(format!("{error}: {tag}")))?;
        let root = read.root_element();
        let clean = |words: &str| -> String {
            let is_said = |letter: &char| !letter.is_control() && !matches!(letter, '\u{fffe}' | '\u{ffff}');
            words.chars().filter(|letter| is_said(letter) || matches!(letter, '\n' | '\t')).collect()
        };
        prop_assert_eq!(root.attribute("aria-label").map(|label| label.replace(' ', "\t")),
            Some(clean(&name).replace(' ', "\t")));
        prop_assert_eq!(root.text().unwrap_or_default(), clean(&words));
        let id = root.attribute("id").unwrap();
        prop_assert!(id.starts_with(char::is_alphabetic) && !id.contains(char::is_whitespace));
    }
}
