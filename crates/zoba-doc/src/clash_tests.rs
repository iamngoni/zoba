//
//  Zoba
//  clash_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for noticing that a change would undo somebody else's.

use proptest::prelude::*;
use serde_json::{Value as Json, json};
use zoba_file::Reply;

use super::*;
use crate::{
    At, Draft, NewComment, Users,
    testing::{PAGE, design, edits, id, map, path, play},
};

fn edit(doc: &Document, edit: impl FnOnce(&mut Draft)) -> (Document, Delta) {
    let mut draft = Draft::new(doc);
    edit(&mut draft);
    draft.finish()
}

fn update(doc: &Document, layer: &str, keys: &Json) -> (Document, Delta) {
    edit(doc, |draft| {
        draft
            .update(&path(layer), &map(keys))
            .expect("a change that can be made");
    })
}

fn card() -> Document {
    design(&[
        json!({"id": "card0001", "type": "frame", "x": 0, "fill": "#FF0000", "children": [
            {"id": "t1tle001", "type": "text", "text": "Rent"},
            {"id": "am0unt01", "type": "text", "text": "$450.00"},
        ]}),
        json!({"id": "0ther001", "type": "frame"}),
    ])
}

#[test]
fn nothing_is_lost_when_nobody_changed_anything() {
    let seen = card();
    let (_, mine) = update(&seen, "card0001", &json!({"fill": "#00FF00"}));
    assert_eq!(mine.overwrites(&seen), []);
}

#[test]
fn a_key_somebody_changed_is_noticed_and_others_are_not() {
    let seen = card();
    let (now, _) = update(&seen, "card0001", &json!({"fill": "#0000FF"}));
    let clash = [Wrote::Key(id("card0001"), Key::Fill)];
    let (_, mine) = update(&now, "card0001", &json!({"fill": "#00FF00", "x": 40}));
    assert_eq!(mine.overwrites(&seen), clash);
    // Writing what it remembers undoes their change just as much.
    let (_, mine) = update(&now, "card0001", &json!({"fill": "#FF0000"}));
    assert_eq!(mine.overwrites(&seen), clash);
    // Writing what is there already changes nothing.
    let (_, mine) = update(&now, "card0001", &json!({"fill": "#0000FF", "x": 40}));
    assert_eq!(mine.overwrites(&seen), []);
    // Once it has looked, it may.
    let (_, mine) = update(&now, "card0001", &json!({"fill": "#00FF00"}));
    assert_eq!(mine.overwrites(&now), []);
}

#[test]
fn removing_what_somebody_worked_in_is_noticed() {
    let seen = card();
    let remove = |now: &Document, layer: &str| {
        let (_, mine) = edit(now, |draft| {
            draft
                .remove(&path(layer), Users::Refuse)
                .expect("a layer that can go");
        });
        mine.overwrites(&seen)
    };
    assert_eq!(remove(&seen, "card0001"), []);
    let (now, _) = update(&seen, "t1tle001", &json!({"text": "Rent, January"}));
    let clash = [Wrote::Removed(id("card0001"))];
    assert_eq!(remove(&now, "card0001"), clash);
    assert_eq!(remove(&now, "am0unt01"), []);
    // Something new inside is theirs too.
    let (now, _) = edit(&seen, |draft| {
        draft
            .insert_json(
                &path("card0001"),
                At::End,
                &json!({"type": "icon", "icon": "house"}),
            )
            .expect("an icon");
    });
    assert_eq!(remove(&now, "card0001"), clash);
    assert_eq!(remove(&now, "0ther001"), []);
}

#[test]
fn moving_what_somebody_moved_is_noticed() {
    let seen = card();
    let moved = |doc: &Document, layer: &str, to: &str| {
        edit(doc, |draft| {
            draft
                .move_to(&path(layer), &path(to), At::End)
                .expect("a layer that can move");
        })
    };
    let (now, _) = moved(&seen, "t1tle001", "0ther001");
    let (_, mine) = moved(&now, "t1tle001", PAGE);
    assert_eq!(mine.overwrites(&seen), [Wrote::Place(id("t1tle001"))]);
    let (_, mine) = moved(&now, "am0unt01", "0ther001");
    assert_eq!(mine.overwrites(&seen), []);
}

#[test]
fn what_is_new_can_be_added_to() {
    let seen = card();
    let (now, _) = edit(&seen, |draft| {
        draft
            .insert_json(
                &path(PAGE),
                At::End,
                &json!({"id": "her00001", "type": "frame", "fill": "#FFFFFF"}),
            )
            .expect("a frame");
    });
    let (_, mine) = edit(&now, |draft| {
        draft
            .insert_json(&path("her00001"), At::End, &json!({"type": "rect"}))
            .expect("a rect");
        draft
            .update(&path("her00001"), &map(&json!({"gap": 12})))
            .expect("a gap");
    });
    assert_eq!(mine.overwrites(&seen), []);
    let (_, mine) = update(&now, "her00001", &json!({"fill": "#000000"}));
    assert_eq!(
        mine.overwrites(&seen),
        [Wrote::Key(id("her00001"), Key::Fill)]
    );
}

#[test]
fn choices_in_one_value_are_looked_at_one_by_one() {
    let seen = design(&[
        json!({"id": "r0w00001", "type": "frame", "component": true, "props": {"label": "la0el001", "sum": "sum00001"}, "children": [
            {"id": "la0el001", "type": "text", "text": "Label"},
            {"id": "sum00001", "type": "text", "text": "$0.00"},
        ]}),
        json!({"id": "use00001", "type": "use", "of": "r0w00001", "set": {"label": "Rent", "sum": "$450.00"}}),
    ]);
    let (now, _) = update(
        &seen,
        "use00001",
        &json!({"set": {"label": "Rent, January"}}),
    );
    let (_, mine) = update(&now, "use00001", &json!({"set": {"sum": "$460.00"}}));
    assert_eq!(mine.overwrites(&seen), []);
    let (_, mine) = update(&now, "use00001", &json!({"set": {"label": "Rent"}}));
    assert_eq!(
        mine.overwrites(&seen),
        [Wrote::Key(id("use00001"), Key::Set)]
    );

    // The same goes for what a use changes about its parts.
    let (now, _) = update(&seen, "use00001/la0el001", &json!({"fill": "#FF0000"}));
    let (_, mine) = update(
        &now,
        "use00001/la0el001",
        &json!({"opacity": 0.5, "fill": "#FF0000"}),
    );
    assert_eq!(mine.overwrites(&seen), []);
    let (_, mine) = update(&now, "use00001/sum00001", &json!({"fill": "#00FF00"}));
    assert_eq!(mine.overwrites(&seen), []);
    let (_, mine) = update(&now, "use00001/la0el001", &json!({"fill": "#00FF00"}));
    assert_eq!(
        mine.overwrites(&seen),
        [Wrote::Key(id("use00001"), Key::Override)]
    );
    // And for its themes.
    let (seen, _) = edit(&seen, |draft| {
        let axes = json!({"mode": ["light", "dark"], "size": ["small", "large"]});
        draft.set_axes(&map(&axes)).expect("axes");
    });
    let (now, _) = update(&seen, "use00001", &json!({"theme": {"mode": "dark"}}));
    let (_, mine) = update(
        &now,
        "use00001",
        &json!({"theme": {"mode": "dark", "size": "large"}}),
    );
    assert_eq!(mine.overwrites(&seen), []);
    let (_, mine) = update(&now, "use00001", &json!({"theme": {"mode": "light"}}));
    assert_eq!(
        mine.overwrites(&seen),
        [Wrote::Key(id("use00001"), Key::Theme)]
    );
    // A value that is something else altogether has no choices to look at.
    let gradient = json!({"fill": {"paint": "linear", "stops": [["#000000", 0], ["#FFFFFF", 1]]}});
    let (now, _) = update(&seen, "la0el001", &gradient);
    let (_, mine) = update(&now, "la0el001", &json!({"fill": "#00FF00"}));
    assert_eq!(
        mine.overwrites(&seen),
        [Wrote::Key(id("la0el001"), Key::Fill)]
    );
}

#[test]
fn lists_and_comments_count_too() {
    let reply = |text: &str| Reply {
        by: "Ngoni".into(),
        agent: false,
        at: "2026-12-23T10:00:00Z".into(),
        text: text.into(),
    };
    let mut comment = None;
    let (seen, _) = edit(&card(), |draft| {
        draft
            .set_vars(&map(&json!({"ink": "#000000", "gap": 8})))
            .expect("variables");
        draft
            .set_axes(&map(&json!({"mode": ["light", "dark"]})))
            .expect("an axis");
        draft.add_library("kit", "kit.zob").expect("a library");
        comment = Some(
            draft
                .add_comment(NewComment {
                    on: id("card0001"),
                    x: 0.0,
                    y: 0.0,
                    first: reply("Too red"),
                })
                .expect("a comment"),
        );
    });
    let comment = comment.expect("a comment");
    let (now, _) = edit(&seen, |draft| {
        draft
            .set_vars(&map(&json!({"ink": "#111111", "new": 1})))
            .expect("variables");
        draft
            .set_axes(&map(&json!({"mode": ["light", "dark", "dim"]})))
            .expect("an axis");
        draft
            .update(&path(PAGE), &map(&json!({"name": "Home"})))
            .expect("a name");
        draft.rename("Bills");
        draft
            .reply(comment, reply("Still too red"))
            .expect("an answer");
    });
    let theirs = Delta::between(&seen, &now);
    assert_eq!(theirs.overwrites(&seen), []);
    // Taking it all back undoes all of it, and what they made is theirs.
    let mut back = theirs.reversed().overwrites(&seen);
    back.sort();
    assert_eq!(
        back,
        [
            Wrote::Name,
            Wrote::Axis("mode".into()),
            Wrote::Var("ink".into()),
            Wrote::Var("new".into()),
            Wrote::Page(id(PAGE)),
        ]
    );
    let (_, mine) = edit(&now, |draft| {
        draft
            .set_vars(&map(&json!({"gap": 12})))
            .expect("a variable");
        draft
            .remove_library("kit", Users::Refuse)
            .expect("a library");
    });
    assert_eq!(mine.overwrites(&seen), []);
    // An answer nobody has read yet isn't thrown away.
    let (_, mine) = edit(&now, |draft| {
        draft.remove_comment(comment).expect("a comment");
    });
    assert_eq!(mine.overwrites(&seen), [Wrote::Comment(comment)]);
    assert_eq!(mine.overwrites(&now), []);
}

#[test]
fn tells_who_wrote_something() {
    let seen = card();
    let (now, theirs) = edit(&seen, |draft| {
        draft
            .update(&path("card0001"), &map(&json!({"fill": "#0000FF"})))
            .expect("a fill");
        draft
            .move_to(&path("t1tle001"), &path("0ther001"), At::End)
            .expect("a move");
        draft
            .insert_json(
                &path(PAGE),
                At::End,
                &json!({"id": "new00001", "type": "rect", "x": 4}),
            )
            .expect("a rect");
        draft
            .set_vars(&map(&json!({"ink": "#000000"})))
            .expect("a variable");
        draft
            .set_axes(&map(&json!({"mode": ["light", "dark"]})))
            .expect("an axis");
        draft.add_library("kit", "kit.zob").expect("a library");
        draft
            .update(&path(PAGE), &map(&json!({"name": "Home"})))
            .expect("a name");
        draft.rename("Bills");
    });
    let did = [
        Wrote::Name,
        Wrote::Library("kit".into()),
        Wrote::Axis("mode".into()),
        Wrote::Var("ink".into()),
        Wrote::Page(id(PAGE)),
        Wrote::Key(id("card0001"), Key::Fill),
        Wrote::Key(id("new00001"), Key::X),
        Wrote::Place(id("t1tle001")),
        Wrote::Place(id("new00001")),
        Wrote::Removed(id("card0001")),
    ];
    let did_not = [
        Wrote::Library("other".into()),
        Wrote::Axis("size".into()),
        Wrote::Var("gap".into()),
        Wrote::Page(id("page0002")),
        Wrote::Key(id("card0001"), Key::X),
        Wrote::Key(id("new00001"), Key::Fill),
        Wrote::Key(id("am0unt01"), Key::Fill),
        Wrote::Place(id("card0001")),
        Wrote::Removed(id("am0unt01")),
        Wrote::Comment(id("c0mment1")),
    ];
    for what in &did {
        assert!(theirs.wrote(what), "{what}");
    }
    for what in &did_not {
        assert!(!theirs.wrote(what), "{what}");
        assert!(!Delta::between(&now, &now).wrote(what), "{what}");
    }
}

#[test]
fn says_what_it_was() {
    let layer = id("card0001");
    for (wrote, words) in [
        (Wrote::Name, "the design's name"),
        (Wrote::Library("kit".into()), "library `kit`"),
        (Wrote::Axis("mode".into()), "axis `mode`"),
        (Wrote::Var("ink".into()), "variable `ink`"),
        (Wrote::Page(layer), "page card0001"),
        (Wrote::Key(layer, Key::Fill), "`fill` of layer card0001"),
        (Wrote::Place(layer), "the place of layer card0001"),
        (Wrote::Removed(layer), "layer card0001, which it removes"),
        (Wrote::Comment(layer), "comment card0001"),
    ] {
        assert_eq!(wrote.to_string(), words);
    }
}

fn play_all(start: &Document, all: &[crate::testing::Edit], seed: u64) -> Document {
    let mut doc = start.clone();
    for (at, edit) in all.iter().enumerate() {
        if let Some((next, _)) = play(&doc, edit, seed + at as u64) {
            doc = next;
        }
    }
    doc
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 512,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0x20B4),
        ..ProptestConfig::default()
    })]

    /// The promise agents are held to: an edit that writes over nothing
    /// leaves everything somebody else did in place.
    #[test]
    fn what_is_allowed_never_undoes_anybodys_work(
        first in edits(12),
        theirs in edits(4),
        mine in edits(3),
    ) {
        let seen = play_all(&card(), &first, 1_000);
        let now = play_all(&seen, &theirs, 2_000);
        let after = play_all(&now, &mine, 3_000);
        let change = Delta::between(&now, &after);
        prop_assert_eq!(change.overwrites(&now), []);
        if !change.overwrites(&seen).is_empty() {
            return Ok(());
        }
        for (layer, change) in Delta::between(&seen, &now).layers() {
            let Some(theirs) = &change.after else {
                continue;
            };
            let Some(left) = after.layer(layer) else {
                return Err(TestCaseError::fail(format!("{layer} is gone")));
            };
            let empty = Layer::new(layer, theirs.parent.clone(), theirs.kind.clone());
            let before = change.before.as_deref().unwrap_or(&empty);
            for key in changed_keys(before, theirs) {
                let kept = !rewrites(theirs.get(key), left.get(key), before.get(key));
                prop_assert!(kept, "{} of {}", key, layer);
            }
        }
        for name in Delta::between(&seen, &now).vars() {
            if let Some(theirs) = now.var(&name) {
                prop_assert_eq!(after.var(&name), Some(theirs));
            }
        }
    }
}
