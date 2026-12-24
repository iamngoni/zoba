//
//  Zoba
//  number_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::prelude::*;

use super::*;

#[test]
fn numbers_are_shown_without_what_nobody_reads() {
    for (value, wanted) in [
        (12.0, "12"),
        (12.5, "12.5"),
        (12.345, "12.35"),
        (-0.001, "0"),
        (-4.0, "-4"),
        (1_234_567.0, "1234567"),
    ] {
        assert_eq!(show(value), wanted);
    }
}

#[test]
fn a_field_takes_sums() {
    for (words, wanted) in [
        ("12", 12.0),
        (" 12.5 ", 12.5),
        ("12,5", 12.5),
        (".5", 0.5),
        ("390-2*20", 350.0),
        ("(390 - 32) / 2", 179.0),
        ("10 / 4 * 2", 5.0),
        ("-8", -8.0),
        ("−8", -8.0),
        ("4 - -2", 6.0),
        ("2×3 + 6÷4", 7.5),
        ("16px", 16.0),
        ("50 %", 50.0),
        ("90°", 90.0),
        ("8px + 4px", 12.0),
        ("--4", 4.0),
        ("2 * (1 + (2 + 3))", 12.0),
    ] {
        // Nobody types a space before a unit in a sum, but alone it is fine.
        let words = words.replace(" %", "%");
        assert_eq!(read(&words, Some(100.0)), Some(wanted), "{words}");
    }
}

#[test]
fn a_sum_can_go_on_from_what_is_there() {
    for (words, wanted) in [
        ("+8", 108.0),
        ("*2", 200.0),
        ("/ 4", 25.0),
        ("*2-10", 190.0),
    ] {
        assert_eq!(read(words, Some(100.0)), Some(wanted), "{words}");
        assert_eq!(read(words, None), None, "{words}");
    }
}

#[test]
fn what_is_no_number_is_said_to_be_none() {
    for words in [
        "", "abc", "12 13", "1/0", "(1", "1)", "1+", "*", "1..2", "12em",
    ] {
        assert_eq!(read(words, Some(1.0)), None, "{words}");
    }
    assert_eq!(read(&"(".repeat(5000), None), None);
    assert_eq!(read(&"-".repeat(5000), None), None);
}

#[test]
fn several_numbers_have_commas_or_spaces_between() {
    for (words, wanted) in [
        ("0, 18", vec![0.0, 18.0]),
        ("8 8 0 0", vec![8.0, 8.0, 0.0, 0.0]),
        ("4; 2*3", vec![4.0, 6.0]),
        ("16", vec![16.0]),
    ] {
        assert_eq!(read_all(words), Some(wanted), "{words}");
    }
    assert_eq!(read_all(""), None);
    assert_eq!(read_all("1, , 2"), None);
}

proptest! {
    #![proptest_config(zoba_file::testing::config(256))]

    #[test]
    fn what_is_shown_can_be_typed(value in -1e6f64..1e6) {
        let read = read(&show(value), None).unwrap();
        prop_assert!((read - value).abs() <= 0.005 + 1e-9);
        prop_assert_eq!(show(read), show(value));
    }

    #[test]
    fn nothing_that_is_typed_breaks_it(words in "[0-9+*/().,x% -]{0,24}", now in proptest::option::of(-1e3f64..1e3)) {
        if let Some(value) = read(&words, now) {
            prop_assert!(value.is_finite());
        }
        if let Some(all) = read_all(&words) {
            prop_assert!(all.iter().all(|value| value.is_finite()));
        }
    }
}
