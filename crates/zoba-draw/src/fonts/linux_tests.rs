//
//  Zoba
//  linux_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the fonts Linux has instead of a Mac's.

use super::*;

#[test]
fn what_a_mac_has_is_found_under_another_name() {
    assert_eq!(own_name("System-UI"), FONT);
    assert_eq!(own_name("-apple-system"), FONT);
    // Nothing is known of these, so they stay as they are.
    assert_eq!(own_name("Roboto"), "Roboto");
    for (name, own) in HERE.iter() {
        assert!(
            own == FONT || installed(own).as_deref() == Some(own),
            "{name} is {own}, which isn't there"
        );
        assert!(INSTEAD.iter().any(|(names, _)| names.contains(name)));
    }
    let same = |one: &str, other: &str| assert_eq!(own_name(one), own_name(other));
    same("serif", "Times");
    same("sans-serif", "Helvetica");
    same("ui-monospace", "Menlo");
}
