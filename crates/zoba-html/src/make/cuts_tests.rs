//
//  Zoba
//  cuts_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for clips and masks.

use proptest::prelude::*;
use serde_json::Value as Json;
use zoba_file::testing::config;

use super::*;
use crate::testing::{gallery, kids, studio, turned};

const BOX: Rect = Rect {
    x: 10.0,
    y: 20.0,
    w: 100.0,
    h: 80.0,
};

fn boxed(x: f64, y: f64, w: f64, h: f64) -> Cut {
    Cut::Box(Rect::new(x, y, w, h), [0.0; 4])
}

fn outline(own: &str) -> (String, bool) {
    match cut(own, &BOX) {
        Cut::Outline { path, is_even } => (path, is_even),
        other => panic!("{own} is {other:?}"),
    }
}

#[test]
fn a_clip_can_be_a_box() {
    for (own, wanted) in [
        ("inset(10px)", boxed(20.0, 30.0, 80.0, 60.0)),
        ("inset(10px 20%)", boxed(30.0, 30.0, 60.0, 60.0)),
        ("inset(8px 12px 20px)", boxed(22.0, 28.0, 76.0, 52.0)),
        ("inset(1px 2px 3px 4px)", boxed(14.0, 21.0, 94.0, 76.0)),
        ("inset(-10px)", boxed(0.0, 10.0, 120.0, 100.0)),
        (
            "polygon(10% 10%, 90% 10%, 90% 90%, 10% 90%)",
            boxed(20.0, 28.0, 80.0, 64.0),
        ),
    ] {
        assert_eq!(cut(own, &BOX), wanted, "{own}");
    }
    let round = |own: &str| match cut(own, &BOX) {
        Cut::Box(_, radius) => radius,
        other => panic!("{other:?}"),
    };
    assert_eq!(round("inset(0px round 20px 4px)"), [20.0, 4.0, 20.0, 4.0]);
    assert_eq!(round("inset(0px round 8px / 4px)"), [8.0; 4]);
    assert_eq!(round("circle(30px at 40px 40px)"), [ROUND; 4]);
    assert_eq!(
        cut("circle(30px at 40px 40px)", &BOX),
        Cut::Box(Rect::new(20.0, 30.0, 60.0, 60.0), [ROUND; 4])
    );
}

#[test]
fn a_clip_hides_all_or_nothing() {
    for own in [
        "none",
        "",
        "border-box",
        "circle(200px)",
        "circle(farthest-side at 0px 0px) ".trim(),
        "ellipse(200px 200px)",
    ] {
        let is = cut(own, &BOX);
        let is_open = is == Cut::Nothing || matches!(is, Cut::Box(..)) && own.contains("side");
        assert!(is_open, "{own}: {is:?}");
    }
    for own in [
        "inset(50%)",
        "inset(0px 0px 0px 100px)",
        "circle(0px)",
        "ellipse(0px 40px)",
        "polygon(0px 0px, 0px 0px, 0px 0px)",
        "polygon(0px 0px, 100% 0px)",
        "inset(200px 0px 0px 0px)",
    ] {
        assert_eq!(cut(own, &BOX), Cut::All, "{own}");
    }
    for own in [
        "url(\"#shape\")(",
        "shape(from 0px 0px, line to 10px 10px)",
        "inset(1px 2px 3px 4px 5px)",
        "circle(10px at 1px 2px 3px)",
        "polygon(1px, 2px, 3px)",
    ] {
        assert_eq!(cut(own, &BOX), Cut::Odd, "{own}");
    }
}

#[test]
fn a_clip_can_have_any_outline() {
    let (path, is_even) = outline("polygon(50% 0px, 100% 100%, 0px 100%)");
    assert_eq!((path.as_str(), is_even), ("M50 0L100 80L0 80Z", false));
    assert!(outline("polygon(evenodd, 50% 0px, 80% 95%, 2% 35%, 98% 35%, 20% 95%)").1);
    let own = outline("path(evenodd, \"M0 0H10V10Z\")");
    assert_eq!(own, ("M0 0H10V10Z".to_owned(), true));
    let bounds = |own: &str| studio().outline(&outline(own).0).unwrap();
    let own = bounds("ellipse(closest-side farthest-side at 40% 60%)");
    let is = [own.x, own.y, own.w, own.h].map(f64::round);
    assert_eq!(is, [0.0, 0.0, 80.0, 96.0]);
    let own = bounds("ellipse(30px 20px)");
    assert_eq!([own.w, own.h].map(f64::round), [60.0, 40.0]);
}

#[test]
fn clips_and_masks_become_layers() {
    gallery("masks", |own| {
        // Without two that are gone.
        let all = kids(&own.layers.layer);
        assert_eq!(all.len(), 20);
        let inside = |at: usize| &kids(&all[at])[0];
        assert_eq!((&inside(0)["x"], &inside(0)["w"]), (&json!(20), &json!(70)));
        assert_eq!(inside(1)["radius"], json!([20, 4, 20, 4]));
        assert_eq!(inside(2)["radius"], 999);
        assert_eq!(all[4]["type"], "rect", "nothing was hidden");
        assert_eq!(
            (&inside(8)["mask"], &inside(8)["rule"]),
            (&json!(true), &json!("evenodd"))
        );
        assert_eq!(
            (&all[9]["type"], &all[9]["radius"]),
            (&json!("rect"), &json!(16))
        );
        // What is left of a box without its middle is its border.
        assert_eq!(all[10]["stroke"]["width"], 3);
        assert_eq!(all[10]["fill"], Json::Null);
        // Masks that have to agree are two, and those that add up are one.
        let masks = |at: usize| {
            kids(&all[at])
                .iter()
                .filter(|own| own["mask"] == true)
                .count()
        };
        assert_eq!((masks(11), masks(12)), (2, 1));
        assert_eq!(inside(12)["fill"].as_array().unwrap().len(), 2);
        assert_eq!(
            (&inside(13)["x"], &inside(13)["w"]),
            (&json!(10), &json!(40))
        );
        assert_eq!(own.at("Chip")["radius"], 12);
        assert_eq!(own.at("Chip")["x"], 10);
    });
}

#[test]
fn what_no_layer_can_hide_is_noted() {
    let own = turned(
        "<i style=\"display:block;width:90px;height:60px;background:#2d6bff;\
         clip-path:shape(from 0 0,line to 90px 0,line to 0 60px)\"></i>\
         <i style=\"display:block;width:90px;height:60px;background:#e08a66;\
         mask:linear-gradient(#000,#0000) 0 0/20px 20px no-repeat,linear-gradient(#000,#0000) 40px 0/20px 20px no-repeat\"></i>",
    );
    assert_eq!(
        own.layers.notes,
        ["a clip that no layer has", "a mask of several parts"]
    );
    assert_eq!(kids(&own.layers.layer).len(), 2, "but they are there");
}

fn length(most: i32) -> impl Strategy<Value = String> {
    prop_oneof![
        (0..most).prop_map(|own| format!("{own}px")),
        (0..60).prop_map(|own| format!("{own}%")),
    ]
}

#[test]
fn a_mask_that_never_came_hides_everything_unless_there_are_others() {
    let own = turned(
        "<style>i{display:block;width:40px;height:30px;margin:10px;background:#C8562F} .b{background:#2D6BFF}</style>
         <i style='mask-image:url(/gone.svg)'></i>
         <i style='mask-image:url(/gone.svg),none'></i>
         <i style='mask-image:linear-gradient(transparent,transparent);background:#7A2'></i>
         <i class=b style='mask-image:url(/gone.svg),linear-gradient(#000,#000);mask-composite:intersect'></i>
         <i class=b style='mask-image:url(/gone.svg),linear-gradient(#000,#000)'></i>
         <i class=b style='mask-image:none,none'></i>
         <i id=quoted style='mask:url(\"data:image/svg+xml;utf8,<svg xmlns=\\\"http://www.w3.org/2000/svg\\\" width=\\\"40\\\" height=\\\"30\\\"><circle cx=\\\"20\\\" cy=\\\"15\\\" r=\\\"10\\\"/></svg>\");background:#111'></i>",
    );
    let names = own.names();
    let many = |color: &str| own.all(&|own| own["fill"] == color).len();
    assert_eq!((many("#C8562F"), many("#2D6BFF")), (0, 3), "{names:?}");
    own.is_like("nomask", 0.001);
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn a_clip_never_shows_more_than_it_says(
        sides in [length(60), length(60), length(60), length(60)], w in 1.0..200.0, h in 1.0..200.0,
    ) {
        let own = Rect::new(5.0, 7.0, w, h);
        if let Cut::Box(rect, _) = cut(&format!("inset({})", sides.join(" ")), &own) {
            prop_assert!(rect.x >= own.x && rect.y >= own.y);
            prop_assert!(rect.right() <= own.right() + 1e-9);
            prop_assert!(rect.bottom() <= own.bottom() + 1e-9);
            prop_assert!(rect.w >= 0.5 && rect.h >= 0.5);
        }
    }

    #[test]
    fn a_circle_stays_where_it_is(size in length(90), x in length(100), y in length(80)) {
        let is = cut(&format!("circle({size} at {x} {y})"), &BOX);
        if let Cut::Box(rect, radius) = is {
            prop_assert!((rect.w - rect.h).abs() < 1e-9);
            prop_assert!(radius.iter().all(|own| own.total_cmp(&ROUND).is_eq()));
        } else {
            prop_assert!(matches!(is, Cut::All | Cut::Nothing));
        }
    }
}
