//
//  Zoba
//  write_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for writing layers as designs have them.

use serde_json::json;
use zoba_doc::Rect;

use super::*;
use crate::{
    arrange::arrange,
    piece::{Name, Piece, What},
};

/// A layer that is written as it is here.
fn layer(rect: [f64; 4], plan: Option<Plan>) -> Layer {
    let [x, y, w, h] = rect;
    let mut own = arrange(Piece {
        rect: Rect::new(x, y, w, h),
        ..Piece::default()
    });
    own.plan = plan;
    own
}

fn written(own: &Layer) -> Json {
    let mut own = json(own, None, false);
    for key in ["type", "w", "h"] {
        own.as_object_mut().unwrap().shift_remove(key);
    }
    own
}

#[test]
fn layouts_say_only_what_isnt_usual() {
    let plan = |plan: Plan| written(&layer([0.0, 0.0, 10.0, 10.0], Some(plan)));
    assert_eq!(plan(Plan::default()), json!({}));
    let row = Plan {
        way: Way::Row,
        ..Plan::default()
    };
    assert_eq!(plan(row.clone()), json!({"layout": "row"}));
    for (justify, align, wanted) in [
        (
            Justify::Center,
            Align::Center,
            json!({"layout": "row", "justify": "center", "align": "center"}),
        ),
        (
            Justify::End,
            Align::End,
            json!({"layout": "row", "justify": "end", "align": "end"}),
        ),
        (
            Justify::Between,
            Align::Stretch,
            json!({"layout": "row", "justify": "between", "align": "stretch"}),
        ),
        (
            Justify::Around,
            Align::Baseline,
            json!({"layout": "row", "justify": "around", "align": "baseline"}),
        ),
        (
            Justify::Evenly,
            Align::Start,
            json!({"layout": "row", "justify": "evenly"}),
        ),
    ] {
        assert_eq!(
            plan(Plan {
                justify,
                align,
                ..row.clone()
            }),
            wanted
        );
    }
    for (padding, wanted) in [
        ([8.0; 4], json!(8)),
        ([8.0, 16.0, 8.0, 16.0], json!([8, 16])),
        ([1.0, 2.0, 3.5, 4.0], json!([1, 2, 3.5, 4])),
    ] {
        assert_eq!(
            plan(Plan {
                padding,
                ..row.clone()
            })["padding"],
            wanted
        );
    }
    let wraps = Plan {
        wraps: true,
        gap: (8.0, 12.0),
        ..row
    };
    assert_eq!(
        plan(wraps),
        json!({"layout": "row", "gap": [8, 12], "wrap": true})
    );
}

#[test]
fn columns_of_a_grid_are_a_number_when_they_are_even() {
    let columns = |columns: &[Track]| {
        let way = Way::Grid(columns.to_vec());
        let plan = Plan {
            way,
            gap: (4.0, 4.0),
            ..Plan::default()
        };
        written(&layer([0.0, 0.0, 10.0, 10.0], Some(plan)))["columns"].clone()
    };
    assert_eq!(columns(&[Track::Share(1.0); 3]), 3);
    let mixed = [Track::Share(1.5), Track::Is(80.0), Track::Hug];
    assert_eq!(columns(&mixed), json!(["1.5fr", 80, "hug"]));
    assert_eq!(columns(&[Track::Is(80.0); 2]), json!([80, 80]));
}

#[test]
fn sizes_and_places_are_told_where_no_layout_does() {
    let mut holder = layer([10.0, 10.0, 200.0, 100.0], Some(Plan::default()));
    let mut kid = layer([160.0, 90.0, 40.0, 10.0], None);
    (kid.most, kid.least, kid.span) = (Some(40.0), Some(8.0), (2, 3));
    let own = |kid: &Layer, holder: &Layer| json(kid, Some(holder), false);
    let plain = own(&kid, &holder);
    assert_eq!(
        plain,
        json!({"type": "rect", "x": 150, "y": 80, "w": 40, "h": 10, "maxW": 40, "minH": 8, "span": [2, 3]})
    );
    // Something that is held by the far sides says how far it is from those.
    kid.ends = (true, true);
    kid.span = (2, 1);
    let held = own(&kid, &holder);
    assert_eq!((&held["x"], &held["y"]), (&json!(10), &json!(10)));
    assert_eq!(
        (&held["pin"], &held["span"]),
        (&json!(["right", "bottom"]), &json!(2))
    );
    // In a row it is where the row puts it, or says that it isn't in that.
    holder.plan = Some(Plan {
        way: Way::Row,
        ..Plan::default()
    });
    assert_eq!(own(&kid, &holder).get("x"), None);
    kid.is_free = true;
    assert_eq!(own(&kid, &holder)["place"], "free");
}

#[test]
fn what_all_words_have_in_common_is_said_once() {
    let run = |own: Json| own.as_object().cloned().unwrap();
    let text = |runs: Vec<JsonMap>, align: Align| {
        let own = arrange(Piece {
            what: What::Text(Words {
                runs,
                align,
                most: Some(2),
                ..Words::default()
            }),
            name: Name::new("Words that only say what they say", 3),
            about: "p.lead".to_owned(),
            ..Piece::default()
        });
        written(&own)
    };
    let one = text(vec![run(json!({"text": "One", "size": 16}))], Align::Center);
    assert_eq!(
        one,
        json!({"textAlign": "center", "lines": 2, "text": "One", "size": 16, "about": "p.lead"})
    );
    let runs = vec![
        run(json!({"text": "One", "size": 16, "fill": "#111111", "link": "https://zoba.dev"})),
        run(json!({"text": " more", "size": 16, "fill": "#C8562F", "link": "https://zoba.dev"})),
    ];
    let more = text(runs, Align::Stretch);
    assert_eq!(
        (&more["size"], &more["textAlign"]),
        (&json!(16), &json!("justify"))
    );
    assert_eq!(
        more["runs"][0],
        json!({"text": "One", "fill": "#111111", "link": "https://zoba.dev"})
    );
    assert_eq!(
        more["runs"][1],
        json!({"text": " more", "fill": "#C8562F", "link": "https://zoba.dev"})
    );
}
