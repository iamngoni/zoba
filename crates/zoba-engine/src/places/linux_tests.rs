//
//  Zoba
//  linux_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the XDG folders.

use proptest::prelude::*;
use zoba_file::testing::config;

use super::*;

#[test]
fn everything_is_in_the_usual_folders() {
    let own = in_home(Path::new("/home/tari"));
    assert_eq!(own.data, Path::new("/home/tari/.local/share/zoba"));
    assert_eq!(own.web(), Path::new("/home/tari/.cache/zoba/Web"));
    assert_eq!(own.designs, Path::new("/home/tari/Documents/Zoba"));
    let copies = Path::new("/home/tari/.local/share/zoba/Backups");
    assert_eq!(own.backups.as_deref(), Some(copies));
}

#[test]
fn the_folder_for_documents_is_the_one_the_desktop_uses() {
    let home = Path::new("/home/tari");
    let read = |said: &str| documents(said, home);
    let said = "# made by xdg-user-dirs\nXDG_DESKTOP_DIR=\"$HOME/Tisch\"\n\
                XDG_DOCUMENTS_DIR=\"$HOME/Dokumente\"\n";
    assert_eq!(read(said), Some("/home/tari/Dokumente".into()));
    assert_eq!(
        read("XDG_DOCUMENTS_DIR=\"/data/papers\""),
        Some("/data/papers".into())
    );
    for said in [
        "",
        "XDG_DOCUMENTS_DIR=\"$HOME/\"",
        "XDG_DOCUMENTS_DIR=\"papers\"",
        "#XDG_DOCUMENTS_DIR=\"/data\"",
    ] {
        assert_eq!(read(said), None, "{said}");
    }
}

#[test]
fn a_folder_has_to_be_a_whole_path() {
    assert_eq!(whole(Some("/data".into())), Some("/data".into()));
    assert_eq!(whole(Some("data".into())), None);
    assert_eq!(whole(Some("".into())), None);
    assert_eq!(whole(None), None);
}

proptest! {
    #![proptest_config(config(64))]

    #[test]
    fn whatever_the_desktop_wrote_gives_a_whole_path_or_none(said in "(XDG_DOCUMENTS_DIR=)?.{0,40}") {
        let own = documents(&said, Path::new("/home/tari"));
        prop_assert!(own.is_none_or(|own| own.is_absolute()));
    }
}
