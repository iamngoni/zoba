//
//  Zoba
//  element_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for how the parts of a page are written.

use proptest::prelude::*;

use super::*;

fn written(element: &Element) -> String {
    let mut out = String::new();
    element.write(&mut out, 0);
    out
}

fn words(tag: &'static str, words: &str) -> Element {
    let mut element = Element::new(tag, "words");
    element.is_line = true;
    element.inside.push(Inside::Words(words.to_owned()));
    element
}

#[test]
fn everything_stands_on_a_line_of_its_own() {
    let mut icon = Element::new("svg", "icon");
    icon.put("viewBox", "0 0 24 24");
    let drawing = "<path d=\"M5 12h14\"/>\n<path d=\"M12 5v14\"/>";
    icon.inside.push(Inside::Drawing(drawing.to_owned()));
    let mut photo = Element::new("img", "photo");
    photo.put("src", "assets/a.png");
    photo.put("alt", "");
    let mut card = Element::new("div", "card");
    card.class = "card".to_owned();
    card.put("data-mode", "dark");
    card.put("hidden", "");
    for inside in [icon, photo, Element::new("div", "gap"), words("p", "Rent")] {
        card.inside.push(Inside::Element(inside));
    }
    assert_eq!(
        written(&card),
        "\
<div class=\"card\" data-mode=\"dark\" hidden>
  <svg viewBox=\"0 0 24 24\">
    <path d=\"M5 12h14\"/>
    <path d=\"M12 5v14\"/>
  </svg>
  <img src=\"assets/a.png\" alt=\"\">
  <div></div>
  <p>Rent</p>
</div>"
    );
}

#[test]
fn no_space_gets_between_words() {
    let mut line = words("p", "Pay ");
    line.inside.push(Inside::Element(words("b", "$450")));
    line.inside.push(Inside::Break);
    line.inside.push(Inside::Words("by Friday".to_owned()));
    assert_eq!(written(&line), "<p>Pay <b>$450</b><br>by Friday</p>");
}

#[test]
fn nothing_in_words_is_taken_for_the_page() {
    let mut link = words("a", "a <b> & \"c\"\u{a0}d");
    link.put("href", "/?a=1&b=\"2\"");
    assert_eq!(
        written(&link),
        "<a href=\"/?a=1&amp;b=&quot;2&quot;\">a &lt;b&gt; &amp; &quot;c&quot;&nbsp;d</a>"
    );
    // Tools look for these classes in the file as it is.
    link.class = "[&]:bg-clip-text a&b".to_owned();
    assert!(written(&link).contains("class=\"[&]:bg-clip-text a&amp;b\""));
}

#[test]
fn everybody_is_visited_parents_first() {
    let mut root = Element::new("div", "a");
    let mut inside = Element::new("div", "b");
    inside.inside.push(Inside::Element(Element::new("p", "c")));
    root.inside.push(Inside::Element(inside));
    root.inside.push(Inside::Words("d".to_owned()));
    root.inside.push(Inside::Element(Element::new("p", "e")));
    root.change(&mut |element| element.name.push('!'));
    let mut names = Vec::new();
    root.walk(&mut |element| names.push(&*element.name));
    assert_eq!(names, ["a!", "b!", "c!", "e!"]);
}

proptest! {
    #![proptest_config(zoba_file::testing::config(256))]

    /// Whatever somebody wrote is what a browser reads.
    #[test]
    fn words_survive(words in "[a-z<>&\"' \u{a0};/=]{0,24}") {
        let out = escaped(&words);
        prop_assert!(!out.contains(['<', '>', '"', '\u{a0}']), "{out:?}");
        let read = out
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&nbsp;", "\u{a0}")
            .replace("&amp;", "&");
        prop_assert_eq!(read, words);
    }
}
