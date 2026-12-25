//
//  Zoba
//  linux_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for files on Linux.

use super::*;

#[test]
fn every_trash_is_known() {
    for path in [
        "/home/tari/.local/share/Trash/files/home.zob",
        "/media/stick/.Trash-1000/files/home.zob",
        "/media/stick/.Trash/1000/files/home.zob",
    ] {
        assert!(is_trashed(Path::new(path)), "{path}");
    }
    for path in [
        "/home/tari/Trash/home.zob",
        "/home/tari/files/Trash.zob",
        "/home/tari/.Trashy/home.zob",
    ] {
        assert!(!is_trashed(Path::new(path)), "{path}");
    }
}
