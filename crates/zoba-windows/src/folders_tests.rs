//
//  Zoba
//  folders_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the folders Windows knows.

use super::*;

#[test]
fn every_user_has_these() {
    let all = [
        Folder::LocalAppData,
        Folder::Documents,
        Folder::ProgramFiles,
        Folder::ProgramFilesX86,
    ];
    for own in all {
        let path = folder(own).unwrap();
        assert!(path.is_absolute(), "{path:?}");
    }
    let data = folder(Folder::LocalAppData).unwrap();
    assert_eq!(
        data,
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
    );
}

#[test]
fn not_everybody_has_a_onedrive() {
    // Whether there is one or not, there is an answer.
    let own = folder(Folder::OneDrive);
    assert!(own.is_none_or(|own| own.is_absolute()));
}
