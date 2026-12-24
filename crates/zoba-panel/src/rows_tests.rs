//
//  Zoba
//  rows_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use serde_json::{Value as Json, json};
use zoba_doc::{
    Draft,
    testing::{PAGE, design, id, path},
};

use super::*;

/// A component, a set of variants, and a screen that uses the component in a
/// column, beside things that lie over each other.
fn screens() -> Document {
    design(&[
        json!({"id": "billrow1", "type": "frame", "name": "Bill row", "component": true, "layout": "row", "children": [
            {"id": "billname", "type": "text", "text": "Rent"},
            {"id": "billbox1", "type": "frame", "name": "Box", "children": [
                {"id": "billicon", "type": "icon", "icon": "house"}
            ]}
        ]}),
        json!({"id": "buttons1", "type": "frame", "name": "Button", "variants": {"tone": ["main", "quiet"]}, "children": [
            {"id": "button01", "type": "frame", "component": true, "variant": {"tone": "main"}},
            {"id": "button02", "type": "frame", "component": true, "variant": {"tone": "quiet"}}
        ]}),
        json!({"id": "home0001", "type": "frame", "name": "Home", "children": [
            {"id": "behind01", "type": "rect", "name": "Behind"},
            {"id": "list0001", "type": "frame", "name": "Bills list", "layout": "column", "children": [
                {"id": "rent0001", "type": "use", "of": "billrow1", "name": "Rent"},
                {"id": "power001", "type": "use", "of": "billrow1", "name": "Electricity", "hidden": true}
            ]},
            {"id": "front001", "type": "ellipse", "name": "Front", "locked": true}
        ]}),
    ])
}

fn open(paths: &[&str]) -> HashSet<Path> {
    paths.iter().map(|own| path(own)).collect()
}

/// Rows as lines, with a step in for every depth.
fn lines(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .map(|row| {
            let mark = match row.opens {
                Some(true) => "- ",
                Some(false) => "+ ",
                None => "",
            };
            format!("{}{mark}{}", "  ".repeat(row.depth), row.name)
        })
        .collect()
}

#[test]
fn only_what_is_open_shows_what_is_in_it() {
    let doc = screens();
    let page = id(PAGE);
    assert_eq!(
        lines(&rows(&doc, page, &HashSet::new())),
        ["+ Bill row", "+ Button", "+ Home"]
    );
    let all = rows(&doc, page, &open(&["home0001", "list0001"]));
    assert_eq!(
        lines(&all),
        [
            "+ Bill row",
            "+ Button",
            "- Home",
            // What is in front comes first, and a column from top to bottom.
            "  Front",
            "  - Bills list",
            "    + Rent",
            "    + Electricity",
            "  Behind",
        ]
    );
    let marks: Vec<Mark> = all.iter().map(|row| row.mark).collect();
    assert_eq!(
        marks,
        [
            Mark::Component,
            Mark::Variants,
            Mark::Frame,
            Mark::Ellipse,
            Mark::Column,
            Mark::Use,
            Mark::Use,
            Mark::Rect,
        ]
    );
    assert_eq!(all[1].note.as_deref(), Some("2 variants"));
    assert!(all[3].is_locked && all[6].is_hidden && !all[6].is_faint);
}

#[test]
fn a_use_shows_the_parts_of_its_component() {
    let doc = screens();
    let all = rows(
        &doc,
        id(PAGE),
        &open(&["home0001", "list0001", "power001", "power001/billbox1"]),
    );
    let own: Vec<&Row> = all.iter().filter(|row| row.depth > 2).collect();
    let paths: Vec<String> = own.iter().map(|row| row.path.to_string()).collect();
    assert_eq!(
        paths,
        [
            "power001/billname",
            "power001/billbox1",
            "power001/billicon"
        ]
    );
    assert_eq!(&*own[0].name, "Rent");
    // The use is hidden, so none of them can be seen.
    assert!(own.iter().all(|row| row.is_faint && !row.is_hidden));
}

#[test]
fn a_use_without_its_component_says_so() {
    let doc = design(&[
        json!({"id": "nowhere1", "type": "rect", "component": true}),
        json!({"id": "lost0001", "type": "use", "of": "nowhere1", "name": "Lost"}),
    ]);
    // Somebody took the component out of the file.
    let text = zoba_file::write(&doc.to_file(|_| true));
    let lines = text.lines().filter(|line| !line.contains(r#""rect""#));
    let text: String = lines.flat_map(|line| [line, "\n"]).collect();
    let doc = Document::from_file(zoba_file::read(&text).unwrap().file);
    let all = rows(&doc, id(PAGE), &HashSet::new());
    assert_eq!(all[0].note.as_deref(), Some("component missing"));
    assert_eq!(all[0].opens, None);
}

#[test]
fn what_holds_a_layer_is_known_from_the_outside_in() {
    let doc = screens();
    let holders = |own: &str| {
        let all = holders(&doc, &path(own));
        all.iter().map(ToString::to_string).collect::<Vec<_>>()
    };
    assert!(holders("home0001").is_empty());
    assert_eq!(holders("rent0001"), ["home0001", "list0001"]);
    assert_eq!(
        holders("rent0001/billicon"),
        ["home0001", "list0001", "rent0001", "rent0001/billbox1"]
    );
    // Opening those shows it.
    let open = zoba_open(&doc, "rent0001/billicon");
    let all = rows(&doc, id(PAGE), &open);
    assert!(all.iter().any(|row| row.path == path("rent0001/billicon")));
}

fn zoba_open(doc: &Document, own: &str) -> HashSet<Path> {
    holders(doc, &path(own)).into_iter().collect()
}

#[test]
fn what_fills_a_slot_is_in_the_part_that_has_it() {
    let doc = design(&[
        json!({"id": "card0001", "type": "frame", "name": "Card", "component": true, "children": [
            {"id": "slot0001", "type": "frame", "name": "Body", "slot": true}
        ]}),
        json!({"id": "used0001", "type": "use", "of": "card0001", "name": "Used"}),
    ]);
    let mut draft = Draft::new(&doc);
    let own = json!({"type": "text", "text": "Filled"});
    let filled = draft
        .insert_json(&path("used0001/slot0001"), At::End, &own)
        .unwrap();
    let doc = draft.finish().0;
    let filled = Path::from(filled);
    let holders = holders(&doc, &filled);
    assert_eq!(holders, [path("used0001"), path("used0001/slot0001")]);
    let open: HashSet<Path> = holders.into_iter().collect();
    let all = rows(&doc, id(PAGE), &open);
    let row = all.iter().find(|row| row.path == filled).unwrap();
    assert_eq!((row.depth, &*row.name), (2, "Filled"));
}

#[test]
fn a_search_goes_through_every_page() {
    let mut draft = Draft::new(&screens());
    let page = draft.add_page("Old", None);
    let own = json!({"type": "text", "text": "Rent, long ago"});
    draft.insert_json(&page.into(), At::End, &own).unwrap();
    let doc = draft.finish().0;
    let found = found(&doc, id(PAGE), &Wanted::new("rent"));
    let own: Vec<(&str, Option<&str>)> = found
        .iter()
        .map(|row| (&*row.name, row.note.as_deref()))
        .collect();
    assert_eq!(
        own,
        [
            ("Rent", Some("Bill row")),
            ("Rent", Some("Home")),
            ("Rent, long ago", Some("Old")),
        ]
    );
    // The best of all pages, whatever the page.
    let best = |words: &str, most: usize| {
        let all = fitting(&doc, id(PAGE), &Wanted::new(words), most);
        let all = all.into_iter().map(|(row, _)| row.name.to_string());
        all.collect::<Vec<_>>()
    };
    assert_eq!(best("rent", 2), ["Rent", "Rent"]);
    assert_eq!(best("ago", 9), ["Rent, long ago"]);
    assert_eq!(best("nothing", 9), [""; 0]);
}

#[test]
fn a_text_with_a_name_is_found_by_what_it_says() {
    let doc = design(&[
        json!({"id": "one00000", "type": "text", "name": "Hello", "text": "Good morning, Tariro"}),
        json!({"id": "two00000", "type": "text", "name": "Morning"}),
    ]);
    let found = fitting(&doc, id(PAGE), &Wanted::new("morn"), 9);
    let names: Vec<&str> = found.iter().map(|(row, _)| &*row.name).collect();
    assert_eq!(names, ["Morning", "Hello"], "a name counts for more");
}

#[test]
fn every_kind_has_an_icon() {
    let kinds: Vec<Json> = [
        "frame", "group", "rect", "ellipse", "polygon", "path", "text", "icon", "script", "web",
        "note",
    ]
    .iter()
    .map(|kind| json!({"type": kind}))
    .collect();
    let doc = design(&kinds);
    let mut icons: Vec<&str> = rows(&doc, id(PAGE), &HashSet::new())
        .iter()
        .map(|row| row.mark.icon())
        .collect();
    icons.sort_unstable();
    icons.dedup();
    assert_eq!(icons.len(), kinds.len());
    for combine in Combine::ALL {
        assert!(Mark::Joined(*combine).icon().starts_with("squares-"));
    }
    let picture = json!({"type": "rect", "fill": {"paint": "image", "asset": "hero-9f2c41"}});
    let doc = design(&[picture]);
    assert_eq!(rows(&doc, id(PAGE), &HashSet::new())[0].mark, Mark::Picture);
}

#[test]
fn a_dropped_layer_ends_up_where_the_line_is() {
    let doc = screens();
    let all = rows(&doc, id(PAGE), &open(&["home0001", "list0001"]));
    let row = |name: &str| all.iter().find(|row| &*row.name == name).unwrap();
    let to = |name: &str, over| {
        let landing = landing(&doc, row(name), over)?;
        Some((landing.into.to_string(), landing.at))
    };
    let home = || "home0001".to_owned();
    let list = || "list0001".to_owned();
    // Above the frontmost layer is even further in front.
    assert_eq!(
        to("Front", Over::Top),
        Some((home(), At::After(id("front001"))))
    );
    assert_eq!(
        to("Behind", Over::Bottom),
        Some((home(), At::Before(id("behind01"))))
    );
    // A column goes from top to bottom.
    assert_eq!(
        to("Rent", Over::Top),
        Some((list(), At::Before(id("rent0001"))))
    );
    assert_eq!(
        to("Electricity", Over::Bottom),
        Some((list(), At::After(id("power001"))))
    );
    // In the middle of a frame is in it, and so is right under one that is open.
    assert_eq!(to("Bills list", Over::Middle), Some((list(), At::End)));
    assert_eq!(to("Bills list", Over::Bottom), Some((list(), At::Start)));
    assert_eq!(to("Home", Over::Bottom), Some((home(), At::End)));
    // Other layers have no middle to go into.
    assert_eq!(
        to("Behind", Over::Middle),
        Some((home(), At::Before(id("behind01"))))
    );
    // On the page the list goes in the order they were made.
    assert_eq!(
        to("Bill row", Over::Top),
        Some((PAGE.to_owned(), At::Before(id("billrow1"))))
    );
}
