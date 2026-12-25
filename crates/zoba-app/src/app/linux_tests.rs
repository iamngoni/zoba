//
//  Zoba
//  linux_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what an app does on Linux.

use super::*;

#[test]
fn what_went_wrong_is_shown_as_it_is() {
    assert_eq!(plain("a < b & c > d"), "a &lt; b &amp; c &gt; d");
}

#[test]
fn programs_are_looked_for_where_linux_has_them() {
    let folders = usual_folders(Path::new("/home/me"));
    assert_eq!(folders[0], Path::new("/home/me/.local/bin"));
    assert!(folders.contains(&"/snap/bin".into()));
    assert_eq!(
        commands_beside(Path::new("/opt/zoba")),
        [Path::new("/opt/zoba/zoba")]
    );
}
