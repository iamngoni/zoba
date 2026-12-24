//
//  Zoba
//  page_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for how layers become elements, and for pages of any design.

use std::collections::{BTreeMap, BTreeSet};

use proptest::prelude::*;
use serde_json::{Value as Json, json};
use zoba_doc::{
    Document,
    testing::{design, edits, play},
};
use zoba_file::{
    Key,
    testing::{config, file},
};

use crate::{
    Kind,
    testing::{Site, home, look_at},
};

fn boxed(name: &str, keys: &Json) -> Json {
    let mut own = json!({"type": "rect", "name": name, "w": 40, "h": 40, "fill": "#FF0000"});
    for (key, value) in keys.as_object().unwrap() {
        own[key] = value.clone();
    }
    own
}

/// Which layers in a frame like this a browser has to lift by itself.
fn lifted(frame: &Json, layers: &[Json]) -> Vec<String> {
    let page = Site::of(&[home(frame, layers)]);
    let names = layers.iter().map(|layer| layer["name"].as_str().unwrap());
    let is_lifted = |name: &&str| {
        let rule = page.rule(&format!(".{}", name.to_lowercase()));
        rule.starts_with("position: relative; ")
    };
    names.filter(is_lifted).map(str::to_owned).collect()
}

#[test]
fn what_comes_later_stays_on_top() {
    let (faint, plain) = (json!({"opacity": 0.5}), json!({}));
    let row = |gap: i32| json!({"layout": "row", "gap": gap});
    let all = |first: &Json| [boxed("A", first), boxed("B", &plain), boxed("C", &plain)];
    // Browsers draw what is see-through over everything that isn't lifted. What
    // is lifted then lies over the next one too.
    assert_eq!(lifted(&row(-10), &all(&faint)), ["B", "C"]);
    assert_eq!(lifted(&row(4), &all(&faint)), [""; 0]);
    assert_eq!(lifted(&row(0), &all(&faint)), [""; 0]);
    assert_eq!(lifted(&row(-10), &all(&plain)), [""; 0]);
    // A shadow can reach further than its layer.
    let shadow = json!({"opacity": 0.5, "effects": [
        {"effect": "shadow", "x": 0, "y": 0, "blur": 30, "color": "#000000"}]});
    assert_eq!(lifted(&row(4), &all(&shadow)), ["B"]);
    // What has a place of its own is lifted anyway.
    assert_eq!(lifted(&json!({}), &all(&faint)), [""; 0]);
}

#[test]
fn what_holds_something_lifted_is_as_good_as_lifted() {
    let inside = boxed("Inside", &json!({"opacity": 0.5, "w": 60}));
    let card = json!({"type": "frame", "name": "A", "w": 40, "h": 40, "layout": "row",
        "children": [inside]});
    let row = json!({"layout": "row", "gap": 4});
    assert_eq!(lifted(&row, &[card, boxed("B", &json!({}))]), ["B"]);
}

#[test]
fn layers_lie_over_a_border_that_is_drawn_first() {
    let fade = json!({"paint": "linear", "from": [0, 0.5], "to": [1, 0.5],
        "stops": [["#FF0000", 0], ["#0000FF", 1]]});
    let frame = |padding: u8| json!({"layout": "row", "padding": padding, "stroke": {"paint": fade, "width": 4}});
    let all = [boxed("A", &json!({"w": "fill"}))];
    assert_eq!(lifted(&frame(0), &all), ["A"]);
    assert_eq!(lifted(&frame(4), &all), [""; 0]);
}

/// A component "Button" with a label in it.
fn button(keys: &Json) -> Json {
    let label = json!({"id": "label001", "type": "text", "text": "Add", "fill": "#FFFFFF"});
    let mut own = json!({"id": "button01", "type": "frame", "name": "Button", "component": true,
        "x": 0, "y": 300, "layout": "row", "padding": [8, 12], "fill": "#17231F", "children": [label]});
    for (key, value) in keys.as_object().unwrap() {
        own[key] = value.clone();
    }
    own
}

fn uses(component: Json, all: &[Json]) -> Site {
    let screen = home(&json!({"h": 400, "layout": "column", "gap": 8}), all);
    Site::nth(&look_at(&design(&[component, screen])), Kind::Html, 1)
}

/// The classes of everything on a page, in order.
fn classes(page: &Site) -> Vec<&str> {
    let body = page.text.split_once("<body").unwrap().1;
    let starts = body.split(" class=\"").skip(1);
    starts.map(|rest| rest.split_once('"').unwrap().0).collect()
}

#[test]
fn uses_that_look_the_same_share_their_classes() {
    let pay = json!({"type": "use", "name": "Pay", "of": "button01", "override": {"label001": {"text": "Pay"}}});
    let page = uses(
        button(&json!({})),
        &[
            json!({"type": "use", "name": "Add a bill", "of": "button01"}),
            json!({"type": "use", "of": "button01"}),
            pay,
            json!({"type": "use", "name": "Red", "of": "button01", "fill": "#FF0000"}),
        ],
    );
    let (own, words) = ("button", "button-text");
    assert_eq!(
        classes(&page),
        [
            "home", own, words, own, words, own, words, "button-2", words
        ]
    );
    assert_eq!(page.line("Pay"), "<span class=\"button-text\">Pay</span>");
    assert_eq!(
        page.line("button-2"),
        "<button class=\"button-2\" type=\"button\">"
    );
}

#[test]
fn variants_are_called_after_their_set() {
    let called = |set: Json, first: Json| {
        let mut own = button(&json!({"variant": {"kind": "quiet"}, "x": 0, "y": 0}));
        own["name"] = first;
        let set = json!({"id": "buttons1", "type": "frame", "name": set, "y": 300,
            "variants": {"kind": ["quiet"]}, "children": [own]});
        let page = uses(
            set,
            &[json!({"type": "use", "name": "Add a bill", "of": "buttons1"})],
        );
        let tag = page
            .line("Add")
            .trim_start_matches('<')
            .split(' ')
            .next()
            .unwrap()
            .to_owned();
        (classes(&page)[1].to_owned(), tag)
    };
    let is = |class: &str, tag: &str| (class.to_owned(), tag.to_owned());
    assert_eq!(
        called(json!("Button"), json!("Quiet")),
        is("button-quiet", "span")
    );
    assert_eq!(
        called(json!("Button"), json!("Button/Quiet")),
        is("button-quiet", "span")
    );
    assert_eq!(called(json!("Button"), json!(null)), is("button", "span"));
    assert_eq!(called(json!(null), json!("Quiet")), is("quiet", "p"));
    assert_eq!(called(json!(null), json!(null)), is("add-a-bill", "p"));
}

#[test]
fn parts_of_a_page_are_known_by_their_name() {
    let names = [
        "Header",
        "Bottom navigation",
        "Sidebar",
        "Hero section",
        "Footer",
        "Card",
    ];
    let named =
        |name: &str| json!({"type": "frame", "name": name, "children": [boxed("A", &json!({}))]});
    let page = Site::of(&[home(&json!({}), &names.map(named))]);
    let tags = names.map(|name| {
        let class = format!(" class=\"{}\"", name.to_lowercase().replace(' ', "-"));
        page.line(&class)[1..].split(' ').next().unwrap()
    });
    assert_eq!(tags, ["header", "nav", "aside", "section", "footer", "div"]);
    // With nothing in it, it is only a box.
    let empty = Site::of(&[home(
        &json!({}),
        &[json!({"type": "frame", "name": "Header"})],
    )]);
    assert_eq!(empty.line("header"), "<div class=\"header\"></div>");
    // The outermost layer is what the page is about.
    assert!(page.text.contains("<main class=\"home\">"));
    let header = Site::of(&[
        json!({"type": "frame", "name": "Header", "children": [boxed("A", &json!({}))]}),
    ]);
    assert!(header.text.contains("  <header class=\"header\">"));
}

#[test]
fn a_button_says_what_it_does() {
    let icon = json!({"type": "icon", "icon": "chevron-left", "w": 16, "h": 16});
    let words = json!({"type": "text", "name": "Label", "text": "Save"});
    let line = |name: &str, inside: &Json| {
        let button = json!({"type": "frame", "name": name, "layout": "row", "children": [inside]});
        Site::of(&[home(&json!({}), &[button])])
            .line("<button")
            .to_owned()
    };
    let close = "<button class=\"close-button\" type=\"button\" aria-label=\"Close\">";
    assert_eq!(line("Close button", &icon), close);
    let back = "<button class=\"button\" type=\"button\" aria-label=\"Chevron left\">";
    assert_eq!(line("Button", &icon), back);
    assert_eq!(
        line("Button", &words),
        "<button class=\"button\" type=\"button\">"
    );
}

#[test]
fn words_in_a_button_start_where_they_do() {
    let button = |label: Json, keys: Json| {
        let mut words = json!({"type": "text", "text": "Save"});
        for (key, value) in label.as_object().unwrap() {
            words[key] = value.clone();
        }
        let mut own = json!({"type": "frame", "name": "Button", "layout": "row", "w": 150});
        for (key, value) in keys.as_object().unwrap() {
            own[key] = value.clone();
        }
        own["children"] = json!([words]);
        Site::of(&[home(&json!({}), &[own])])
            .rule(".button")
            .contains("text-align: left")
    };
    // Browsers put them in the middle, which nobody sees when they are as wide
    // as their letters.
    assert!(!button(json!({}), json!({})));
    assert!(!button(
        json!({"w": "fill", "textAlign": "center"}),
        json!({})
    ));
    assert!(button(json!({"w": "fill"}), json!({})));
    assert!(button(json!({"text": "Save\nthis"}), json!({})));
    assert!(button(json!({}), json!({"layout": "column"})));
}

#[test]
fn a_note_is_said_once() {
    let icon = |name: &str| json!({"type": "icon", "name": name, "icon": "no-such-icon"});
    let page = Site::of(&[home(&json!({}), &[icon("A"), icon("B")])]);
    assert_eq!(page.notes, ["There is no icon called `no-such-icon`"]);
}

#[test]
fn a_page_without_anything_is_still_a_page() {
    let note = json!({"type": "note", "text": "Ask first"});
    let page = Site::of(&[note]);
    let body = "<body>\n  <div class=\"screen\"></div>\n</body>";
    assert!(page.text.contains(body));
    assert_eq!(problems(&page, Kind::Html), [""; 0]);
}

/// One tag of a page.
struct Tag<'t> {
    name: &'t str,
    attributes: Vec<(&'t str, &'t str)>,
    is_end: bool,
    is_empty: bool,
}

/// Reads all tags of a page, the way a browser would find them.
fn tags(body: &str) -> Vec<Tag<'_>> {
    let mut out = Vec::new();
    for piece in body.split('<').skip(1) {
        let (inside, _) = piece.split_once('>').expect("a tag that ends");
        let is_end = inside.starts_with('/');
        let is_empty = inside.ends_with('/');
        let inside = inside.trim_matches('/');
        let (name, rest) = inside.split_once(' ').unwrap_or((inside, ""));
        let mut attributes = Vec::new();
        let mut parts = rest.split('"');
        while let (Some(name), Some(value)) = (parts.next(), parts.next()) {
            attributes.push((name.trim().trim_end_matches('='), value));
        }
        out.push(Tag {
            name,
            attributes,
            is_end,
            is_empty,
        });
    }
    out
}

/// What is wrong with how the elements of a page are in each other.
fn nesting(tags: &[Tag<'_>]) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut open = Vec::new();
    for tag in tags {
        if tag.is_end {
            let last = open.pop();
            if last != Some(tag.name) {
                wrong.push(format!("</{}> ends {last:?}", tag.name));
            }
        } else if !tag.is_empty && !["br", "img"].contains(&tag.name) {
            let is_inside = |names: &[&str]| open.iter().any(|own| names.contains(own));
            let is_plain = ["span", "a", "svg", "br", "img"].contains(&tag.name);
            if is_inside(&["p", "h1", "h2", "h3", "h4", "h5", "h6", "button", "span"])
                && !is_plain
                && !is_inside(&["svg"])
            {
                wrong.push(format!("<{}> can't be in {open:?}", tag.name));
            }
            if is_inside(&["a", "button"]) && ["a", "button"].contains(&tag.name) {
                wrong.push(format!("<{}> can't be pressed in {open:?}", tag.name));
            }
            open.push(tag.name);
        }
    }
    if !open.is_empty() {
        wrong.push(format!("{open:?} never end"));
    }
    wrong
}

/// Everything between a start and an end.
fn between<'t>(text: &'t str, start: &str, end: &[char]) -> BTreeSet<&'t str> {
    let found = text.split(start).skip(1);
    found.map(|rest| rest.split(end).next().unwrap()).collect()
}

/// What is wrong with a page, if anything.
fn problems(page: &Site, kind: Kind) -> Vec<String> {
    let (head, body) = page.text.split_once("<body").expect("a body");
    let (own, body) = body.split_once('>').unwrap();
    let body = body.strip_suffix("\n</body>\n</html>\n").expect("an end");
    let sheet = head.split_once("  <style").map_or("", |(_, sheet)| sheet);
    let all = tags(body);
    let mut wrong = nesting(&all);
    let mut says = |is_wrong: bool, words: String| {
        if is_wrong {
            wrong.push(words);
        }
    };
    let (mut classes, mut ids) = (BTreeSet::new(), BTreeMap::new());
    for tag in &all {
        for (name, value) in &tag.attributes {
            match *name {
                "class" if kind == Kind::Html => drop(classes.insert(*value)),
                "class" => says(
                    value.trim() != *value || value.is_empty(),
                    format!("classes {value:?}"),
                ),
                "id" => *ids.entry(*value).or_insert(0) += 1,
                _ => {}
            }
        }
        let names: BTreeSet<&str> = tag.attributes.iter().map(|(name, _)| *name).collect();
        says(
            names.len() < tag.attributes.len(),
            format!("<{}> says something twice", tag.name),
        );
    }
    for (id, count) in &ids {
        says(*count > 1, format!("{count} things are called {id:?}"));
    }
    for tag in all.iter().filter(|tag| tag.name != "a") {
        for (_, value) in &tag.attributes {
            let wanted = value
                .strip_prefix('#')
                .or_else(|| value.strip_prefix("url(#")?.strip_suffix(')'));
            let is_there = wanted.is_none_or(|id| ids.contains_key(id));
            says(
                !is_there
                    && !["fill", "stroke", "stop-color", "flood-color"]
                        .iter()
                        .any(|name| tag.attributes.contains(&(name, value))),
                format!("nothing is called {value:?}"),
            );
        }
    }
    if kind == Kind::Html {
        let ruled = sheet
            .lines()
            .filter_map(|line| line.trim().strip_prefix('.')?.strip_suffix(" {"));
        let ruled: BTreeSet<&str> = ruled.map(|name| name.split("::").next().unwrap()).collect();
        says(
            ruled != classes,
            format!("rules for {ruled:?}, but classes {classes:?}"),
        );
    }
    for name in between(&page.text, "var(--", &[')', ',']) {
        says(
            !sheet.contains(&format!("--{name}: ")),
            format!("nobody says what --{name} is"),
        );
    }
    let used: BTreeSet<String> = between(&page.text, "assets/", &['"', '\'', '&'])
        .into_iter()
        .map(str::to_owned)
        .collect();
    let files: BTreeSet<String> = page
        .pictures
        .iter()
        .map(|picture| picture.file.clone())
        .collect();
    says(used != files, format!("shows {used:?}, but has {files:?}"));
    let odd = |word: &str| {
        ["NaN", "inf", "infinity"].contains(&word.trim_end_matches("px").trim_end_matches("deg"))
    };
    for value in sheet
        .lines()
        .filter_map(|line| line.split_once(": ").map(|(_, value)| value))
    {
        says(
            value == ";" || value.contains(": ;"),
            "a value that says nothing".to_owned(),
        );
        let mut words = value.split(|letter: char| !letter.is_alphanumeric());
        says(
            !value.contains('"') && words.any(odd),
            format!("{value:?} is no number"),
        );
    }
    says(own.contains('<'), format!("<body{own}>"));
    wrong
}

#[test]
fn problems_are_found() {
    let page = Site::of(&[home(&json!({}), &[boxed("A", &json!({}))])]);
    assert_eq!(problems(&page, Kind::Html), [""; 0]);
    let with = |from: &str, to: &str| {
        assert!(page.text.contains(from));
        let text = page.text.replacen(from, to, 1);
        problems(
            &Site {
                text,
                pictures: Vec::new(),
                notes: Vec::new(),
            },
            Kind::Html,
        )
        .join("\n")
    };
    assert!(with("</main>", "</div>").contains("</div> ends Some(\"main\")"));
    assert!(with("class=\"a\"", "class=\"b\"").contains("rules for"));
    assert!(with("#FF0000", "var(--ink)").contains("nobody says what --ink is"));
    assert!(with("#FF0000", "url(\"assets/a.png\")").contains("shows {\"a.png\"}"));
    assert!(with("width: 40px", "width: NaNpx").contains("is no number"));
    assert!(with("class=\"a\"", "class=\"a\" id=\"x\" fill=\"url(#y)\"").is_empty());
    assert!(with("class=\"a\"", "class=\"a\" mask=\"url(#y)\"").contains("nothing is called"));
    assert!(
        with("<div class=\"a\"></div>", "<p><div class=\"a\"></div></p>").contains("can't be in")
    );
}

/// Checks the pages of every layer that is on a page of a design.
fn check(doc: &Document) -> Result<(), TestCaseError> {
    let view = look_at(doc);
    let tops = doc
        .pages()
        .iter()
        .flat_map(|page| doc.children(&page.id.into()));
    for layer in tops {
        for kind in [Kind::Html, Kind::Tailwind] {
            let Some(page) = Site::for_layer(&view, *layer, kind) else {
                prop_assert!(doc.layer(*layer).unwrap().get(Key::Hidden).is_some());
                continue;
            };
            let wrong = problems(&page, kind);
            prop_assert!(wrong.is_empty(), "{:#?}\n{}", wrong, page.text);
            prop_assert_eq!(Site::for_layer(&view, *layer, kind), Some(page));
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(config(96))]

    /// Whatever is in a file, its pages hold together.
    #[test]
    fn any_design_can_be_a_page(file in file(14)) {
        check(&Document::from_file(file))?;
    }

    /// So do those of a design somebody works in, which has components.
    #[test]
    fn pages_hold_together_after_any_edits(edits in edits(24)) {
        let mut doc = design(&[]);
        for (seed, edit) in edits.iter().enumerate() {
            if let Some((next, _)) = play(&doc, edit, seed as u64 + 9) {
                doc = next;
            }
        }
        check(&doc)?;
    }
}
