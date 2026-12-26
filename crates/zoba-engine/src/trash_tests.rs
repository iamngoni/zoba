//
//  Zoba
//  trash_tests.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for throwing files away, and having them back.

use tempfile::tempdir;

use super::*;

/// What was thrown away as it is now, and the note about it when there is one.
/// Nobody but Windows can look into the Recycle Bin.
fn kept(thrown: &Thrown) -> Vec<&PathBuf> {
    match &thrown.there {
        There::File { at, note } => [at].into_iter().chain(note).collect(),
        #[cfg(windows)]
        There::Binned(_) => Vec::new(),
    }
}

#[test]
fn a_file_comes_back_out_of_a_folder() {
    let folder = tempdir().unwrap();
    let file = folder.path().join("one.zob");
    fs::write(&file, "one").unwrap();
    let kept = folder.path().join("Trash");
    let trash = Trash::Folder(kept.clone());
    let thrown = trash.throw(&file, 0).unwrap();
    assert!(!file.exists());
    assert_eq!(thrown.path, file);
    thrown.put_back().unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "one");
    // Nothing is left of it there.
    for own in ["files", "info"] {
        assert_eq!(fs::read_dir(kept.join(own)).unwrap().count(), 0);
    }
}

/// The Trash of whoever sits here is none of a test's business. So this one is
/// for the machines at GitHub, which say `CI`, and takes out what it puts in.
#[test]
fn a_file_comes_back_out_of_the_real_one() {
    if std::env::var_os("CI").is_none() {
        return;
    }
    let folder = tempdir().unwrap();
    let name = format!("zoba test {:08x}.zob", fastrand::u32(..));
    let file = crate::real(folder.path()).unwrap().join(name);
    fs::write(&file, "one").unwrap();
    let thrown = Trash::System.throw(&file, 0).unwrap();
    assert!(!file.exists());
    if let Some(at) = kept(&thrown).first() {
        assert_eq!(fs::read_to_string(at).unwrap(), "one");
        assert_ne!(at.parent(), file.parent());
    }
    // It isn't put over another one.
    fs::write(&file, "two").unwrap();
    let taken = thrown.put_back().unwrap_err();
    assert_eq!(taken.kind(), io::ErrorKind::AlreadyExists, "{taken}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "two");
    fs::remove_file(&file).unwrap();
    thrown.put_back().unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "one");
    assert!(!kept(&thrown).iter().any(|own| own.exists()));
    // It is there only once.
    let gone = thrown.put_back().unwrap_err();
    assert!(
        [io::ErrorKind::NotFound, io::ErrorKind::AlreadyExists].contains(&gone.kind()),
        "{gone}"
    );
    let missing = Trash::System.throw(&folder.path().join("gone.zob"), 0);
    assert!(missing.is_err(), "{missing:?}");
}
