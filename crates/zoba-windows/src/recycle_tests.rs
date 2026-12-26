//
//  Zoba
//  recycle_tests.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the Recycle Bin. There is only the real one, and that is none of
//! a test's business on somebody's own PC. So these are for the machines at
//! GitHub, which say `CI`, and they take out what they put in.

use std::{env, fs::OpenOptions, os::windows::fs::OpenOptionsExt as _};

use tempfile::{TempDir, tempdir};
use windows::{Win32::UI::Shell::COPYENGINE_E_CANCELLED, core::Error};

use super::*;

/// A folder with a file in it, unless this is somebody's own PC.
fn there(name: &str) -> Option<(TempDir, PathBuf)> {
    env::var_os("CI")?;
    let folder = tempdir().unwrap();
    let file = folder.path().join(name);
    fs::write(&file, name).unwrap();
    Some((folder, file))
}

/// The files in the Recycle Bin that are there because of this one. There are
/// two: the file, and what is known about it.
fn kept(own: &Binned) -> Vec<PathBuf> {
    let at = Path::new(&own.0);
    assert!(at.starts_with(r"C:\$Recycle.Bin"), "{own:?}");
    let name = at.file_stem().unwrap().to_str().unwrap();
    let name = name.strip_prefix("$R").unwrap();
    let all = fs::read_dir(at.parent().unwrap()).unwrap();
    let all = all.map(|own| own.unwrap().path());
    all.filter(|own| own.to_str().unwrap().contains(name))
        .collect()
}

#[test]
fn a_file_goes_there_and_comes_back() {
    // What a file is called is a matter of taste, and so is hiding its ending.
    for name in ["one.zob", "Café v1.2 (final).zob", "none"] {
        let Some((_folder, file)) = there(name) else {
            return;
        };
        let own = recycle(&file).unwrap();
        assert!(!file.exists(), "{own:?}");
        assert_eq!(kept(&own).len(), 2, "{own:?}");
        // Another one that has its place by now stays, and so does this one.
        fs::write(&file, "another").unwrap();
        let taken = own.put_back(&file).unwrap_err();
        assert_eq!(taken.kind(), io::ErrorKind::AlreadyExists, "{taken}");
        assert_eq!(fs::read_to_string(&file).unwrap(), "another");
        fs::remove_file(&file).unwrap();
        own.put_back(&file).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), name);
        // Nothing is left there of either.
        assert_eq!(kept(&own), Vec::<PathBuf>::new());
        let gone = own.put_back(&file.with_file_name("two.zob")).unwrap_err();
        assert_eq!(gone.kind(), io::ErrorKind::NotFound, "{gone}");
    }
}

#[test]
fn a_file_that_zoba_has_open_goes_too() {
    let Some((_folder, file)) = there("open.zob") else {
        return;
    };
    let held = fs::File::open(&file).unwrap();
    let own = recycle(&file).unwrap();
    assert!(!file.exists());
    own.put_back(&file).unwrap();
    drop(held);
    assert_eq!(fs::read_to_string(&file).unwrap(), "open.zob");
}

#[test]
fn a_file_stays_when_it_cannot_go() {
    let Some((folder, file)) = there("held.zob") else {
        return;
    };
    // Somebody has it for themselves.
    let held = OpenOptions::new().read(true).share_mode(0).open(&file);
    let error = recycle(&file).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::ResourceBusy, "{error}");
    drop(held);
    assert_eq!(fs::read_to_string(&file).unwrap(), "held.zob");
    let gone = recycle(&folder.path().join("gone.zob")).unwrap_err();
    assert_eq!(gone.kind(), io::ErrorKind::NotFound, "{gone}");
}

/// Disks on a network have no Recycle Bin. Windows would delete it for good.
#[test]
fn a_file_on_a_network_stays() {
    let Some((_folder, file)) = there("far.zob") else {
        return;
    };
    let rest = plain(&file.canonicalize().unwrap());
    let rest = rest.to_str().unwrap().strip_prefix(r"C:\").unwrap();
    let far = Path::new(r"\\localhost\C$").join(rest);
    assert!(far.is_file(), "{}", far.display());
    let error = recycle(&far).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::Unsupported, "{error}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "far.zob");
}

#[test]
fn what_goes_wrong_has_words() {
    let of = |code| said(&Error::from(code));
    let full = of(COPYENGINE_E_RECYCLE_SIZE_TOO_BIG);
    assert_eq!(full.to_string(), "it is too big for the Recycle Bin");
    let long = of(COPYENGINE_E_RECYCLE_PATH_TOO_LONG);
    assert_eq!(long.kind(), io::ErrorKind::InvalidFilename);
    let denied = of(COPYENGINE_E_REQUIRES_ELEVATION);
    assert_eq!(denied.kind(), io::ErrorKind::PermissionDenied);
    let gone = of(COPYENGINE_E_PATH_NOT_FOUND_SRC);
    assert_eq!(gone.kind(), io::ErrorKind::NotFound);
    let nowhere = of(windows::Win32::Foundation::S_OK);
    assert!(nowhere.to_string().ends_with("nobody knows where"));
    // Windows has words for the others, whatever they are.
    assert!(!of(COPYENGINE_E_CANCELLED).to_string().is_empty());
}
