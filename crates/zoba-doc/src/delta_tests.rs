//
//  Zoba
//  delta_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::prelude::*;
use serde_json::{Value as Json, json};

use super::*;
use crate::{
    At, Draft, Users,
    testing::{self, PAGE, design, id, map, path},
};

fn boxes() -> Document {
    design(&[
        json!({"id": "a0000001", "type": "frame", "name": "A", "fill": "#FF0000", "children": [{"id": "a1000001", "type": "text", "name": "A1", "text": "one"}]}),
        json!({"id": "b0000001", "type": "frame", "name": "B"}),
        json!({"id": "c0000001", "type": "rect", "name": "C"}),
    ])
}

fn edit(doc: &Document, change: impl FnOnce(&mut Draft)) -> (Document, Delta) {
    let mut draft = Draft::new(doc);
    change(&mut draft);
    let (after, delta) = draft.finish();
    after.check().expect("a whole design");
    (after, delta)
}

fn update(of: &'static str, json: Json) -> impl FnOnce(&mut Draft) {
    move |draft| {
        draft
            .update(&path(of), &map(&json))
            .expect("a change that can be made");
    }
}

fn undo(delta: Delta, now: &Document, removing: Removing) -> Applied {
    let applied = delta.reversed().apply(now, removing);
    applied.doc.check().expect("a whole design");
    applied
}

fn get(doc: &Document, of: &str, key: Key) -> Json {
    doc.layer(id(of))
        .expect("a layer")
        .get(key)
        .map_or(Json::Null, Value::to_json)
}

fn order(doc: &Document, of: &str) -> Vec<String> {
    doc.children(&path(of))
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn a_screen_that_only_moves_looks_the_same() {
    let doc = design(&[
        json!({"id": "screen01", "type": "frame", "x": 4, "children": [
            {"id": "1ns1de01", "type": "text", "x": 4, "text": "Bills"},
        ]}),
    ]);
    let moved = |of: &str, change: Json| {
        let (after, delta) = edit(&doc, |draft| {
            draft
                .set_vars(&map(&json!({"gap": 8})))
                .expect("a variable");
            draft.update(&path(of), &map(&change)).expect("a change");
        });
        let touched = delta.touched(&doc, &after);
        assert_ne!(touched.moved.is_empty(), touched.tops.is_empty());
        touched.moved.contains(&id("screen01"))
    };
    assert!(moved("screen01", json!({"x": 40, "y": 9})));
    assert!(moved("screen01", json!({"x": null})));
    assert!(!moved("screen01", json!({"x": 40, "w": 9})));
    assert!(
        !moved("screen01", json!({"x": "$gap"})),
        "nobody knows yet where that is"
    );
    assert!(
        !moved("1ns1de01", json!({"x": 40})),
        "that changes the screen"
    );
}

#[test]
fn nothing_changed_is_nothing() {
    let doc = boxes();
    assert!(Delta::between(&doc, &doc.clone()).is_empty());
    let (_, delta) = edit(&doc, update("a0000001", json!({"fill": "#FF0000"})));
    assert!(delta.is_empty());
}

#[test]
fn undo_touches_only_what_the_edit_did() {
    let doc = boxes();
    let (doc, mine) = edit(
        &doc,
        update("a0000001", json!({"fill": "#00FF00", "x": 10})),
    );
    let (doc, _) = edit(&doc, update("a0000001", json!({"name": "Card", "x": 20})));
    let undone = undo(mine, &doc, Removing::Always);
    assert_eq!(get(&undone.doc, "a0000001", Key::Fill), json!("#FF0000"));
    assert_eq!(
        get(&undone.doc, "a0000001", Key::Name),
        json!("Card"),
        "somebody else's change stays"
    );
    assert_eq!(
        get(&undone.doc, "a0000001", Key::X),
        json!(20),
        "and so does their change to the same thing"
    );
    assert_eq!(undone.kept, [Kept::Key(id("a0000001"), Key::X)]);
    assert_eq!(undone.kept[0].to_string(), "`x` of layer a0000001");
}

#[test]
fn changes_to_different_parts_of_a_use_get_along() {
    let row = json!({"id": "r0w00001", "type": "frame", "name": "Row", "component": true, "props": {"label": "Label"}, "children": [
        {"id": "lab00001", "type": "text", "name": "Label", "text": "Rent"}, {"id": "am0unt01", "type": "text", "name": "Amount", "text": "$1"}
    ]});
    let doc = design(&[row, json!({"id": "use00001", "type": "use", "of": "Row"})]);
    let (doc, mine) = edit(
        &doc,
        update(
            "use00001",
            json!({"set": {"label": "Mine"}, "override": {"Amount": {"fill": "#111111", "text": "$2"}}}),
        ),
    );
    let (doc, _) = edit(
        &doc,
        update(
            "use00001",
            json!({"override": {"Amount": {"text": "$3", "opacity": 0.5}, "Label": {"fill": "#222222"}}}),
        ),
    );
    let undone = undo(mine, &doc, Removing::Always);
    assert_eq!(get(&undone.doc, "use00001", Key::Set), Json::Null);
    assert_eq!(
        get(&undone.doc, "use00001", Key::Override),
        json!({"am0unt01": {"text": "$3", "opacity": 0.5}, "lab00001": {"fill": "#222222"}})
    );
    assert_eq!(undone.kept, [Kept::Key(id("use00001"), Key::Override)]);
}

#[test]
fn removing_what_somebody_built_on() {
    let (doc, made) = edit(&boxes(), |draft| {
        draft.insert_json(&path(PAGE), At::Start, &json!({"id": "new00001", "type": "frame", "children": [{"id": "new10001", "type": "text"}]})).expect("a new frame");
    });
    let (theirs, _) = edit(&doc, |draft| {
        draft
            .insert_json(
                &path("new00001"),
                At::End,
                &json!({"id": "their001", "type": "rect"}),
            )
            .expect("a rect in it");
    });
    let careful = undo(made.clone(), &theirs, Removing::IfUntouched);
    assert_eq!(careful.kept, [Kept::Layer(id("new00001"))]);
    assert_eq!(
        order(&careful.doc, "new00001"),
        ["new10001", "their001"],
        "all of it stays, not half"
    );
    let anyway = undo(made, &theirs, Removing::Always);
    assert_eq!(anyway.kept, []);
    assert_eq!(anyway.doc, boxes());
}

#[test]
fn a_component_in_use_is_not_taken_away() {
    let (doc, made) = edit(&boxes(), update("b0000001", json!({"component": true})));
    let (doc, more) = edit(&doc, |draft| {
        draft
            .insert_json(
                &path(PAGE),
                At::End,
                &json!({"id": "new00001", "type": "frame", "component": true, "name": "New"}),
            )
            .expect("a component");
    });
    let (doc, _) = edit(&doc, |draft| {
        draft
            .insert_json(
                &path(PAGE),
                At::End,
                &json!({"id": "use00001", "type": "use", "of": "New"}),
            )
            .expect("a use");
    });
    assert_eq!(
        undo(more.clone(), &doc, Removing::IfUntouched).kept,
        [Kept::Layer(id("new00001"))]
    );
    assert_eq!(undo(more, &doc, Removing::Always).kept, []);
    assert_eq!(undo(made, &doc, Removing::Always).kept, []);
}

#[test]
fn moves_go_back_where_they_came_from() {
    let doc = boxes();
    let (moved, delta) = edit(&doc, |draft| {
        draft
            .move_to(&path("a1000001"), &path("b0000001"), At::End)
            .expect("a move");
    });
    assert_eq!(undo(delta.clone(), &moved, Removing::Always).doc, doc);
    let (again, _) = edit(&moved, |draft| {
        draft
            .move_to(&path("a1000001"), &path(PAGE), At::Start)
            .expect("a move");
    });
    let undone = undo(delta, &again, Removing::Always);
    assert_eq!(
        undone.kept,
        [Kept::Layer(id("a1000001"))],
        "somebody has moved it since"
    );
    assert_eq!(undone.doc, again);
}

#[test]
fn order_is_kept_as_well_as_it_can_be() {
    let doc = boxes();
    let (doc, mine) = edit(&doc, |draft| {
        draft
            .move_to(&path("c0000001"), &path(PAGE), At::Start)
            .expect("a move");
    });
    let (doc, _) = edit(&doc, |draft| {
        draft
            .insert_json(
                &path(PAGE),
                At::After(id("c0000001")),
                &json!({"id": "new00001", "type": "rect"}),
            )
            .expect("a rect");
    });
    assert_eq!(
        order(&doc, PAGE),
        ["c0000001", "new00001", "a0000001", "b0000001"]
    );
    assert_eq!(
        order(&undo(mine.clone(), &doc, Removing::Always).doc, PAGE),
        ["a0000001", "b0000001", "c0000001", "new00001"],
        "the new one stays beside its neighbour"
    );
    let (doc, _) = edit(&doc, |draft| {
        draft
            .move_to(&path("b0000001"), &path(PAGE), At::Start)
            .expect("a move");
    });
    assert_eq!(
        order(&undo(mine, &doc, Removing::Always).doc, PAGE),
        order(&doc, PAGE),
        "somebody has reordered them since"
    );
}

#[test]
fn a_removed_layer_comes_back_with_everything() {
    let mut draft = Draft::new(&boxes());
    let first = zoba_file::Reply {
        by: "Tariro".into(),
        agent: false,
        at: "2026-12-23T10:00:00Z".into(),
        text: "Due?".into(),
    };
    draft
        .add_comment(crate::NewComment {
            on: id("a1000001"),
            x: 1.0,
            y: 1.0,
            first,
        })
        .expect("a comment");
    let (doc, _) = draft.finish();
    let (without, delta) = edit(&doc, |draft| {
        draft
            .remove(&path("a0000001"), Users::Refuse)
            .expect("a removal");
    });
    assert_eq!(
        without.comments().count(),
        0,
        "comments go with what they are on"
    );
    assert_eq!(undo(delta.clone(), &without, Removing::Always).doc, doc);
    let (gone, _) = edit(&doc, |draft| {
        draft
            .remove(&path("a1000001"), Users::Refuse)
            .expect("a removal");
    });
    let (other, _) = edit(&gone, |draft| {
        draft
            .remove(&path("a0000001"), Users::Refuse)
            .expect("a removal");
    });
    let inner = Delta::between(&gone, &doc);
    let applied = inner.apply(&other, Removing::Always);
    assert_eq!(
        applied.kept,
        [
            Kept::Layer(id("a1000001")),
            Kept::Comment(applied_comment(&doc))
        ],
        "there is nowhere to put it back"
    );
}

fn applied_comment(doc: &Document) -> Id {
    doc.comments().next().expect("a comment").id
}

#[test]
fn pages_variables_and_names_come_back_too() {
    let doc = boxes();
    let (after, delta) = edit(&doc, |draft| {
        draft.rename("Renamed");
        let page = draft.add_page("Second", None);
        draft
            .insert_json(
                &page.into(),
                At::End,
                &json!({"type": "rect", "fill": "$accent"}),
            )
            .expect("a rect");
        draft
            .set_vars(&map(
                &json!({"accent": {"light": "#2F9E80", "dark": "#7FD8BE"}, "gap": 8}),
            ))
            .expect("variables");
        draft.add_library("kit", "../kit.zob").expect("a library");
        draft.add_asset(zoba_file::Asset::text(
            "rope.js",
            "text/javascript",
            "// rope",
        ));
    });
    assert_eq!(after.name(), &"Renamed".into());
    assert_eq!(after.axes().len(), 1);
    assert_eq!(undo(delta.clone(), &after, Removing::Always).doc, doc);
    assert_eq!(undo(delta.clone(), &after, Removing::IfUntouched).doc, doc);
    // Somebody starts using the variable and the page.
    let page = after.pages()[1].id;
    let (used, _) = edit(&after, |draft| {
        draft
            .update(&path("c0000001"), &map(&json!({"fill": "$accent"})))
            .expect("a fill");
        draft
            .insert_json(
                &page.into(),
                At::End,
                &json!({"id": "their001", "type": "rect"}),
            )
            .expect("a rect");
        draft.rename("Theirs");
        draft
            .set_vars(&map(&json!({"gap": 12})))
            .expect("a variable");
    });
    let careful = undo(delta.clone(), &used, Removing::IfUntouched);
    assert_eq!(
        careful.kept,
        [
            Kept::Page(page),
            Kept::Var("accent".into()),
            Kept::Var("gap".into()),
            Kept::Name
        ]
    );
    let anyway = undo(delta, &used, Removing::Always);
    assert_eq!(anyway.doc.pages().len(), 1);
    assert_eq!(anyway.doc.vars().len(), 0);
    assert_eq!(anyway.kept, [Kept::Name]);
}

#[test]
fn comments_from_both_sides_are_kept() {
    let reply = |at: &str, text: &str| zoba_file::Reply {
        by: "A".into(),
        agent: false,
        at: at.into(),
        text: text.into(),
    };
    let mut draft = Draft::new(&boxes());
    let comment = draft
        .add_comment(crate::NewComment {
            on: id("c0000001"),
            x: 0.0,
            y: 0.0,
            first: reply("2026-12-23T10:00:00Z", "First"),
        })
        .expect("a comment");
    let (doc, made) = draft.finish();
    let (doc, mine) = edit(&doc, |draft| {
        draft
            .reply(comment, reply("2026-12-23T10:02:00Z", "Mine"))
            .expect("a reply");
        draft.resolve(comment, true).expect("resolved");
        draft.reword(comment, "Reworded").expect("new words");
    });
    let (doc, _) = edit(&doc, |draft| {
        draft
            .reply(comment, reply("2026-12-23T10:03:00Z", "Theirs"))
            .expect("a reply");
        draft.reword(comment, "Theirs too").expect("new words");
    });
    let undone = undo(mine, &doc, Removing::Always);
    let now = undone.doc.comment(comment).expect("the comment");
    assert_eq!(
        now.replies
            .iter()
            .map(|reply| &*reply.text)
            .collect::<Vec<_>>(),
        ["Theirs"]
    );
    assert!(!now.resolved);
    assert_eq!(&*now.first.text, "Theirs too");
    assert_eq!(undone.kept, [Kept::Comment(comment)]);
    assert_eq!(
        undo(made.clone(), &doc, Removing::IfUntouched).kept,
        [Kept::Comment(comment)]
    );
    assert_eq!(undo(made, &doc, Removing::Always).doc.comments().count(), 0);
}

#[test]
fn small_edits_join_into_one() {
    let doc = boxes();
    let (one, first) = edit(&doc, update("c0000001", json!({"x": 1})));
    let (two, second) = edit(&one, update("c0000001", json!({"x": 2, "y": 5})));
    let joined = first.clone().then(second.clone());
    assert_eq!(joined, Delta::between(&doc, &two));
    assert_eq!(undo(joined, &two, Removing::Always).doc, doc);
    let (back, third) = edit(&two, update("c0000001", json!({"x": 0, "y": 0})));
    assert_eq!(back, doc);
    assert!(first.then(second).then(third).is_empty());
}

#[test]
fn knows_what_an_edit_can_make_look_different() {
    let doc = design(&[
        json!({"id": "c0mp0001", "type": "frame", "name": "Card", "component": true, "children": [{"id": "1ns1de01", "type": "text", "fill": "$ink"}]}),
        json!({"id": "use00001", "type": "frame", "children": [{"id": "use10001", "type": "use", "of": "Card"}]}),
        json!({"id": "0ther001", "type": "rect"}),
    ].map(|mut json| { if json["children"][0]["fill"] == "$ink" { json["children"][0]["fill"] = json!("#000000"); } json }));
    let (doc, _) = edit(&doc, |draft| {
        draft
            .set_vars(&map(&json!({"ink": "#17231F", "unused": 4})))
            .expect("variables");
        draft
            .update(&path("1ns1de01"), &map(&json!({"fill": "$ink"})))
            .expect("a fill");
    });
    let used = |of: &str| {
        let mut resolver = crate::Resolver::new(&doc);
        resolver.resolve(id(of)).expect("a layer");
        resolver.used
    };
    let matters = |change: Json, of: &'static str| {
        let (after, delta) = edit(&doc, |draft| {
            if of.is_empty() {
                draft.set_vars(&map(&change)).expect("variables");
            } else {
                draft.update(&path(of), &map(&change)).expect("a change");
            }
        });
        let touched = delta.touched(&doc, &after);
        ["c0mp0001", "use00001", "0ther001"].map(|top| touched.matters_to(id(top), &used(top)))
    };
    assert_eq!(
        matters(json!({"text": "Hi"}), "1ns1de01"),
        [true, true, false],
        "a component changes its uses"
    );
    assert_eq!(matters(json!({"w": 4}), "0ther001"), [false, false, true]);
    assert_eq!(
        matters(json!({"x": 4}), "0ther001"),
        [false; 3],
        "it only moves"
    );
    assert_eq!(
        matters(json!({"ink": "#FFFFFF"}), ""),
        [true, true, false],
        "a variable changes what follows it"
    );
    assert_eq!(matters(json!({"unused": 5}), ""), [false, false, false]);
    assert_eq!(
        matters(json!({"ink": {"light": "#000000", "dark": "#FFFFFF"}}), ""),
        [true; 3],
        "a new axis can matter anywhere"
    );
}

#[test]
fn knows_which_of_a_designs_own_lines_changed() {
    let doc = design(&[]);
    let (_, library) = edit(&doc, |draft| {
        draft.add_library("kit", "kit.zob").expect("a library");
    });
    let (_, name) = edit(&doc, |draft| draft.rename("Bills"));
    let (_, layer) = edit(&doc, |draft| {
        draft
            .insert_json(&path(PAGE), At::End, &json!({"type": "rect"}))
            .expect("a rect");
    });
    let changes = |delta: &Delta| (delta.changes_lists(), delta.changes_libraries());
    assert_eq!(changes(&library), (true, true));
    assert_eq!(changes(&name), (true, false));
    assert_eq!(changes(&layer), (false, false));
}

#[test]
fn a_change_by_hand_has_the_last_word() {
    let doc = design(&[
        json!({"id": "card0001", "type": "frame", "x": 0, "fill": "#FFFFFF", "children": [
            {"id": "label001", "type": "text", "text": "Rent"}
        ]}),
        json!({"id": "other001", "type": "frame", "x": 500}),
    ]);
    let change = |keys: Json| edit(&doc, update("card0001", keys));
    let (_, mine) = change(json!({"x": 40, "w": 300}));
    let (theirs, _) = change(json!({"x": 7, "fill": "#000000", "w": 300}));
    let all = mine.impose(&theirs);
    let card = all.layer(id("card0001")).expect("the card").to_json();
    assert_eq!(card["x"], json!(40), "what both changed");
    assert_eq!(card["fill"], json!("#000000"), "what only they changed");
    let kept = mine.apply(&theirs, Removing::Always).kept;
    assert_eq!(kept, [Kept::Key(id("card0001"), Key::X)]);

    // The same goes for where a layer is, and what is in a list.
    let moved = |to: &str| {
        edit(&doc, |draft| {
            draft
                .move_to(&path("label001"), &path(to), At::End)
                .expect("a move");
        })
    };
    let ((_, mine), (theirs, _)) = (moved(PAGE), moved("other001"));
    let all = mine.impose(&theirs);
    assert_eq!(all.layer(id("label001")).expect("it").parent, path(PAGE));
    let ink = |color: &str| {
        edit(&doc, |draft| {
            draft
                .set_vars(&map(&json!({ "ink": color })))
                .expect("a variable");
        })
    };
    let ((after, mine), (theirs, _)) = (ink("#111111"), ink("#EEEEEE"));
    assert_eq!(mine.impose(&theirs).var("ink"), after.var("ink"));

    // What is gone stays gone.
    let (gone, _) = edit(&doc, |draft| {
        draft
            .remove(&path("card0001"), Users::Refuse)
            .expect("it goes");
    });
    let (_, mine) = change(json!({"x": 40}));
    assert_eq!(mine.impose(&gone), gone);
}

/// Plays edits one after another, keeping what each changed.
fn play_all(start: &Document, edits: &[testing::Edit]) -> (Document, Vec<Delta>) {
    play_as(100, start, edits)
}

/// The same for one of several people, whose new layers have other IDs.
fn play_as(who: u64, start: &Document, edits: &[testing::Edit]) -> (Document, Vec<Delta>) {
    let mut doc = start.clone();
    let mut done = Vec::new();
    for (at, edit) in edits.iter().enumerate() {
        if let Some((next, delta)) = testing::play(&doc, edit, at as u64 + who) {
            next.check()
                .unwrap_or_else(|broken| panic!("{edit:?}: {}", broken.0));
            assert_eq!(delta.apply(&doc, Removing::Always).doc, next, "{edit:?}");
            doc = next;
            done.push(delta);
        }
    }
    (doc, done)
}

proptest! {
    #![proptest_config(zoba_file::testing::config(192))]

    #[test]
    fn undoing_everything_gives_back_the_original(edits in testing::edits(24)) {
        let start = boxes();
        let (mut doc, done) = play_all(&start, &edits);
        let end = doc.clone();
        let mut undone = Vec::new();
        for delta in done.into_iter().rev() {
            let applied = delta.reversed().apply(&doc, Removing::Always);
            prop_assert_eq!(&applied.kept, &[]);
            prop_assert!(applied.doc.check().is_ok());
            undone.push(Delta::between(&doc, &applied.doc));
            doc = applied.doc;
        }
        prop_assert_eq!(&doc, &start);
        for delta in undone.into_iter().rev() {
            doc = delta.reversed().apply(&doc, Removing::Always).doc;
        }
        prop_assert_eq!(&doc, &end, "and redoing it all gives back the end");
    }

    #[test]
    fn what_is_made_by_hand_is_there_whatever_others_did(mine in testing::edits(8), theirs in testing::edits(8)) {
        let start = boxes();
        let (mine, _) = play_as(100, &start, &mine);
        let (theirs, _) = play_as(200, &start, &theirs);
        let change = Delta::between(&start, &mine);
        let all = change.impose(&theirs);
        if let Err(broken) = all.check() {
            prop_assert!(false, "{}", broken.0);
        }
        for (id, change) in &change.layers {
            let (Some(before), Some(after)) = (&change.before, &change.after) else {
                continue;
            };
            let Some(now) = all.layer(*id) else { continue };
            for key in changed_keys(before, after) {
                let is_list = |value: Option<&Value>| matches!(
                    value, Some(Value::Set(_) | Value::Overrides(_) | Value::Theme(_))
                );
                if !is_list(before.get(key)) && !is_list(after.get(key)) {
                    prop_assert_eq!(now.get(key), after.get(key), "{} of {}", key, id);
                }
            }
        }
    }

    #[test]
    fn undoing_out_of_order_never_breaks_a_design(edits in testing::edits(16), order in proptest::collection::vec(any::<(prop::sample::Index, bool)>(), 1..16)) {
        let (mut doc, mut done) = play_all(&boxes(), &edits);
        for (index, always) in order {
            if done.is_empty() {
                break;
            }
            let delta = done.remove(index.index(done.len())).reversed();
            let applied = delta.apply(&doc, if always { Removing::Always } else { Removing::IfUntouched });
            if let Err(broken) = applied.doc.check() {
                prop_assert!(false, "{}", broken.0);
            }
            doc = applied.doc;
        }
    }

    #[test]
    fn saving_and_opening_after_edits_changes_nothing(edits in testing::edits(16)) {
        let (doc, _) = play_all(&boxes(), &edits);
        let reading = zoba_file::read(&zoba_file::write(&doc.to_file(|_| true))).expect("a design");
        prop_assert_eq!(&reading.problems, &[]);
        prop_assert_eq!(Document::from_file(reading.file), doc);
    }
}

#[test]
fn a_later_key_in_a_use_outlives_edits() {
    let written = concat!(
        r#"{"zob":1,"id":"k7q2mx4a","name":"Later"}"#,
        "\n",
        r#"{"page":"p1scrn00","name":"Screens"}"#,
        "\n",
        r#"{"layer":"b1llrow2","in":"p1scrn00","type":"frame","component":true}"#,
        "\n",
        r#"{"layer":"t1tle567","in":"b1llrow2","type":"text","text":"Bill"}"#,
        "\n",
        r#"{"layer":"r3nt8901","in":"p1scrn00","type":"use","of":"b1llrow2","override":{"t1tle567":{"text":"Rent","later":{"to":"back"}}}}"#,
        "\n",
    );
    let reading = zoba_file::read(written).expect("a design");
    assert_eq!(reading.problems, []);
    let doc = Document::from_file(reading.file);
    let part = |doc: &Document| {
        let line = doc.layer(id("r3nt8901")).expect("a use").to_json();
        line["override"]["t1tle567"].clone()
    };
    let (after, delta) = edit(&doc, update("r3nt8901/t1tle567", json!({"text": "Gas"})));
    assert_eq!(
        part(&after),
        json!({"text": "Gas", "later": {"to": "back"}})
    );
    let before = undo(delta, &after, Removing::Always).doc;
    assert_eq!(zoba_file::write(&before.to_file(|_| true)), written);
}

#[test]
fn says_what_it_holds() {
    let doc = design(&[json!({"id": "a0000001", "type": "frame", "name": "A"})]);
    let mut draft = Draft::new(&doc);
    let asset = draft.add_asset(zoba_file::Asset::text("a.js", "text/javascript", "//"));
    draft
        .insert_json(
            &path("a0000001"),
            At::End,
            &json!({"id": "b0000001", "type": "rect"}),
        )
        .expect("a rect");
    let first = zoba_file::Reply {
        by: "Ada".into(),
        agent: false,
        at: "2026-12-23T10:00:00Z".into(),
        text: "Hi".into(),
    };
    let comment = draft
        .add_comment(crate::NewComment {
            on: id("a0000001"),
            x: 0.0,
            y: 0.0,
            first,
        })
        .expect("a comment");
    let delta = draft.finish().1;
    assert_eq!(
        delta.assets().map(|(id, _)| id.clone()).collect::<Vec<_>>(),
        [asset]
    );
    assert_eq!(
        delta.comments().map(|(id, _)| id).collect::<Vec<_>>(),
        [comment]
    );
    assert_eq!(
        delta
            .children()
            .map(|(path, _)| path.to_string())
            .collect::<Vec<_>>(),
        ["a0000001"]
    );
    assert!(!delta.changes_lists());
    let mut draft = Draft::new(&doc);
    draft.rename("Other");
    assert!(draft.finish().1.changes_lists());
}

#[test]
fn undoing_keeps_what_others_set_since() {
    let doc = design(&[
        json!({"id": "r0w00001", "type": "frame", "name": "Row", "component": true, "props": {"label": "Label", "note": "Note"}, "children": [{"type": "text", "name": "Label"}, {"type": "text", "name": "Note"}]}),
        json!({"id": "use00001", "type": "use", "of": "Row", "set": {"label": "a"}}),
    ]);
    let change = |doc: &Document, keys: Json| {
        let mut draft = Draft::new(doc);
        draft
            .update(&path("use00001"), &map(&keys))
            .expect("a change");
        draft.finish()
    };
    let mut themed = Draft::new(&doc);
    themed
        .set_axes(&map(
            &json!({"mode": ["light", "dark"], "size": ["md", "lg"]}),
        ))
        .expect("axes");
    let doc = themed.finish().0;
    let (mine, delta) = change(
        &doc,
        json!({"set": {"label": "b"}, "theme": {"mode": "dark"}}),
    );
    let (theirs, _) = change(
        &mine,
        json!({"set": {"note": "c"}, "theme": {"mode": "dark", "size": "lg"}}),
    );
    let undone = delta.clone().reversed().apply(&theirs, Removing::Always);
    let layer = undone.doc.layer(id("use00001")).expect("the use");
    assert_eq!(
        layer.get(Key::Set).map(Value::to_json),
        Some(json!({"label": "a", "note": "c"}))
    );
    assert_eq!(
        layer.get(Key::Theme).map(Value::to_json),
        Some(json!({"size": "lg"}))
    );
    assert_eq!(undone.kept, []);
    let (clashing, _) = change(
        &mine,
        json!({"set": {"label": "d"}, "theme": {"mode": "light"}}),
    );
    let kept = delta.reversed().apply(&clashing, Removing::Always).kept;
    assert_eq!(
        kept.iter().map(ToString::to_string).collect::<Vec<_>>(),
        ["`set` of layer use00001", "`theme` of layer use00001"]
    );
}

#[test]
fn undoing_a_comment_keeps_the_answers() {
    let doc = design(&[
        json!({"id": "a0000001", "type": "frame"}),
        json!({"id": "b0000001", "type": "frame"}),
    ]);
    let reply = |text: &str, at: &str| zoba_file::Reply {
        by: "Ada".into(),
        agent: false,
        at: format!("2026-12-23T{at}:00Z").into(),
        text: text.into(),
    };
    let mut draft = Draft::new(&doc);
    let comment = draft
        .add_comment(crate::NewComment {
            on: id("a0000001"),
            x: 1.0,
            y: 1.0,
            first: reply("Hi", "10:00"),
        })
        .expect("a comment");
    let doc = draft.finish().0;
    let mut draft = Draft::new(&doc);
    draft
        .move_comment(comment, id("b0000001"), 5.0, 5.0)
        .expect("a move");
    draft.reword(comment, "Hello").expect("a change");
    draft
        .reply(comment, reply("mine", "11:00"))
        .expect("an answer");
    let (moved, delta) = draft.finish();
    let mut draft = Draft::new(&moved);
    draft
        .reply(comment, reply("theirs", "10:30"))
        .expect("an answer");
    let answered = draft.finish().0;
    let undone = delta.reversed().apply(&answered, Removing::Always).doc;
    let now = undone.comment(comment).expect("it");
    assert_eq!(
        (now.on, &*now.first.text, now.replies.len()),
        (id("a0000001"), "Hi", 1)
    );
    assert_eq!(&*now.replies[0].text, "theirs");
}

#[test]
fn names_what_was_kept() {
    let kept = [
        Kept::Key(id("a0000001"), Key::Fill),
        Kept::Layer(id("a0000001")),
        Kept::Page(id("a0000001")),
        Kept::Comment(id("a0000001")),
        Kept::Var("ink".into()),
        Kept::Axis("mode".into()),
        Kept::Library("kit".into()),
        Kept::Name,
    ];
    let words: Vec<String> = kept.iter().map(ToString::to_string).collect();
    assert_eq!(
        words,
        [
            "`fill` of layer a0000001",
            "layer a0000001",
            "page a0000001",
            "comment a0000001",
            "variable `ink`",
            "axis `mode`",
            "library `kit`",
            "the design's name"
        ]
    );
}
