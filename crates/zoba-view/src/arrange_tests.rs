//
//  Zoba
//  arrange_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for moving layers around.

use std::collections::BTreeMap;

use proptest::{prelude::*, test_runner::RngSeed};
use serde_json::{Value as Json, json};
use zoba_doc::{
    Document,
    testing::{PAGE, design, id, map, path},
};

use super::*;
use crate::testing::studio;

fn views() -> Views {
    Views::new(&studio())
}

/// The upright boxes of layers on the page, by ID.
fn boxes(doc: &Document) -> BTreeMap<String, [f64; 4]> {
    let view = views().of(doc);
    let mut all = BTreeMap::new();
    for page in doc.pages() {
        for laid in view.page(page.id) {
            laid.walk(&mut |placed| {
                let rect = placed.bounds();
                let near = |value: f64| (value * 100.0).round() / 100.0 + 0.0;
                let rect = [rect.x, rect.y, rect.w, rect.h].map(near);
                all.insert(placed.node.path.to_string(), rect);
                true
            });
        }
    }
    all
}

fn paths(ids: &[&str]) -> Vec<Path> {
    ids.iter().map(|id| path(id)).collect()
}

/// What a design is after a change, or why it can't be made.
fn after(
    doc: &Document,
    change: impl FnOnce(&Views, &mut Draft) -> Result<(), EditError>,
) -> Result<Document, String> {
    let mut draft = Draft::new(doc);
    change(&views(), &mut draft).map_err(|error| error.to_string())?;
    Ok(draft.finish().0)
}

fn rect(id: &str, [x, y, w, h]: [i32; 4]) -> Json {
    json!({"id": id, "type": "rect", "x": x, "y": y, "w": w, "h": h, "fill": "#17231F"})
}

/// Three boxes on a screen, in no order.
fn screen() -> Document {
    design(&[json!({
        "id": "screen01", "type": "frame", "name": "Home", "x": 100, "y": 50, "w": 300, "h": 200,
        "children": [
            rect("box00002", [90, 20, 40, 20]),
            rect("box00001", [10, 10, 60, 40]),
            rect("box00003", [160, 15, 20, 30]),
        ],
    })])
}

#[test]
fn layers_stay_where_they_are_when_a_frame_goes_around_them() {
    let doc = screen();
    let now = boxes(&doc);
    for layer in [json!({}), json!({"type": "group", "name": "Boxes"})] {
        let mut new = None;
        let doc = after(&doc, |views, draft| {
            let all = paths(&["box00003", "box00001"]);
            new = Some(views.wrap(draft, &all, &map(&layer))?);
            Ok(())
        });
        let (doc, new) = (doc.unwrap(), new.unwrap());
        let then = boxes(&doc);
        for id in ["box00001", "box00002", "box00003"] {
            let find = |all: &BTreeMap<String, [f64; 4]>| {
                let mut found = all.iter().filter(|(path, _)| path.ends_with(id));
                *found.next().unwrap().1
            };
            assert_eq!(find(&now), find(&then), "{id} moved into {layer}");
        }
        assert_eq!(then[&new.to_string()], [110.0, 60.0, 170.0, 40.0]);
        // It goes over the highest of them, and keeps their order.
        assert_eq!(
            doc.children(&path("screen01")),
            [id("box00002"), new],
            "{layer}"
        );
        assert_eq!(
            doc.children(&new.into()),
            [id("box00001"), id("box00003")],
            "{layer}"
        );
    }
}

#[test]
fn a_row_around_layers_places_them_as_they_stood() {
    let doc = screen();
    let now = boxes(&doc);
    let mut new = None;
    let doc = after(&doc, |views, draft| {
        let all = paths(&["box00003", "box00001", "box00002"]);
        let layer = map(&json!({"layout": "row", "name": "Row"}));
        new = Some(views.wrap(draft, &all, &layer)?);
        Ok(())
    });
    let (doc, new) = (doc.unwrap(), new.unwrap());
    let row = doc.layer(new).unwrap().to_json();
    // The gaps were 20 and 30, and all of their middles were at 30.
    assert_eq!((&row["gap"], &row["align"]), (&json!(30), &json!("center")));
    assert_eq!(
        doc.children(&new.into()),
        [id("box00001"), id("box00002"), id("box00003")]
    );
    let then = boxes(&doc);
    assert_eq!(then["box00001"], now["box00001"]);
    assert_eq!(then["box00002"][1], now["box00002"][1]);
    // Nothing is left of where they were before.
    let first = doc.layer(id("box00001")).unwrap().to_json();
    assert!(!first.contains_key("x") && !first.contains_key("y"));
}

#[test]
fn layers_in_a_column_get_a_frame_in_their_place() {
    let doc = design(&[json!({
        "id": "list0001", "type": "frame", "layout": "column", "gap": 8, "w": 200,
        "children": [
            {"id": "row00001", "type": "rect", "w": "fill", "h": 20, "fill": "#17231F"},
            {"id": "row00002", "type": "rect", "w": "fill", "h": 30, "fill": "#17231F"},
            {"id": "row00003", "type": "rect", "w": 50, "h": 30, "fill": "#17231F"},
        ],
    })]);
    let now = boxes(&doc);
    let mut new = None;
    let doc = after(&doc, |views, draft| {
        let all = paths(&["row00002", "row00001"]);
        new = Some(views.wrap(draft, &all, &map(&json!({"layout": "column"})))?);
        Ok(())
    });
    let (doc, new) = (doc.unwrap(), new.unwrap());
    assert_eq!(doc.children(&path("list0001")), [new, id("row00003")]);
    assert_eq!(doc.children(&new.into()), [id("row00001"), id("row00002")]);
    let mut then = boxes(&doc);
    then.remove(&new.to_string());
    assert_eq!(then, now);
}

#[test]
fn what_is_wrapped_keeps_to_the_side_it_was_placed_from() {
    let doc = design(&[json!({
        "id": "screen01", "type": "frame", "w": 300, "h": 200, "children": [
            {"id": "badge001", "type": "rect", "x": 10, "y": 12, "w": 30, "h": 20,
             "pin": ["right", "bottom"], "fill": "#17231F"},
            {"id": "badge002", "type": "rect", "x": 50, "y": 12, "w": 30, "h": 20,
             "pin": ["right", "top"], "fill": "#17231F"},
        ],
    })]);
    let now = boxes(&doc);
    let mut new = None;
    let doc = after(&doc, |views, draft| {
        let all = paths(&["badge001", "badge002"]);
        new = Some(views.wrap(draft, &all, &JsonMap::new())?);
        Ok(())
    });
    let (doc, new) = (doc.unwrap(), new.unwrap());
    let layer = doc.layer(new).unwrap().to_json();
    // They only agreed about the right.
    assert_eq!(layer["pin"], json!(["right", "top"]));
    assert_eq!((&layer["x"], &layer["y"]), (&json!(10), &json!(12)));
    let mut then = boxes(&doc);
    then.remove(&new.to_string());
    assert_eq!(then, now);
}

#[test]
fn layers_in_different_places_cant_be_wrapped_together() {
    let doc = design(&[
        json!({"id": "card0001", "type": "frame", "name": "Card", "w": 50, "h": 50, "children": [
            rect("inside01", [0, 0, 10, 10]),
        ]}),
        rect("outside1", [0, 80, 10, 10]),
        json!({"id": "hidden01", "type": "rect", "hidden": true, "w": 10, "h": 10}),
        json!({"id": "chip0001", "type": "frame", "name": "Chip", "component": true, "x": 200,
               "children": [rect("dot00001", [0, 0, 8, 8])]}),
        json!({"id": "chipuse1", "type": "use", "of": "chip0001", "x": 300}),
    ]);
    let wrap = |ids: &[&str]| {
        let layer = JsonMap::new();
        after(&doc, |views, draft| {
            views.wrap(draft, &paths(ids), &layer).map(drop)
        })
    };
    let wrong = |ids: &[&str]| wrap(ids).unwrap_err();
    assert_eq!(
        wrong(&["inside01", "outside1"]),
        "rect (inside01) and rect (outside1) aren't in the same frame, so they can't be wrapped \
         together"
    );
    assert_eq!(
        wrong(&["hidden01"]),
        "rect (hidden01) is hidden, so it isn't anywhere"
    );
    assert_eq!(
        wrong(&["chipuse1/dot00001"]),
        "chipuse1/dot00001 is part of a component. Change the component, or detach this use of it"
    );
    assert_eq!(wrong(&[]), "there are no layers to move");
}

#[test]
fn a_frame_can_go_while_what_is_in_it_stays() {
    let doc = design(&[json!({
        "id": "screen01", "type": "frame", "x": 100, "y": 50, "w": 300, "h": 200, "children": [
            {"id": "card0001", "type": "frame", "x": 40, "y": 30, "w": 100, "h": 60, "rotate": 90,
             "children": [
                {"id": "title001", "type": "rect", "x": 10, "y": 5, "w": 40, "h": 10},
                {"id": "wide0001", "type": "rect", "x": 10, "y": 20, "w": "fill", "h": 10,
                 "rotate": 20},
                {"id": "gone0001", "type": "rect", "hidden": true},
             ]},
            rect("after001", [0, 0, 5, 5]),
        ],
    })]);
    let now = boxes(&doc);
    let doc = after(&doc, |views, draft| {
        let left = views.unwrap(draft, &path("card0001"))?;
        assert_eq!(left, ["title001", "wide0001", "gone0001"].map(id));
        Ok(())
    });
    let doc = doc.unwrap();
    let mut then = boxes(&doc);
    then.insert("card0001".into(), now["card0001"]);
    assert_eq!(then, now);
    assert_eq!(
        doc.children(&path("screen01")),
        ["title001", "wide0001", "gone0001", "after001"].map(id)
    );
    let turned = doc.layer(id("wide0001")).unwrap().to_json();
    assert_eq!((&turned["rotate"], &turned["w"]), (&json!(110), &json!(80)));
}

#[test]
fn a_frame_in_a_column_leaves_its_layers_to_the_column() {
    let doc = design(&[json!({
        "id": "list0001", "type": "frame", "layout": "column", "w": 100, "children": [
            {"id": "card0001", "type": "frame", "w": "fill", "children": [
                rect("row00001", [10, 5, 40, 10]),
            ]},
            rect("row00002", [0, 0, 40, 10]),
        ],
    })]);
    let doc = after(&doc, |views, draft| {
        views.unwrap(draft, &path("card0001")).map(drop)
    });
    let doc = doc.unwrap();
    let then = boxes(&doc);
    assert_eq!(then["row00001"], [0.0, 0.0, 40.0, 10.0]);
    assert_eq!(then["row00002"], [0.0, 10.0, 40.0, 10.0]);
}

#[test]
fn some_things_cant_be_unwrapped() {
    let doc = design(&[
        json!({"id": "chip0001", "type": "frame", "name": "Chip", "component": true,
               "children": [json!({"id": "inner001", "type": "frame", "w": 9, "h": 9})]}),
        json!({"id": "chipuse1", "type": "use", "of": "chip0001", "x": 300}),
        json!({"id": "mirror01", "type": "frame", "name": "Back", "flip": "x", "x": 400, "w": 9,
               "h": 9}),
    ]);
    let wrong = |at: &str| {
        after(&doc, |views, draft| {
            views.unwrap(draft, &path(at)).map(drop)
        })
        .unwrap_err()
    };
    assert!(
        wrong("chipuse1").contains("Use `detach`"),
        "{}",
        wrong("chipuse1")
    );
    assert!(wrong("mirror01").contains("is mirrored"));
    assert!(wrong("chipuse1/inner001").contains("part of a component"));
    // The component is in use.
    assert!(wrong("chip0001").contains("use"), "{}", wrong("chip0001"));
}

#[test]
fn a_layer_moves_the_same_way_whatever_side_it_is_placed_from() {
    let sides = [
        json!(["left", "top"]),
        json!(["right", "bottom"]),
        json!(["center", "middle"]),
    ];
    for pin in sides {
        let doc = design(&[json!({
            "id": "screen01", "type": "frame", "w": 300, "h": 200, "children": [
                {"id": "badge001", "type": "rect", "x": 10, "y": 12, "w": 30, "h": 20, "pin": pin},
            ],
        })]);
        let now = boxes(&doc)["badge001"];
        let doc = after(&doc, |views, draft| {
            views.shift(draft, &path("badge001"), (5.0, -3.5))?;
            views.shift(draft, &path("badge001"), (0.0, 0.0))
        });
        let [x, y, w, h] = boxes(&doc.unwrap())["badge001"];
        assert_eq!([x - 5.0, y + 3.5, w, h], now, "{pin}");
    }
}

#[test]
fn a_layer_that_filled_its_frame_keeps_its_size_when_it_moves() {
    let doc = design(&[json!({
        "id": "screen01", "type": "frame", "w": 300, "h": 200, "children": [
            {"id": "back0001", "type": "rect", "x": 10, "y": 20, "w": "fill", "h": "fill"},
        ],
    })]);
    let doc = after(&doc, |views, draft| {
        views.shift(draft, &path("back0001"), (5.0, 5.0))
    });
    assert_eq!(boxes(&doc.unwrap())["back0001"], [15.0, 25.0, 280.0, 160.0]);
}

#[test]
fn a_layout_has_the_last_word_on_where_its_layers_go() {
    let doc = design(&[json!({
        "id": "list0001", "type": "frame", "layout": "row", "children": [
            {"id": "row00001", "type": "rect", "name": "One", "w": 10, "h": 10},
        ],
    })]);
    let wrong = after(&doc, |views, draft| {
        views.shift(draft, &path("row00001"), (5.0, 5.0))
    });
    assert_eq!(
        wrong.unwrap_err(),
        "rect \"One\" (row00001) is placed by the layout of what it is in. Change that layout, \
         or give the layer `place: \"free\"`"
    );
}

#[test]
fn layers_line_up() {
    let doc = screen();
    let all = paths(&["box00001", "box00002", "box00003"]);
    let lined = |axis, to, share: f64| {
        let doc = after(&doc, |views, draft| views.align(draft, &all, axis, to));
        let boxes = boxes(&doc.unwrap());
        let spots = ["box00001", "box00002", "box00003"].map(|id| {
            let [x, y, w, h] = boxes[id];
            let (start, size) = if axis == Axis::Across { (x, w) } else { (y, h) };
            start + size * share
        });
        assert!(
            spots.iter().all(|spot| (spot - spots[0]).abs() < 0.01),
            "{axis:?} {to:?} {spots:?}"
        );
        spots[0]
    };
    // The screen is at 100, 50, and the boxes take 10 to 180 and 10 to 50.
    assert_eq!(lined(Axis::Across, LineUp::Start, 0.0), 110.0);
    assert_eq!(lined(Axis::Across, LineUp::Middle, 0.5), 195.0);
    assert_eq!(lined(Axis::Across, LineUp::End, 1.0), 280.0);
    assert_eq!(lined(Axis::Down, LineUp::Start, 0.0), 60.0);
    assert_eq!(lined(Axis::Down, LineUp::Middle, 0.5), 80.0);
    assert_eq!(lined(Axis::Down, LineUp::End, 1.0), 100.0);
}

#[test]
fn one_layer_lines_up_with_what_it_is_in() {
    let doc = screen();
    let doc = after(&doc, |views, draft| {
        let one = paths(&["box00001"]);
        views.align(draft, &one, Axis::Across, LineUp::End)?;
        views.align(draft, &one, Axis::Down, LineUp::Middle)
    });
    assert_eq!(boxes(&doc.unwrap())["box00001"], [340.0, 130.0, 60.0, 40.0]);
    let alone = after(&screen(), |views, draft| {
        views.align(draft, &paths(&["screen01"]), Axis::Down, LineUp::Start)
    });
    assert!(alone.unwrap_err().contains("nothing to line up with"));
}

#[test]
fn layers_line_up_inside_something_that_is_turned() {
    let doc = design(&[
        json!({"id": "turned01", "type": "frame", "x": 50, "y": 50, "w": 200, "h": 100,
               "rotate": 30, "children": [rect("inside01", [20, 20, 10, 10])]}),
        rect("outside1", [400, 10, 20, 20]),
    ]);
    let doc = after(&doc, |views, draft| {
        let both = paths(&["inside01", "outside1"]);
        views.align(draft, &both, Axis::Down, LineUp::Start)
    });
    let boxes = boxes(&doc.unwrap());
    assert!((boxes["inside01"][1] - boxes["outside1"][1]).abs() < 0.02);
}

#[test]
fn layers_get_the_same_space_between_them() {
    let doc = screen();
    let all = paths(&["box00003", "box00001", "box00002"]);
    let spaced = |gap| {
        let doc = after(&doc, |views, draft| {
            views.space_out(draft, &all, Axis::Across, gap)
        });
        let boxes = boxes(&doc.unwrap());
        ["box00001", "box00002", "box00003"].map(|id| boxes[id][0])
    };
    // 170 across, of which the boxes take 120.
    assert_eq!(spaced(None), [110.0, 195.0, 260.0]);
    assert_eq!(spaced(Some(8.0)), [110.0, 178.0, 226.0]);
    let few = after(&doc, |views, draft| {
        views.space_out(draft, &all[..2], Axis::Across, None)
    });
    assert_eq!(
        few.unwrap_err(),
        "spacing layers out takes at least 3 of them"
    );
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, rng_seed: RngSeed::Fixed(24), ..ProptestConfig::default() })]

    /// A frame that comes and goes leaves everything where it was.
    #[test]
    fn wrapping_and_unwrapping_changes_nothing_to_be_seen(
        rects in prop::collection::vec(
            ([-50..200i32, -50..200i32, 1..80i32, 1..80i32], -180..180i32, 0..3usize),
            1..6,
        ),
        picks in prop::collection::vec(any::<bool>(), 6),
        is_group in any::<bool>(),
    ) {
        let ids: Vec<String> = (0..rects.len()).map(|at| format!("box0000{at}")).collect();
        let pins = [
            json!(["left", "top"]), json!(["right", "middle"]), json!(["center", "bottom"]),
        ];
        let children: Vec<Json> = rects.iter().zip(&ids).map(|((at, rotate, pin), id)| {
            let mut layer = rect(id, *at);
            layer["rotate"] = json!(rotate);
            layer["pin"] = pins[*pin].clone();
            layer
        }).collect();
        let doc = design(&[json!({
            "id": "screen01", "type": "frame", "w": 300, "h": 200, "children": children,
        })]);
        let mut picked: Vec<&str> = ids.iter().zip(&picks)
            .filter_map(|(id, pick)| pick.then_some(id.as_str())).collect();
        if picked.is_empty() {
            picked.push(&ids[0]);
        }
        let kind = if is_group { "group" } else { "frame" };
        let mut new = None;
        let wrapped = after(&doc, |views, draft| {
            new = Some(views.wrap(draft, &paths(&picked), &map(&json!({"type": kind})))?);
            Ok(())
        }).unwrap();
        let new = new.unwrap();
        let now = boxes(&doc);
        let near = |one: &BTreeMap<String, [f64; 4]>, other: &BTreeMap<String, [f64; 4]>| {
            one.iter().all(|(id, rect)| {
                rect.iter().zip(&other[id]).all(|(one, other)| (one - other).abs() < 0.05)
            })
        };
        prop_assert!(near(&now, &boxes(&wrapped)));
        let back = after(&wrapped, |views, draft| views.unwrap(draft, &new.into()).map(drop));
        let back = back.unwrap();
        prop_assert!(near(&now, &boxes(&back)));
        prop_assert_eq!(back.children(&path(PAGE)), doc.children(&path(PAGE)));
    }
}

#[test]
fn a_group_becomes_a_frame_around_the_same_layers() {
    let doc = design(&[
        json!({"id": "group001", "type": "group", "x": 100, "y": 50, "rotate": 30, "children": [
            rect("one00001", [-20, 10, 30, 30]),
            rect("two00001", [40, 60, 30, 30]),
        ]}),
    ]);
    let framed = after(&doc, |views, draft| views.enframe(draft, &path("group001")));
    let framed = framed.unwrap();
    assert_eq!(boxes(&framed), boxes(&doc));
    let keys = framed.layer(id("group001")).unwrap().to_json();
    assert_eq!(keys["type"], "frame");
    assert_eq!((&keys["w"], &keys["h"]), (&json!(90), &json!(80)));
    let error = after(&framed, |views, draft| {
        views.enframe(draft, &path("group001"))
    });
    assert!(error.unwrap_err().contains("isn't a group"));
}

#[test]
fn mirroring_keeps_layers_in_a_layout_where_they_are() {
    let doc = design(&[
        json!({"id": "row00001", "type": "frame", "layout": "row", "gap": 10, "children": [
            rect("one00001", [0, 0, 30, 30]), rect("two00001", [0, 0, 30, 30]),
        ]}),
        json!({"id": "right001", "type": "frame", "x": 200, "w": 100, "h": 100, "children": [
            {"id": "pinned01", "type": "rect", "pin": "bottom-right", "x": 10, "y": 10, "w": 20, "h": 20},
            {"id": "other001", "type": "rect", "x": 0, "y": 0, "w": 20, "h": 20},
        ]}),
    ]);
    let flipped = after(&doc, |views, draft| {
        views.mirror(draft, &paths(&["one00001", "two00001"]), Axis::Across)
    })
    .unwrap();
    assert_eq!(boxes(&flipped), boxes(&doc));
    assert_eq!(
        flipped.layer(id("one00001")).unwrap().to_json()["flip"],
        "x"
    );
    let flipped = after(&doc, |views, draft| {
        views.mirror(draft, &paths(&["pinned01", "other001"]), Axis::Down)
    })
    .unwrap();
    let now = boxes(&flipped);
    assert_eq!(now["pinned01"], [270.0, 0.0, 20.0, 20.0]);
    assert_eq!(now["other001"], [200.0, 70.0, 20.0, 20.0]);
}
