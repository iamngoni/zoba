//
//  Zoba
//  version_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::prelude::*;
use zoba_file::testing::config;

use super::*;

#[test]
fn this_one_is_what_cargo_says() {
    assert_eq!(Version::OWN.to_string(), env!("CARGO_PKG_VERSION"));
}

#[test]
fn only_three_plain_numbers_are_a_version() {
    assert_eq!(Version::read("0.3.12"), Some(Version([0, 3, 12])));
    let wrong = [
        "",
        "1",
        "1.2",
        "1.2.3.4",
        "1.2.",
        ".1.2",
        "1..2",
        "v1.2.3",
        "1.2.3-dev",
        "1.2.3 ",
        "01.2.3",
        "1.2.03",
        "+1.2.3",
        "1.-2.3",
        "1.2.99999999999",
        "1.2.x",
        "١.٢.٣",
    ];
    for wrong in wrong {
        assert_eq!(Version::read(wrong), None, "{wrong:?}");
    }
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn a_version_reads_as_it_is_written(numbers: [u32; 3]) {
        let version = Version(numbers);
        prop_assert_eq!(Version::read(&version.to_string()), Some(version));
    }

    #[test]
    fn the_first_number_that_differs_says_which_is_newer(
        same in 0u32..9, less in 0u32..99, by in 1u32..99, one: u32, other: u32,
    ) {
        let more = less + by;
        prop_assert!(Version([less, one, other]) < Version([more, other, one]));
        prop_assert!(Version([same, less, one]) < Version([same, more, other]));
        prop_assert!(Version([same, same, less]) < Version([same, same, more]));
    }
}
