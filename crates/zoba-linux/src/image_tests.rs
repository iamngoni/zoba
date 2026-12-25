//
//  Zoba
//  image_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for finding the `AppImage` a program came out of.

use std::{fs, os::unix::fs::symlink};

use tempfile::tempdir;

use super::*;

#[test]
fn a_program_in_the_folder_of_an_image_belongs_to_it() {
    let kept = tempdir().unwrap();
    let folder = kept.path().join(".mount_Zoba1a2b3c");
    let program = folder.join("usr/bin/zoba");
    fs::create_dir_all(folder.join("usr/bin")).unwrap();
    fs::write(&program, "").unwrap();
    let image = kept.path().join("Zoba.AppImage");
    // Somebody deleted it meanwhile.
    assert_eq!(image_of(&program, &folder, image.clone()), None);
    fs::write(&image, "").unwrap();
    let found = image_of(&program, &folder, image.clone());
    assert_eq!(found, Some(image.clone()));
    // The folder for such things can be a link to another.
    let link = kept.path().join("link");
    symlink(&folder, &link).unwrap();
    assert_eq!(image_of(&program, &link, image.clone()), Some(image));
}

#[test]
fn an_editor_that_is_an_image_is_not_ours() {
    let kept = tempdir().unwrap();
    let editor = kept.path().join(".mount_Editor");
    let installed = kept.path().join("bin");
    for folder in [&editor, &installed] {
        fs::create_dir(folder).unwrap();
    }
    let program = installed.join("zoba");
    fs::write(&program, "").unwrap();
    let image = kept.path().join("Editor.AppImage");
    fs::write(&image, "").unwrap();
    assert_eq!(image_of(&program, &editor, image.clone()), None);
    // Its folder is gone.
    let gone = kept.path().join("gone");
    assert_eq!(image_of(&program, &gone, image), None);
}

#[test]
fn these_tests_come_out_of_none() {
    assert_eq!(own_image(), None);
}
