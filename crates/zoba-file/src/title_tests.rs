//
//  Zoba
//  title_tests.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::prelude::*;

use super::*;
use crate::testing::config;

#[test]
fn a_title_becomes_a_name_for_a_file() {
    for (title, name) in [
        ("Rent", "Rent"),
        ("  Home / dark  ", "Home - dark"),
        ("Café: menu?", "Café- menu-"),
        ("two\nlines\there", "two lines here"),
        (".hidden.", "hidden"),
        ("version 1.2", "version 1.2"),
        (" . ", ""),
        ("", ""),
    ] {
        assert_eq!(file_title(title), name, "{title:?}");
    }
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn no_letter_is_in_the_way(title in any::<String>()) {
        let name = file_title(&title);
        prop_assert!(!name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']));
        prop_assert!(!name.chars().any(char::is_control));
        prop_assert!(!name.starts_with(['.', ' ']) && !name.ends_with(['.', ' ']));
        // It is clean by then.
        prop_assert_eq!(file_title(&name), name);
    }
}
