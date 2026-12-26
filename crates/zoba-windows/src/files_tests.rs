//
//  Zoba
//  files_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what Windows knows about files.

use std::{
    fs::{self, OpenOptions},
    process::Command,
    sync::mpsc,
};

use proptest::prelude::*;
use tempfile::tempdir;

use super::*;

#[test]
fn a_file_stays_itself() {
    let own = tempdir().unwrap();
    let [one, two] = ["one", "two"].map(|name| own.path().join(name));
    fs::write(&one, "1").unwrap();
    fs::write(&two, "2").unwrap();
    let open = |path: &Path| Identity::of(&File::open(path).unwrap()).unwrap();
    let was = open(&one);
    assert_ne!(was, open(&two));
    assert_eq!(was.disk, open(&two).disk);
    let moved = own.path().join("three");
    fs::rename(&one, &moved).unwrap();
    assert_eq!(was, open(&moved));
    fs::write(&one, "1").unwrap();
    assert_ne!(was, open(&one));
}

#[test]
fn an_open_file_says_where_it_is() {
    let own = tempdir().unwrap();
    let home = plain(&own.path().canonicalize().unwrap());
    let path = home.join("Ä one.zob");
    fs::write(&path, "1").unwrap();
    let file = File::open(&path).unwrap();
    assert_eq!(whereabouts(&file).unwrap(), path);
    // Deeper than most programs can go.
    let mut deep = home.clone();
    for _ in 0..12 {
        deep.push("a folder with quite a long name, so that it adds up");
    }
    fs::create_dir_all(&deep).unwrap();
    let there = deep.join("two.zob");
    fs::rename(&path, &there).unwrap();
    assert!(there.as_os_str().len() > 600);
    assert_eq!(whereabouts(&file).unwrap(), there);
    fs::remove_file(&there).unwrap();
    // Wherever that is, it isn't there.
    let gone = whereabouts(&file);
    assert!(gone.is_err() || !gone.unwrap().exists());
}

#[test]
fn paths_are_written_as_people_do() {
    let same = |own: &str| assert_eq!(plain(Path::new(own)), Path::new(own));
    let is = |own: &str, other: &str| assert_eq!(plain(Path::new(own)).as_os_str(), other);
    is(r"\\?\C:\one\two.zob", r"C:\one\two.zob");
    is(r"\\?\C:\", r"C:\");
    is(r"\\?\UNC\server\share\one.zob", r"\\server\share\one.zob");
    is(r"\\?\c:\com10\lpt\console.txt", r"C:\com10\lpt\console.txt");
    for own in [
        r"C:\one.zob",
        r"\\server\share\one.zob",
        "one.zob",
        r"..\one.zob",
        "",
        r"\\?\Volume{0}\one.zob",
        // Without the start, these would be something else.
        r"\\?\C:\one.\two",
        r"\\?\C:\one \two",
        r"\\?\C:\nul.zob",
        r"\\?\C:\Com1",
        r"\\?\C:\LPT³.txt",
        r"\\?\C:\conin$",
        r"\\?\C:\..\one",
        r"\\?\C:\.",
        r"\\?\C:\one/two",
    ] {
        same(own);
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(5),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// Windows sees the same place in both ways to write it.
    #[test]
    fn a_plain_path_is_the_same_place(names in prop::collection::vec("[a-z0-9. äo$]{1,8}", 1..5)) {
        let whole = format!(r"\\?\C:\{}", names.join(r"\"));
        let own = plain(Path::new(&whole));
        if own != Path::new(&whole) {
            // This reads it as every program does.
            let read = std::path::absolute(&own).unwrap();
            prop_assert_eq!(read.as_os_str().to_str().unwrap(), &whole[4..]);
        }
    }
}

#[test]
fn a_bin_is_known() {
    assert!(is_binned(Path::new(r"C:\$Recycle.Bin\S-1-5-21\$R1.zob")));
    assert!(is_binned(Path::new(r"D:\$RECYCLE.BIN\one")));
    assert!(!is_binned(Path::new(r"C:\Recycle.Bin\one.zob")));
}

#[test]
fn somebody_who_has_a_file_for_a_moment_is_waited_for() {
    let own = tempdir().unwrap();
    let path = own.path().join("one");
    fs::write(&path, "1").unwrap();
    let hold = || {
        OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)
            .unwrap()
    };
    let held = hold();
    let (tell, told) = mpsc::channel();
    thread::scope(|all| {
        all.spawn(move || {
            told.recv().unwrap();
            thread::sleep(Duration::from_millis(60));
            drop(held);
        });
        let mut tries = 0;
        let read = patiently(|| {
            tries += 1;
            if tries == 1 {
                tell.send(()).unwrap();
            }
            fs::read(&path)
        });
        assert_eq!(read.unwrap(), b"1");
        assert!(tries > 1);
    });
    // But not for ever, and then it is said plainly.
    let _held = hold();
    let error = within(Duration::from_millis(80), || fs::read(&path)).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::ResourceBusy);
    assert!(error.to_string().contains("another program"));
}

#[test]
fn other_troubles_are_told_at_once() {
    let own = tempdir().unwrap();
    let mut tries = 0;
    let error = patiently(|| {
        tries += 1;
        fs::read(own.path().join("none"))
    });
    assert_eq!(error.unwrap_err().kind(), io::ErrorKind::NotFound);
    assert_eq!(tries, 1);
    // A folder can't be read, however often one tries.
    let error = within(Duration::from_millis(50), || fs::read(own.path())).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
}

/// Who may do what with a file, as Windows spells it.
fn rights(path: &Path) -> String {
    let said = Command::new("icacls").arg(path).output().unwrap();
    let said = String::from_utf8_lossy(&said.stdout).into_owned();
    said.replace(&path.display().to_string(), "")
}

#[test]
fn a_new_file_takes_over_what_the_old_one_had() {
    let own = tempdir().unwrap();
    let [old, new] = ["old.zob", "new.zob"].map(|name| own.path().join(name));
    fs::write(&old, "old").unwrap();
    let note = |path: &Path, name: &str| {
        let mut path = path.as_os_str().to_owned();
        path.push(format!(":{name}"));
        PathBuf::from(path)
    };
    fs::write(note(&old, "tag"), "red").unwrap();
    fs::write(note(&old, "Zone.Identifier"), "[ZoneTransfer]").unwrap();
    // Everybody may read it, and only one may write, whatever its folder says.
    let user = std::env::var("USERNAME").unwrap();
    let done = Command::new("icacls")
        .arg(&old)
        .args(["/inheritance:r", "/grant:r"])
        .arg(format!("{user}:F"))
        .arg("*S-1-1-0:R")
        .output()
        .unwrap();
    assert!(done.status.success());
    let done = Command::new("attrib").arg("+h").arg(&old).status().unwrap();
    assert!(done.success());
    fs::write(&new, "new").unwrap();
    assert_ne!(rights(&new), rights(&old));
    let file = OpenOptions::new().write(true).open(&new).unwrap();
    dress_as(&File::open(&old).unwrap(), &file).unwrap();
    assert_eq!(rights(&new), rights(&old));
    assert_eq!(fs::read(&new).unwrap(), b"new");
    assert_eq!(fs::read(note(&new, "tag")).unwrap(), b"red");
    assert_eq!(
        fs::read(note(&new, "Zone.Identifier")).unwrap(),
        b"[ZoneTransfer]"
    );
    let hidden = FILE_ATTRIBUTE_HIDDEN.0;
    assert_eq!(
        fs::metadata(&new).unwrap().file_attributes() & hidden,
        hidden
    );
}

#[test]
fn a_file_with_nothing_special_stays_plain() {
    let own = tempdir().unwrap();
    let [old, new] = ["old", "new"].map(|name| own.path().join(name));
    fs::write(&old, "old").unwrap();
    fs::write(&new, "new").unwrap();
    assert!(notes(&old).is_empty());
    assert!(notes(&own.path().join("none")).is_empty());
    let before = rights(&new);
    let open = |path: &Path| File::open(path).unwrap();
    dress_as(&open(&old), &open(&new)).unwrap();
    // It may say now that they come from the folder, which they did before.
    let plain = |own: &str| own.replace("(I)", "");
    assert_eq!(plain(&rights(&new)), plain(&before));
}

#[test]
fn paths_are_understood_however_they_are_written() {
    let own = |path: &str| typed(path).display().to_string();
    for path in [
        r"C:\Users\rudo\a.zob",
        "C:/Users/rudo/a.zob",
        "/C:/Users/rudo/a.zob",
        "/C/Users/rudo/a.zob",
    ] {
        assert_eq!(own(path), r"C:\Users\rudo\a.zob");
    }
    assert_eq!(own("app/a.zob"), r"app\a.zob");
    assert_eq!(own("../a.zob"), r"..\a.zob");
    assert_eq!(own("/cd/a.zob"), r"\cd\a.zob");
    assert_eq!(own("//pc/own/a.zob"), r"\\pc\own\a.zob");
}

#[test]
fn a_file_is_renamed_unless_there_is_another() {
    let own = tempdir().unwrap();
    let [one, two] = ["one.zob", "two.zob"].map(|name| own.path().join(name));
    fs::write(&one, "1").unwrap();
    // Zoba has the file open while it does this.
    let held = File::open(&one).unwrap();
    rename_new(&one, &two).unwrap();
    assert!(!one.exists());
    assert_eq!(fs::read_to_string(&two).unwrap(), "1");
    drop(held);
    fs::write(&one, "another").unwrap();
    let taken = rename_new(&two, &one).unwrap_err();
    assert_eq!(taken.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read_to_string(&one).unwrap(), "another");
    assert_eq!(fs::read_to_string(&two).unwrap(), "1");
    let gone = rename_new(&own.path().join("three"), &own.path().join("four"));
    assert_eq!(gone.unwrap_err().kind(), io::ErrorKind::NotFound);
    let nowhere = rename_new(&one, Path::new(r"C:\"));
    assert_eq!(nowhere.unwrap_err().kind(), io::ErrorKind::InvalidFilename);
    // Only its capitals change.
    rename_new(&one, &own.path().join("One.zob")).unwrap();
    let names = fs::read_dir(own.path()).unwrap().flatten();
    let mut names: Vec<OsString> = names.map(|own| own.file_name()).collect();
    names.sort();
    assert_eq!(names, ["One.zob", "two.zob"]);
    // Deeper than most programs can go.
    let mut deep = own.path().to_owned();
    for _ in 0..12 {
        deep.push("a folder with quite a long name, so that it adds up");
    }
    fs::create_dir_all(&deep).unwrap();
    rename_new(&two, &deep.join("two.zob")).unwrap();
    assert!(deep.join("two.zob").is_file());
}
