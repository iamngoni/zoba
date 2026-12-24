//
//  Zoba
//  page_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use zoba_doc::{NewComment, testing::map};
use zoba_file::{Id, Reply};

use super::*;
use crate::testing::{Table, line, lines};

fn table() -> Table {
    Table::new(&[
        json!({"id": "card0001", "type": "frame", "name": "Card", "w": 200, "h": 100}),
        json!({"id": "card0002", "type": "frame", "theme": {"mode": "dark"}}),
    ])
}

fn listed(table: &mut Table, id: &str) -> Vec<String> {
    let panel = table.panel();
    let own = panel.section(id).unwrap();
    assert_eq!(own.form, crate::inspect::Form::List);
    own.cells.iter().map(line).collect()
}

#[test]
fn it_is_about_the_page_when_nothing_is_selected() {
    let mut table = table();
    let panel = table.panel();
    assert_eq!(&*panel.title, "Page 1");
    assert_eq!(
        lines(&panel),
        [
            "",
            "  Background  (None)",
            "Variables",
            "Themes",
            "Comments",
            "Libraries",
        ]
    );
    let more = |table: &mut Table| table.panel().section("variables").unwrap().more.clone();
    assert_eq!(more(&mut table), None);
    table.add("variables", "Colour");
    assert_eq!(more(&mut table).unwrap().1, Goes::Variables);
    table.pick(&["card0001"]);
    assert_eq!(&*table.panel().title, "Card");
}

#[test]
fn guides_are_counted_and_go() {
    let mut table = table();
    let page = table.doc.pages()[0].id;
    let guides = json!({"guides": {"x": [10, 20], "y": [30]}});
    table.edit(|draft| draft.update_page(page, &map(&guides)));
    assert_eq!(table.said("page.guides"), "Guides 3 off");
    assert!(!table.answer("page.guides", &Did::Switched(true)));
    assert!(table.answer("page.guides", &Did::Removed));
    assert!(table.doc.pages()[0].guides.is_empty());
}

#[test]
fn themes_are_added_and_renamed() {
    let mut table = table();
    let vars = json!({"ink": "#111111"});
    table.edit(|draft| draft.set_vars(&map(&vars)));
    table.add("themes", "Light and dark");
    assert_eq!(listed(&mut table, "themes"), ["mode light, dark"]);
    let panel = table.panel();
    let adds = &panel.section("themes").unwrap().adds;
    assert_eq!(adds.len(), 1, "it has light and dark already");
    assert_eq!(adds[0].then.as_deref(), Some("axis.theme:name"));
    table.see_in(&[("mode", "dark")]);
    table.typed("var.ink", "#EEEEEE");
    // One word instead of another is another name for the same thing.
    assert!(table.typed("axis.mode", "light, night"));
    let when = |table: &Table| table.doc.var("ink").unwrap().to_json()["when"].clone();
    assert_eq!(when(&table), json!([{"mode": "night", "value": "#EEEEEE"}]));
    assert_eq!(table.keys("card0002")["theme"], json!({"mode": "night"}));
    assert!(table.typed("axis.mode", " light , dim,night,, dim"));
    assert_eq!(listed(&mut table, "themes"), ["mode light, dim, night"]);
    assert_eq!(when(&table), json!([{"mode": "night", "value": "#EEEEEE"}]));
    assert!(!table.typed("axis.mode", " , "));
    assert!(table.answer("axis.mode", &Did::Renamed("look".into())));
    assert_eq!(when(&table), json!([{"look": "night", "value": "#EEEEEE"}]));
    assert!(!table.answer("axis.look", &Did::Renamed(" ".into())));
    assert!(!table.answer("axis.look", &Did::Switched(true)));
    assert!(table.answer("axis.look", &Did::Removed));
    assert_eq!(listed(&mut table, "themes"), [""; 0]);
    assert_eq!(table.doc.var("ink").unwrap().when, []);
    table.add("themes", "Something else");
    assert_eq!(listed(&mut table, "themes"), ["theme first, second"]);
    assert_eq!(
        table.made,
        [
            "Added the theme mode",
            "Changed the variable ink for dark",
            "Changed the theme mode",
            "Changed the theme mode",
            "Renamed the theme mode to look",
            "Removed the theme look",
            "Added the theme theme",
        ]
    );
}

#[test]
fn what_is_typed_anew_keeps_its_place() {
    let names = |all: &[&str]| all.iter().map(|own| Name::from(*own)).collect::<Vec<_>>();
    let old = names(&["a", "b", "c"]);
    let now = |words: &str| {
        let own = retyped(&old, words).unwrap();
        (own.values, own.renamed)
    };
    assert_eq!(now("c, a, b"), (names(&["c", "a", "b"]), vec![]));
    assert_eq!(now("a, c"), (names(&["a", "c"]), vec![]));
    let renamed = vec![("a".into(), "x".into()), ("c".into(), "z".into())];
    assert_eq!(now("x; b; z"), (names(&["x", "b", "z"]), renamed));
    assert_eq!(retyped(&old, ""), None);
}

fn write(table: &mut Table, on: &str, by: &str, at: &str, text: &str) -> Id {
    let reply = |text: &str| Reply {
        by: by.into(),
        agent: by != "You",
        at: at.into(),
        text: text.into(),
    };
    table.edited(|draft| {
        draft.add_comment(NewComment {
            on: on.parse().unwrap(),
            x: 0.0,
            y: 0.0,
            first: reply(text),
        })
    })
}

#[test]
fn comments_are_listed_with_what_is_open_first() {
    let mut table = table();
    let page = table.doc.pages()[0].id.to_string();
    let second = table.edited(|draft| Ok(draft.add_page("Ideas", None)));
    let old = "2026-12-20T09:00:00Z";
    let done = write(&mut table, &page, "You", "2026-12-24T08:00:00Z", "Done");
    write(
        &mut table,
        "card0001",
        "Claude",
        old,
        "\n Due or owed?\nI can't tell.",
    );
    let last = write(&mut table, &page, "You", "2026-12-24T09:30:00Z", "Larger");
    write(
        &mut table,
        second.as_str(),
        "Codex",
        "2026-12-24T11:00:00Z",
        "Nice",
    );
    table.edit(|draft| {
        draft.resolve(done, true)?;
        draft.reply(
            last,
            Reply {
                by: "Claude".into(),
                agent: true,
                at: "2026-12-24T09:31:00Z".into(),
                text: "Yes".into(),
            },
        )
    });
    assert_eq!(
        listed(&mut table, "comments"),
        [
            "Larger 1 answer, 09:30 off",
            "Due or owed? Sunday 09:00 off",
            "Nice Ideas, 11:00 off",
            "Done ~08:00 off",
        ]
    );
    let panel = table.panel();
    let cells = &panel.section("comments").unwrap().cells;
    assert_eq!(cells[0].goes, Some(Goes::Comment(last)));
    assert_eq!(&*cells[1].about, "What Claude wrote");
    let Shows::Line(shown) = &cells[1].shows else {
        panic!("a line");
    };
    assert_eq!(shown.lead, Lead::Letter('C', Busy::color_of("Claude")));
    table.add("comments", "A comment");
    assert_eq!(*table.hand.tool(), Tool::Comment);
}

#[test]
fn libraries_are_listed() {
    let mut table = table();
    let mut kit = Table::new(&[json!({"id": "row00001", "type": "frame", "component": true})]);
    kit.edit(|draft| draft.set_vars(&map(&json!({"ink": "#111111"}))));
    let mut doc = table.doc.clone();
    doc.link(Arc::new([("kit".into(), Arc::new(kit.doc))].into()));
    table = Table::with(doc);
    table.edit(|draft| {
        draft.add_library("kit", "../shared/kit.zob")?;
        draft.add_library("lost", "lost.zob")?;
        draft.update(
            &"card0001".parse().unwrap(),
            &map(&json!({"fill": "$kit:ink"})),
        )
    });
    assert_eq!(
        listed(&mut table, "libraries"),
        ["kit kit.zob off", "lost ~not found off"]
    );
    let kit = table.cell("library.kit");
    assert_eq!(kit.goes, Some(Goes::Library("kit".into())));
    assert_eq!(kit.note.as_deref(), Some("../shared/kit.zob"));
    let panel = table.panel();
    let add = &panel.section("libraries").unwrap().adds[0];
    assert_eq!(add.goes, Some(Goes::File(None)));
    assert!(add.add().is_none(), "somebody chooses a file first");
    let kit = Arc::clone(&table.doc.linked()["kit"]);
    assert!(table.answer("library.kit", &Did::Renamed("ui".into())));
    assert_eq!(table.keys("card0001")["fill"], "$ui:ink");
    // Whoever opened the design finds the files again.
    let mut doc = table.doc.clone();
    doc.link(Arc::new([("ui".into(), kit)].into()));
    table = Table::with(doc);
    assert!(!table.answer("library.ui", &Did::Renamed(" ".into())));
    assert!(!table.answer("library.ui", &Did::Switched(true)));
    assert!(table.answer("library.lost", &Did::Removed));
    assert_eq!(listed(&mut table, "libraries"), ["ui kit.zob off"]);
}
