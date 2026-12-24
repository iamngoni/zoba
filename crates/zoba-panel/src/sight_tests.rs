//
//  Zoba
//  sight_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use serde_json::{Value as Json, json};
use zoba_doc::{
    At, Draft, EditError, NewComment, Users,
    testing::{PAGE, design, map, path},
};
use zoba_file::Reply;
use zoba_view::Views;

use super::*;
use crate::testing::studio;

fn id(own: &str) -> Id {
    own.parse().unwrap()
}

/// A screen with a title and a card with a button in it.
fn screen(name: &str, x: f64) -> Json {
    let own = |part: &str| format!("{part}{name}");
    json!({"id": own("scre"), "type": "frame", "x": x, "w": 200, "h": 300, "fill": "#FFFFFF", "children": [
        {"id": own("titl"), "type": "rect", "x": 10, "y": 20, "w": 100, "h": 20},
        {"id": own("card"), "type": "frame", "x": 10, "y": 60, "w": 180, "h": 80, "children": [
            {"id": own("butt"), "type": "rect", "x": 10, "y": 10, "w": 50, "h": 20},
            {"id": own("icon"), "type": "rect", "x": 100, "y": 10, "w": 20, "h": 20},
        ]},
    ]})
}

/// Looks at what a change did.
fn seen(
    doc: &Document,
    looked_at: Id,
    change: impl FnOnce(&mut Draft) -> Result<(), EditError>,
) -> (Option<Sight>, Document) {
    let mut draft = Draft::new(doc);
    change(&mut draft).unwrap();
    let after = draft.finish().0;
    let views = Views::new(&studio());
    let (before, now) = (views.of(doc), views.of(&after));
    (sight(&before, &now, looked_at), after)
}

fn screens(names: &[&str]) -> Document {
    let all = names.iter().zip([0.0, 300.0, 600.0, 900.0, 1200.0]);
    let all: Vec<Json> = all.map(|(name, x)| screen(name, x)).collect();
    design(&all)
}

/// What is seen without the margin around it.
fn within(sight: &Sight) -> Rect {
    sight.area.grown(-sight.margin)
}

/// The boxes of what was changed, before and after.
fn boxes(sight: &Sight) -> [Vec<Rect>; 2] {
    [0, 1].map(|at| sight.marks[at].iter().map(|own| own.area).collect())
}

#[test]
fn a_change_is_seen_on_its_screen_with_a_mark_around_it() {
    let doc = screens(&["aaaa", "bbbb"]);
    let (sight, _) = seen(&doc, id(PAGE), |draft| {
        draft.update(&path("buttbbbb"), &map(&json!({"w": 60})))
    });
    let sight = sight.unwrap();
    assert_eq!((sight.page, &sight.tops), (id(PAGE), &vec![id("screbbbb")]));
    assert_eq!(within(&sight), Rect::new(300.0, 0.0, 200.0, 300.0));
    let [before, after] = boxes(&sight);
    assert_eq!(before, [Rect::new(320.0, 70.0, 50.0, 20.0)]);
    assert_eq!(after, [Rect::new(320.0, 70.0, 60.0, 20.0)]);
    assert_eq!(sight.is_there, [true, true]);
}

#[test]
fn marks_are_around_the_outermost_layers() {
    let doc = screens(&["aaaa"]);
    let (sight, after) = seen(&doc, id(PAGE), |draft| {
        draft.update(&path("cardaaaa"), &map(&json!({"radius": 8})))?;
        draft.update(&path("buttaaaa"), &map(&json!({"w": 60})))?;
        draft.remove(&path("titlaaaa"), Users::Refuse)?;
        let note = json!({"id": "neweaaaa", "type": "rect", "x": 0, "y": 200, "w": 9, "h": 9});
        draft
            .insert_json(&path("screaaaa"), At::End, &note)
            .map(drop)
    });
    let card = Rect::new(10.0, 60.0, 180.0, 80.0);
    let sight = sight.unwrap();
    let marks = boxes(&sight);
    assert_eq!(marks[0], [card, Rect::new(10.0, 20.0, 100.0, 20.0)]);
    assert_eq!(marks[1], [card, Rect::new(0.0, 200.0, 9.0, 9.0)]);
    // They are as round as what they are around.
    let radius = [0, 1].map(|side: usize| sight.marks[side][0].radius);
    assert_eq!(radius.map(f64::round), [0.0, 8.0]);
    // When only the order is another, that is about what they are in.
    let (sight, _) = seen(&after, id(PAGE), |draft| {
        draft.move_to(&path("iconaaaa"), &path("cardaaaa"), At::Start)
    });
    assert_eq!(boxes(&sight.unwrap()), [vec![card], vec![card]]);
}

#[test]
fn a_screen_that_is_new_or_gone_is_there_only_once() {
    let doc = screens(&["aaaa"]);
    let (sight, after) = seen(&doc, id(PAGE), |draft| {
        let page = path(PAGE);
        draft
            .insert_json(&page, At::End, &screen("bbbb", 300.0))
            .map(drop)
    });
    let sight = sight.unwrap();
    assert_eq!(
        (sight.is_there, &sight.tops),
        ([false, true], &vec![id("screbbbb")])
    );
    let (sight, _) = seen(&after, id(PAGE), |draft| {
        draft.remove(&path("screbbbb"), Users::Refuse)
    });
    let sight = sight.unwrap();
    assert_eq!(sight.is_there, [true, false]);
    assert_eq!(within(&sight), Rect::new(300.0, 0.0, 200.0, 300.0));
}

#[test]
fn both_places_of_what_was_moved_are_seen_and_all_around_them() {
    let doc = screens(&["aaaa", "bbbb"]);
    let (sight, _) = seen(&doc, id(PAGE), |draft| {
        draft.update(&path("screbbbb"), &map(&json!({"y": 400})))
    });
    let sight = sight.unwrap();
    assert_eq!(within(&sight), Rect::new(0.0, 0.0, 500.0, 700.0));
    let [before, after] = boxes(&sight);
    assert_eq!(before, [Rect::new(300.0, 0.0, 200.0, 300.0)]);
    assert_eq!(after, [Rect::new(300.0, 400.0, 200.0, 300.0)]);
}

#[test]
fn many_screens_are_seen_as_the_whole_page() {
    let names = ["aaaa", "bbbb", "cccc", "dddd", "eeee"];
    let doc = screens(&names);
    let recolor = |count: usize| {
        let (sight, _) = seen(&doc, id(PAGE), |draft| {
            for name in &names[..count] {
                let own = path(&format!("scre{name}"));
                draft.update(&own, &map(&json!({"fill": "#EEEEEE"})))?;
            }
            Ok(())
        });
        sight.unwrap()
    };
    assert_eq!(recolor(3).tops.len(), 3);
    let all = recolor(4);
    assert_eq!((all.tops.len(), all.marks[1].len()), (5, 4));
    assert!(all.area.w > 1400.0);
}

#[test]
fn a_variable_is_seen_on_the_screens_that_use_it() {
    let doc = screens(&["aaaa", "bbbb"]);
    let mut draft = Draft::new(&doc);
    draft
        .set_vars(&map(&json!({"ink": "#111111", "size": 4})))
        .unwrap();
    draft
        .update(&path("cardbbbb"), &map(&json!({"fill": "$ink"})))
        .unwrap();
    let doc = draft.finish().0;
    let (sight, _) = seen(&doc, id(PAGE), |draft| {
        draft.set_vars(&map(&json!({"ink": "#222222"}))).map(drop)
    });
    let sight = sight.unwrap();
    assert_eq!(sight.tops, [id("screbbbb")]);
    assert_eq!((&sight.marks[1].len(), sight.is_there), (&0, [true, true]));
    // One that nothing uses is seen nowhere, so this is just the page.
    let (sight, _) = seen(&doc, id(PAGE), |draft| {
        draft.set_vars(&map(&json!({"size": 8}))).map(drop)
    });
    assert_eq!(sight.unwrap().tops.len(), 2);
}

#[test]
fn the_page_is_the_one_with_most_of_it() {
    let doc = screens(&["aaaa"]);
    let mut draft = Draft::new(&doc);
    let other = draft.add_page("Other", None);
    for (name, x) in [("bbbb", 0.0), ("cccc", 300.0)] {
        let own = screen(name, x);
        draft.insert_json(&other.into(), At::End, &own).unwrap();
    }
    let doc = draft.finish().0;
    let (sight, _) = seen(&doc, id(PAGE), |draft| {
        for own in ["screaaaa", "screbbbb", "screcccc"] {
            draft.update(&path(own), &map(&json!({"fill": "#EEEEEE"})))?;
        }
        Ok(())
    });
    let sight = sight.unwrap();
    assert_eq!((sight.page, sight.marks[1].len()), (other, 2));
    // With as many on both, it is the one somebody looks at.
    let (sight, _) = seen(&doc, other, |draft| {
        for own in ["screaaaa", "screbbbb"] {
            draft.update(&path(own), &map(&json!({"fill": "#EEEEEE"})))?;
        }
        Ok(())
    });
    assert_eq!(sight.unwrap().page, other);
    // What is about a page itself is seen there.
    let (sight, _) = seen(&doc, id(PAGE), |draft| {
        draft.update_page(other, &map(&json!({"background": "#222222"})))
    });
    let sight = sight.unwrap();
    assert_eq!((sight.page, sight.is_there), (other, [true, true]));
    let (sight, _) = seen(&doc, other, |draft| draft.remove_page(other, Users::Refuse));
    let sight = sight.unwrap();
    assert_eq!((sight.page, sight.is_there), (other, [true, false]));
}

#[test]
fn a_comment_is_seen_where_it_is() {
    let doc = screens(&["aaaa", "bbbb"]);
    let (sight, _) = seen(&doc, id(PAGE), |draft| {
        let first = Reply {
            by: "You".into(),
            agent: false,
            at: "2026-12-24T12:00:00Z".into(),
            text: "Bigger?".into(),
        };
        let new = NewComment {
            on: id("cardbbbb"),
            x: 1.0,
            y: 1.0,
            first,
        };
        draft.add_comment(new).map(drop)
    });
    let sight = sight.unwrap();
    assert_eq!(sight.tops, [id("screbbbb")]);
    assert_eq!(boxes(&sight)[1], [Rect::new(310.0, 60.0, 180.0, 80.0)]);
}

#[test]
fn what_is_put_into_a_use_is_marked_there() {
    let button = json!({"id": "button01", "type": "frame", "component": true, "x": 500, "w": 100, "h": 40,
        "children": [{"id": "label001", "type": "rect", "x": 10, "y": 10, "w": 30, "h": 20}]});
    let usage = json!({"id": "use00001", "type": "use", "of": "button01", "x": 0, "y": 0});
    let doc = design(&[button, usage]);
    let (sight, after) = seen(&doc, id(PAGE), |draft| {
        let star = json!({"id": "star0001", "type": "rect", "w": 30, "h": 30});
        let part = path("use00001/label001");
        draft.replace_json(&part, &star).map(drop)
    });
    let sight = sight.unwrap();
    assert_eq!(sight.tops, [id("use00001")]);
    let mark = Rect::new(10.0, 10.0, 30.0, 30.0);
    assert_eq!(
        boxes(&sight)[1],
        [mark],
        "{:?}",
        after.layer(id("star0001"))
    );
}

#[test]
fn nothing_can_be_seen_on_an_empty_page() {
    let doc = design(&[]);
    let views = Views::new(&studio());
    let view = views.of(&doc);
    assert_eq!(sight(&view, &view, id(PAGE)), None);
    // The first version there is has nothing before it.
    let view = views.of(&screens(&["aaaa"]));
    let own = sight(&view, &view, id("n0b0dy01")).unwrap();
    assert_eq!(own.is_there, [false, true]);
    assert_eq!((own.page, own.tops.len()), (id(PAGE), 1));
}
