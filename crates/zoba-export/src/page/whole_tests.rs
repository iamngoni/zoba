//
//  Zoba
//  whole_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for whole pages and their fonts.

use std::sync::Arc;

use serde_json::{Value as Json, json};
use zoba_doc::{
    At, Document, Draft,
    testing::{PAGE, design, id, map, path},
};
use zoba_file::{Real, Theme};
use zoba_view::Views;

use super::*;
use crate::testing::{STUDIO, Site, home, look_at, themed, view};

const INK: &str = "#17231F";

/// A screen in two themes with some words on it.
fn two_themes() -> Document {
    let words = json!({"type": "text", "name": "Hello", "text": "Hi", "fill": "$soft"});
    let screen = home(
        &json!({"layout": "column", "padding": "$pad", "fill": "$paper"}),
        &[words],
    );
    let vars = json!({
        "ink": {"light": INK, "dark": "#E6EDEA"}, "paper": {"light": "#FFFFFF", "dark": "#0E1512"},
        "soft": "$ink", "pad": 12, "other": "#FF0000",
    });
    themed(&json!({"mode": ["light", "dark"]}), &vars, &[screen])
}

#[test]
fn a_page_is_complete() {
    let words = json!({"type": "text", "name": "Hello", "text": "Hi & bye", "weight": 700});
    let page = json!({"type": "frame", "name": "Home <1>", "w": 200, "h": 100, "fill": INK, "layout": "row",
        "children": [words]});
    assert_eq!(
        Site::of(std::slice::from_ref(&page)).text,
        r#"<!doctype html>
<html>
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Home &lt;1&gt;</title>
  <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
  <link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Inter:wght@700&amp;display=swap">
  <style>
    *,
    ::before,
    ::after {
      box-sizing: border-box;
      margin: 0;
      padding: 0;
    }

    body {
      font-family: "Inter", sans-serif;
      -webkit-font-smoothing: antialiased;
      background: #17231F;
    }

    .home-1 {
      display: flex;
      width: 200px;
      height: 100px;
      margin: 0 auto;
      background: #17231F;
    }

    .hello {
      font-size: 16px;
      font-weight: 700;
      line-height: 19px;
      color: #000000;
    }
  </style>
</head>
<body>
  <main class="home-1">
    <p class="hello">Hi &amp; bye</p>
  </main>
</body>
</html>
"#
    );
    assert_eq!(
        Site::tailwind(&[page]).text,
        r#"<!doctype html>
<html>
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Home &lt;1&gt;</title>
  <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
  <link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Inter:wght@700&amp;display=swap">
  <script src="https://cdn.jsdelivr.net/npm/@tailwindcss/browser@4"></script>
  <style type="text/tailwindcss">
    @theme static {
      --font-sans: "Inter", sans-serif;
    }
  </style>
</head>
<body class="font-sans bg-[#17231F] antialiased">
  <main class="flex w-50 h-25 mx-auto bg-[#17231F]">
    <p class="text-base font-bold leading-4.75 text-black">Hi &amp; bye</p>
  </main>
</body>
</html>
"#
    );
}

#[test]
fn a_page_only_has_the_variables_it_needs() {
    let page = Site::new(&look_at(&two_themes()), Kind::Html);
    let light = "--ink: #17231F; --paper: #FFFFFF; --soft: var(--ink); --pad: 12px";
    assert_eq!(page.rule("[data-mode=\"light\"]"), light);
    let dark = "--ink: #E6EDEA; --paper: #0E1512; --soft: var(--ink)";
    assert_eq!(page.rule("[data-mode=\"dark\"]"), dark);
    assert!(
        page.text
            .contains("    :root,\n    [data-mode=\"light\"] {")
    );
    assert!(page.text.contains("<html>\n") && !page.text.contains("--other"));
    assert!(page.rule("body").contains("background: var(--paper)"));
}

#[test]
fn a_page_is_in_the_theme_somebody_looks_at() {
    let doc = two_themes();
    let mut views = Views::new(&STUDIO);
    views.see_in(Theme([("mode".into(), "dark".into())].into()));
    let view = views.of(&doc);
    let page = Site::new(&view, Kind::Html);
    assert!(page.text.contains("<html data-mode=\"dark\">"));
    assert_eq!(page.notes, [""; 0]);
    let rules = Site::new(&view, Kind::Css);
    assert_eq!(
        rules.notes,
        ["This is how it looks inside an element with `data-mode=\"dark\"`"]
    );
}

#[test]
fn a_layer_can_be_in_a_theme_of_its_own() {
    let words = json!({"type": "text", "name": "Hello", "text": "Hi", "fill": "$ink"});
    let card = json!({"type": "frame", "name": "Card", "theme": {"mode": "dark"}, "layout": "row",
        "children": [words]});
    let vars = json!({"ink": {"light": INK, "dark": "#E6EDEA"}});
    let screen = home(&json!({}), &[card]);
    let doc = themed(&json!({"mode": ["light", "dark"]}), &vars, &[screen]);
    let page = Site::new(&look_at(&doc), Kind::Html);
    assert_eq!(page.line("card"), "<div class=\"card\" data-mode=\"dark\">");
    assert_eq!(
        page.rule(".hello"),
        "font-size: 16px; line-height: 19px; color: var(--ink)"
    );
}

#[test]
fn rules_can_be_all_somebody_wants() {
    let rules = Site::new(&look_at(&two_themes()), Kind::Css);
    assert!(
        rules
            .text
            .starts_with(":root,\n[data-mode=\"light\"] {\n  --ink: #17231F;\n")
    );
    // The font is said by the layer itself, and where it goes is not.
    assert_eq!(
        rules.rule(".home"),
        "display: flex; flex-direction: column; width: 200px; height: 100px; padding: var(--pad); \
         font-family: \"Inter\", sans-serif; background: var(--paper)"
    );
    assert_eq!(rules.rule("body"), "");
    let words = json!({"type": "text", "name": "Hello", "text": "Hi", "font": "Georgia"});
    let rules = Site::new(&view(&[words]), Kind::Css);
    assert!(rules.text.starts_with(".hello {\n") && rules.text.ends_with("}\n"));
    assert!(
        rules
            .rule(".hello")
            .contains("font-family: \"Georgia\", serif")
    );
    assert_eq!(rules.notes, [""; 0]);
}

#[test]
fn the_window_goes_on_in_the_colour_of_a_screen() {
    let ground = |keys: Json| Site::of(&[home(&keys, &[])]).rule("body");
    let smooth = "-webkit-font-smoothing: antialiased";
    assert_eq!(
        ground(json!({"fill": "#EEF2F0"})),
        format!("{smooth}; background: #EEF2F0")
    );
    let others = [
        json!({}),
        json!({"fill": "#EEF2F080"}),
        json!({"fill": {"paint": "solid", "color": "#EEF2F0", "opacity": 0.5}}),
        json!({"fill": ["#EEF2F0", "#00000020"]}),
        json!({"fill": "#EEF2F0", "radius": 20}),
        json!({"fill": {"paint": "linear", "from": [0, 0], "to": [0, 1],
            "stops": [["#FFFFFF", 0], ["#000000", 1]]}}),
    ];
    for keys in others {
        assert_eq!(ground(keys.clone()), smooth, "{keys}");
        // Then the page has the last word.
        let mut draft = Draft::new(&design(&[home(&keys, &[])]));
        let grey = map(&json!({"background": "#DDDDDD"}));
        draft.update_page(id(PAGE), &grey).unwrap();
        let page = Site::new(&look_at(&draft.finish().0), Kind::Html);
        assert_eq!(page.rule("body"), format!("{smooth}; background: #DDDDDD"));
    }
}

#[test]
fn no_name_ends_a_page_early() {
    let evil = "</style><script>alert(1)</script>";
    let words = json!({"type": "text", "name": evil, "text": evil, "font": "$kind"});
    let screen = home(&json!({"name": evil, "about": evil}), &[words]);
    let vars =
        json!({"kind": {"value": evil, "about": format!("{evil} */ body {{ color: red }}")}});
    let view = look_at(&themed(&json!({}), &vars, &[screen]));
    for (kind, scripts) in [(Kind::Html, 0), (Kind::Tailwind, 1)] {
        let page = Site::new(&view, kind).text;
        assert!(page.contains("--"), "{page}");
        assert_eq!(page.matches("</style>").count(), 1, "{page}");
        // Inside a style sheet it is only text.
        let (before, rest) = page.split_once("  <style").unwrap();
        let (sheet, after) = rest.split_once("</style>").unwrap();
        let outside = format!("{before}{after}");
        assert_eq!(outside.matches("<script").count(), scripts, "{page}");
        assert!(!sheet.contains("*/ body"), "{sheet}");
    }
}

#[test]
fn every_page_has_what_it_needs_itself() {
    let words = |font: &str| json!({"type": "text", "text": "Hi", "font": font, "fill": "$ink"});
    let screens = [
        home(&json!({"name": "A"}), &[words("Lato")]),
        home(&json!({"name": "B", "fill": "$paper"}), &[]),
    ];
    let doc = themed(
        &json!({}),
        &json!({"ink": INK, "paper": "#FFFFFF"}),
        &screens,
    );
    let view = look_at(&doc);
    let layers: Vec<Path> = doc
        .children(&path(PAGE))
        .iter()
        .map(|id| (*id).into())
        .collect();
    let pages = pages(&view, &layers, Kind::Html, &Look::default()).unwrap();
    let [a, b] = &pages.all[..] else {
        panic!("{:?}", pages.all);
    };
    assert!(a.contains("family=Lato&amp;") && a.contains("--ink") && !a.contains("--paper"));
    assert!(!b.contains("family=") && !b.contains("--ink") && b.contains("--paper"));
}

#[test]
fn a_layer_that_is_gone_has_no_page() {
    let gone = pages(
        &view(&[]),
        &[path("n0ne0001")],
        Kind::Html,
        &Look::default(),
    );
    let Err(CantMake::Layer { why, .. }) = gone else {
        panic!("{gone:?}");
    };
    assert_eq!(why, NoPicture::NotThere(path("n0ne0001")));
}

fn style(font: &str, weight: f32, italic: bool) -> TextStyle {
    TextStyle {
        font: font.into(),
        weight,
        italic,
        ..TextStyle::default()
    }
}

/// A font, how heavy it is, and whether it slants.
type Cut = (&'static str, f32, bool);

fn faces(styles: &[Cut]) -> Faces {
    let mut faces = Faces::default();
    for (font, weight, italic) in styles {
        faces.see(&style(font, *weight, *italic));
    }
    faces
}

#[test]
fn fonts_come_in_the_weights_that_are_used() {
    let links: [(&[Cut], &str); 9] = [
        (&[("Inter", 400.0, false)], "Inter"),
        (
            &[("Inter", 400.0, false), ("Inter", 700.0, false)],
            "Inter:wght@400;700",
        ),
        (&[("Inter", 700.0, true)], "Inter:ital,wght@1,700"),
        (
            &[("Inter", 700.0, true), ("Inter", 450.0, false)],
            "Inter:ital,wght@0,450;1,700",
        ),
        // One that doesn't come in every weight has the nearest.
        (&[("Lato", 500.0, false)], "Lato"),
        (
            &[("Lato", 650.0, false), ("Lato", 700.0, false)],
            "Lato:wght@700",
        ),
        (&[("Bebas Neue", 700.0, true)], "Bebas+Neue"),
        (
            &[("Inter", 1000.0, false), ("Inter", 1.0, false)],
            "Inter:wght@100;900",
        ),
        (
            &[("Lato, Inter", 400.0, false), ("DM Sans", 400.0, false)],
            "DM+Sans&family=Lato",
        ),
    ];
    for (styles, families) in links {
        let link = format!("https://fonts.googleapis.com/css2?family={families}&display=swap");
        assert_eq!(faces(styles).link(), (Some(link), Vec::new()));
    }
}

#[test]
fn some_fonts_are_not_googles() {
    assert_eq!(faces(&[]).link(), (None, Vec::new()));
    // Every computer has something for these.
    assert_eq!(faces(&[("serif", 400.0, false)]).link(), (None, Vec::new()));
    let own = faces(&[("Georgia", 400.0, false), ("Georgia", 700.0, false)]);
    assert_eq!(own.link(), (None, vec!["Georgia".to_owned()]));
    let words = json!({"type": "text", "text": "Hi", "font": "Georgia"});
    let page = Site::of(&[home(&json!({}), &[words])]);
    let note = "Google Fonts has no \"Georgia\", so it only shows where it is installed";
    assert_eq!(page.notes, [note]);
    assert!(!page.text.contains("fonts.googleapis"));
}

fn axis(tag: &str, min: f32, max: f32, usual: Option<f32>) -> FontAxis {
    FontAxis {
        tag: tag.to_owned(),
        min,
        max,
        usual,
    }
}

#[test]
fn fonts_come_with_the_axes_that_are_used() {
    let mut faces = faces(&[("Fraunces", 400.0, true), ("Fraunces", 700.0, false)]);
    let axes = [
        axis("opsz", 9.0, 144.0, Some(14.0)),
        axis("SOFT", 0.0, 100.0, Some(0.0)),
    ];
    let axes = axes.into_iter().map(|axis| (axis.tag.clone(), axis));
    faces.axes.insert("Fraunces".to_owned(), axes.collect());
    // Names from a to z, and those in capitals last.
    let link = "https://fonts.googleapis.com/css2?family=Fraunces:ital,opsz,wght,SOFT\
                @0,9..144,700,0..100;1,9..144,400,0..100&display=swap";
    assert_eq!(faces.link().0.unwrap(), link);
    // Whoever says nothing about them has to say what is usual.
    let settings = |axes: &Json, font: &str| {
        let axes = axes.as_object().unwrap().iter();
        let axes = axes.map(|(axis, value)| {
            let value = Real::new(value.as_f64().unwrap()).unwrap();
            (axis.as_str().into(), value)
        });
        let mut style = style(font, 400.0, false);
        style.axes = Arc::new(axes.collect());
        faces.settings(&style)
    };
    let is = |all: &[(&str, f64)]| -> Vec<(String, f64)> {
        all.iter()
            .map(|(axis, value)| ((*axis).to_owned(), *value))
            .collect()
    };
    assert_eq!(
        settings(&json!({}), "Fraunces"),
        is(&[("SOFT", 0.0), ("opsz", 14.0)])
    );
    let own = settings(&json!({"opsz": 72, "wght": 650}), "Fraunces");
    assert_eq!(own, is(&[("SOFT", 0.0), ("opsz", 72.0)]));
    assert_eq!(settings(&json!({}), "Inter"), []);
    assert_eq!(
        settings(&json!({"slnt": -10}), "Inter"),
        is(&[("slnt", -10.0)])
    );
}

#[test]
fn only_axes_that_a_font_has_are_asked_for() {
    let words = |axes: Json| json!({"type": "text", "name": "It", "text": "Hi", "axes": axes});
    let page = Site::of(&[home(&json!({}), &[words(json!({"opsz": 20, "nope": 1}))])]);
    assert!(
        page.text.contains("family=Inter:opsz,wght@14..32,400&amp;"),
        "{}",
        page.text
    );
    // Another text of the same font then says the usual itself.
    let other = json!({"type": "text", "name": "Other", "text": "Hi"});
    let page = Site::of(&[home(&json!({}), &[words(json!({"opsz": 20})), other])]);
    assert!(
        page.rule(".it")
            .contains("font-variation-settings: \"opsz\" 20")
    );
    assert!(
        page.rule(".other")
            .contains("font-variation-settings: \"opsz\" 14")
    );
}

#[test]
fn an_axis_has_the_last_word_about_weight() {
    let mut own = style("Inter", 700.0, false);
    assert!((weight_of(&own) - 700.0).abs() < f64::EPSILON);
    own.axes = Arc::new([("wght".into(), Real::new(5000.0).unwrap())].into());
    assert!((weight_of(&own) - 1000.0).abs() < f64::EPSILON);
}

fn set_in(font: Option<&str>, inside: Vec<Element>) -> Element {
    let mut element = Element::new("p", "x".to_owned());
    if let Some(font) = font {
        element.style.put("font-family", font);
    }
    element.inside = inside
        .into_iter()
        .map(super::super::element::Inside::Element)
        .collect();
    element
}

#[test]
fn the_font_that_most_words_have_is_said_once() {
    let words = |font| set_in(Some(font), Vec::new());
    let root =
        |fonts: &[&'static str]| set_in(None, fonts.iter().map(|font| words(*font)).collect());
    assert_eq!(main_font(&root(&["A", "B", "B"])).as_deref(), Some("B"));
    assert_eq!(main_font(&root(&["B", "A"])).as_deref(), Some("B"));
    assert_eq!(main_font(&root(&[])), None);
    // Words of the main font inside others have to say so.
    let mut root = set_in(
        None,
        vec![words("A"), set_in(Some("B"), vec![words("A"), words("B")])],
    );
    hoist(&mut root, "A");
    let mut fonts = Vec::new();
    root.walk(&mut |element| fonts.push(element.style.get("font-family").map(str::to_owned)));
    let said = [None, None, Some("B"), Some("A"), None];
    assert_eq!(fonts, said.map(|font| font.map(str::to_owned)));
}

#[test]
fn a_sheet_stands_in_a_page() {
    assert_eq!(
        indented("a {\n\n  b: \"</style>\";\n}\n"),
        "    a {\n\n      b: \"<\\/style>\";\n    }\n"
    );
    assert_eq!(indented(""), "");
}

#[test]
fn part_of_a_component_can_be_a_page() {
    let label = json!({"id": "label001", "type": "text", "name": "Label", "text": "Add"});
    let button = json!({"id": "button01", "type": "frame", "name": "Button", "component": true,
        "layout": "row", "padding": 8, "x": 300, "children": [label]});
    let uses = json!({"id": "used0001", "type": "use", "name": "Pay", "of": "button01",
        "override": {"label001": {"text": "Pay"}}});
    let mut draft = Draft::new(&design(&[button]));
    draft.insert_json(&path(PAGE), At::End, &uses).unwrap();
    let view = look_at(&draft.finish().0);
    let look = Look::default();
    let page = |at: &str| {
        pages(&view, &[path(at)], Kind::Html, &look)
            .unwrap()
            .all
            .remove(0)
    };
    assert!(page("used0001/label001").contains("<p class=\"label\">Pay</p>"));
    assert!(page("button01").contains(">Add</"));
}
