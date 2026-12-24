//
//  Zoba
//  style_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for declarations and the values in them.

use proptest::{collection::vec, prelude::*, sample::subsequence};

use super::*;

fn four(all: [&str; 4]) -> String {
    sides(all.map(str::to_owned))
}

#[test]
fn a_style_keeps_its_order() {
    let mut style = Style::default()
        .with("color", "red")
        .with("width", "1px")
        .with("position", "absolute")
        .with("width", "2px");
    let all: Vec<_> = style.iter().collect();
    assert_eq!(
        all,
        [("position", "absolute"), ("width", "2px"), ("color", "red")]
    );
    assert_eq!(style.take("width").as_deref(), Some("2px"));
    assert_eq!((style.take("width"), style.get("width")), (None, None));
    assert!(style.has("color") && !style.has("width") && !style.is_empty());
}

#[test]
fn numbers_are_as_short_as_they_can_be() {
    let numbers = [
        (0.0, "0"),
        (-0.0004, "0"),
        (12.0, "12"),
        (12.5, "12.5"),
        (1.0 / 3.0, "0.333"),
        (-2.0 / 3.0, "-0.667"),
        (1e12, "1000000000000"),
    ];
    for (value, written) in numbers {
        assert_eq!(number(value), written);
    }
    assert_eq!([px(0.0), px(1.5), px(-3.0)], ["0", "1.5px", "-3px"]);
    let shares = [0.0, 0.125, 1.0, -0.5].map(percent);
    assert_eq!(shares, ["0", "12.5%", "100%", "-50%"]);
}

#[test]
fn sides_that_are_the_same_are_said_once() {
    assert_eq!(four(["1px"; 4]), "1px");
    assert_eq!(four(["1px", "2px", "1px", "2px"]), "1px 2px");
    assert_eq!(four(["1px", "2px", "3px", "2px"]), "1px 2px 3px");
    assert_eq!(four(["1px", "2px", "1px", "3px"]), "1px 2px 1px 3px");
}

#[test]
fn values_come_apart_where_they_should() {
    assert_eq!(
        parts("1px var(--a, 2px) 3px"),
        ["1px", "var(--a, 2px)", "3px"]
    );
    assert_eq!(parts("1px  2px "), ["1px", "2px"]);
    assert_eq!(parts("\"a b\" 'c \" d'"), ["\"a b\"", "'c \" d'"]);
    assert_eq!(parts(")("), [")("]);
    assert_eq!(
        list("linear-gradient(#FFF, #000), url(\"a,b.png\"), #17231F"),
        ["linear-gradient(#FFF, #000)", "url(\"a,b.png\")", "#17231F"]
    );
    assert_eq!(list(""), [""; 0]);
}

proptest! {
    #![proptest_config(zoba_file::testing::config(256))]

    /// It doesn't matter in which order a style is told things.
    #[test]
    fn any_order_comes_to_the_same(
        (some, mixed) in subsequence(ORDER, 0..ORDER.len())
            .prop_flat_map(|some| (Just(some.clone()), Just(some).prop_shuffle())),
    ) {
        let said = |all: &[&'static str]| {
            let all = all.iter().enumerate();
            all.fold(Style::default(), |style, (at, property)| {
                // Whatever is said last goes.
                style.with(property, at.to_string()).with(property, *property)
            })
        };
        let style = said(&mixed);
        prop_assert_eq!(&style, &said(&some));
        let order: Vec<_> = style.iter().map(|(property, _)| property).collect();
        prop_assert_eq!(order, some);
    }

    /// A number is what it says, to a thousandth, and nothing a style sheet
    /// couldn't read.
    #[test]
    fn numbers_can_be_read_back(value in -1e6..1e6f64) {
        let written = number(value);
        prop_assert!((written.parse::<f64>().unwrap() - value).abs() <= 0.000_501);
        prop_assert!(!written.contains('e') && written != "-0");
    }

    /// Whoever reads short sides as style sheets do gets all four again.
    #[test]
    fn short_sides_say_all_of_them(four in proptest::array::uniform4(0..3_u8)) {
        let four = four.map(|side| px(f64::from(side)));
        let written = sides(four.clone());
        let own = parts(&written);
        let read = [0, 1, 2, 3].map(|side| {
            let at = match (side, own.len()) {
                (_, 1) | (2, 2) => 0,
                (3, 2 | 3) => 1,
                (side, _) => side,
            };
            own[at].to_owned()
        });
        prop_assert_eq!(read, four);
    }

    /// Values that were put together come apart again.
    #[test]
    fn lists_come_apart_again(
        all in vec("[a-z]{1,4}(\\((#[0-9A-F]{3}, ?){0,2}[a-z ]{1,6}\\))?|\"[a-z, ()']{0,6}\"", 1..6),
    ) {
        let (commas, spaces) = (all.join(", "), all.join(" "));
        prop_assert_eq!(list(&commas), all.clone());
        prop_assert_eq!(parts(&spaces), all);
    }
}
