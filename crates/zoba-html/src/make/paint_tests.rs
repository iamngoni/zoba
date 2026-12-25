//
//  Zoba
//  paint_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for backgrounds.

use proptest::prelude::*;
use zoba_file::testing::config;

use super::*;
use crate::testing::{gallery, kids, near};

const ROOM: (f64, f64) = (120.0, 80.0);

/// A photo of 40 by 20.
fn photo() -> Natural {
    Natural {
        size: (40.0, 20.0),
        ..Natural::default()
    }
}

#[test]
fn pictures_are_as_large_as_styles_say() {
    let photo = photo();
    let size = |own: &str| drawn(own, Some(&photo), ROOM);
    assert_eq!(size("cover"), (160.0, 80.0));
    assert_eq!(size("contain"), (120.0, 60.0));
    assert_eq!(size("auto"), (40.0, 20.0));
    assert_eq!(size("50% 30px"), (60.0, 30.0));
    assert_eq!(size("60px"), (60.0, 30.0), "as high as its shape makes it");
    assert_eq!(size("auto 10px"), (20.0, 10.0));
    assert_eq!(size("calc(100% - 20px) auto"), (100.0, 50.0));
    // An SVG that only tells its shape gets as large as there is room for.
    let loose = Natural {
        is_loose: true,
        ..photo
    };
    assert_eq!(drawn("auto", Some(&loose), ROOM), (120.0, 60.0));
    // Gradients have no shape.
    assert_eq!(drawn("auto", None, ROOM), ROOM);
    assert_eq!(drawn("30px", None, ROOM), (30.0, 80.0));
    assert_eq!(drawn("auto 30px", None, ROOM), (120.0, 30.0));
}

#[test]
fn pictures_go_where_styles_say() {
    let at = |own: &str| placed(own, (40.0, 20.0), ROOM);
    assert_eq!(at("0% 0%"), (0.0, 0.0));
    assert_eq!(at("100% 50%"), (80.0, 30.0));
    assert_eq!(at("10px calc(100% - 8px)"), (10.0, 52.0));
    assert_eq!(at(""), (40.0, 30.0), "in the middle when nothing is said");
}

#[test]
fn addresses_stand_in_brackets() {
    for (text, wanted) in [
        ("url(\"/a b.png\")", Some("/a b.png")),
        (" url('x.svg') ", Some("x.svg")),
        ("url(x.svg)", Some("x.svg")),
        ("linear-gradient(red, blue)", None),
        ("url(\"x.svg\"), linear-gradient(red, blue)", None),
        // Quotes in it, as in an SVG that is its own address.
        (
            r#"url("data:image/svg+xml,<svg width=\"20\"/>\"")"#,
            Some("data:image/svg+xml,<svg width=\"20\"/>\""),
        ),
        (r#"url("a\2014 b\\c\41 d")"#, Some("a—b\\cAd")),
        (r#"url("\110000 x")"#, Some("\u{FFFD}x")),
    ] {
        assert_eq!(address(text).as_deref(), wanted, "{text}");
    }
}

#[test]
fn a_picture_shows_the_part_that_has_room() {
    let paint = |at, size| shown("a", at, size, ROOM);
    let whole = json!({"paint": "image", "asset": "a", "fit": "cover"});
    assert_eq!(paint((0.0, 0.0), ROOM), whole);
    assert_eq!(paint((-20.0, 0.0), (160.0, 80.0)), whole, "its middle");
    assert_eq!(
        paint((0.0, 0.0), (160.0, 80.0))["crop"],
        json!([0.0, 0.0, 0.75, 1.0])
    );
    assert_eq!(
        paint((-60.0, -40.0), (240.0, 160.0))["crop"],
        json!([0.25, 0.25, 0.75, 0.75]),
        "larger than its box on every side"
    );
}

#[test]
fn backgrounds_repeat_both_ways_or_one() {
    for (own, wanted) in [
        ("repeat", (true, true)),
        ("repeat-x", (true, false)),
        ("repeat-y", (false, true)),
        ("no-repeat", (false, false)),
        ("no-repeat repeat", (false, true)),
        ("space", (true, true)),
    ] {
        assert_eq!(repeats(own), wanted, "{own}");
    }
    // Where the first tile that is whole starts.
    assert!(near(over(-7.0, 20.0), 13.0) && near(over(45.0, 20.0), 5.0));
    assert!(near(over(40.0, 20.0), 0.0) && near(over(19.99, 20.0), 0.0));
}

#[test]
fn what_reaches_over_a_tile_comes_in_at_the_other_side() {
    let count = |offset| {
        let own = shifted("<g/>", (20.0, 10.0), offset);
        assert!(own.contains("width=\"20\" height=\"10\""));
        own.matches("<g/>").count()
    };
    assert_eq!(count((0.0, 0.0)), 1);
    assert_eq!(count((5.0, 0.0)), 2);
    assert_eq!(count((5.0, 3.0)), 4);
}

#[test]
fn backgrounds_that_follow_each_other_start_again() {
    assert_eq!(nth(&["a", "b"], 3), "b");
    assert_eq!(nth(&[], 0), "");
    assert_eq!(wide([2.0; 4]), 2);
    assert_eq!(wide([2.0, 0.0, 2.0, 0.0]), json!([2, 0, 2, 0]));
}

#[test]
fn backgrounds_become_paints() {
    gallery("tiles", |own| {
        // A picture that only covers a part of its box is a layer in it.
        let part = |name: &str| {
            let own = kids(own.at(name));
            assert_eq!(own.len(), 1, "{name}");
            own[0].clone()
        };
        let place = |own: &Json| ["x", "y", "w", "h"].map(|key| own[key].as_f64().unwrap());
        assert_eq!(place(&part("Contained")), [0.0, 0.0, 120.0, 72.0]);
        assert_eq!(place(&part("High")), [36.67, 30.0, 83.33, 50.0]);
        assert_eq!(place(&part("Part")), [20.0, 20.0, 60.0, 40.0]);
        assert_eq!(place(&part("Loose")), [0.0, 0.0, 80.0, 80.0]);
        // One that repeats one way is a strip.
        assert_eq!(place(&part("Across")), [0.0, 28.0, 120.0, 24.0]);
        assert_eq!(place(&part("Down")), [48.0, 0.0, 24.0, 80.0]);
        assert_eq!(part("Down")["fill"]["fit"], "tile");
        // What stands outside of its box is cut off there.
        let gleam = part("Gleam");
        assert_eq!(place(&gleam), [0.0, 0.0, 40.0, 40.0]);
        assert_eq!(gleam["fill"]["at"], json!([0.25, 0.25]));
        for name in ["Outside", "Nothing"] {
            assert_eq!(own.at(name)["fill"], "#EEEEFF", "{name}");
        }
        let fills = |name: &str| own.at(name)["fill"].clone();
        assert_eq!(fills("Dotted")[1]["fit"], "tile");
        assert_eq!(fills("Blended")[2]["blend"], "multiply");
        assert_eq!(
            fills("Turning")[1]["fit"],
            "stretch",
            "what no tile can be is a picture of the whole"
        );
        // Where a border or the padding lets it through, it ends before them.
        assert_eq!(place(&part("Inner")), [15.0, 15.0, 90.0, 50.0]);
        assert_eq!(place(&part("Framed")), [6.0, 6.0, 108.0, 68.0]);
        assert_eq!(own.at("Colour")["fill"], "#E08A66", "only letters show it");
        // An SVG keeps its shape in a box of another one.
        assert_eq!(fills("Kept")["fit"], "contain");
        assert_eq!(part("Pulled")["w"], 106.67);
        let small = part("Small");
        assert_eq!(place(&small), [10.0, 70.0, 80.0, 80.0]);
        assert_eq!(own.at("Small")["clip"], true);
    });
}

fn side() -> impl Strategy<Value = f64> {
    (4..400_i32).prop_map(|own| f64::from(own) / 2.0)
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn a_paint_looks_the_same_in_a_larger_box(
        x in -50.0..50.0, y in -50.0..50.0, w in side(), h in side(), wide in side(), high in side(),
        at in [-1.0..2.0_f64, -1.0..2.0_f64],
    ) {
        let (inner, outer) = (Rect::new(x, y, w, h), Rect::new(0.0, 0.0, wide, high));
        let paint = json!({"paint": "radial", "at": at, "size": [0.5, 2.0], "stops": []});
        let own = refit(paint, &shares(&inner, &outer));
        let is = |key: &str, at: usize| own[key][at].as_f64().unwrap();
        // The same point on the page, and as large.
        prop_assert!((is("at", 0) * wide - (x + at[0] * w)).abs() < 1e-6);
        prop_assert!((is("at", 1) * high - (y + at[1] * h)).abs() < 1e-6);
        prop_assert!((is("size", 0) * wide - 0.5 * w).abs() < 1e-6);
        prop_assert!((is("size", 1) * high - 2.0 * h).abs() < 1e-6);
    }

    #[test]
    fn a_picture_that_covers_a_box_shows_only_what_is_there(
        w in side(), h in side(), wide in side(), high in side(), x in 0.0..1.0, y in 0.0..1.0,
    ) {
        let photo = Natural { size: (w, h), ..Natural::default() };
        let room = (wide, high);
        let size = drawn("cover", Some(&photo), room);
        prop_assert!(((size.0 / size.1) / (w / h) - 1.0).abs() < 1e-9, "it keeps its shape");
        let at = placed(&format!("{}% {}%", x * 100.0, y * 100.0), size, room);
        prop_assert!(covers(at, size, room));
        let [left, top, right, bottom] = crop(at, size, room);
        prop_assert!(left >= 0.0 && top >= 0.0 && right <= 1.0 && bottom <= 1.0);
        // The part has the shape of the box.
        let is = ((right - left) * size.0, (bottom - top) * size.1);
        prop_assert!((is.0 - wide).abs() < 1e-6 && (is.1 - high).abs() < 1e-6, "{is:?}");
    }
}
