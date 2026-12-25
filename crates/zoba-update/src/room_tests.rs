//
//  Zoba
//  room_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use super::*;

/// A folder with a few files.
fn room() -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir_all(folder.path().join("b/c")).unwrap();
    for (name, text) in [("a", "Rent"), ("b/a", "Food"), ("b/c/é", "")] {
        fs::write(folder.path().join(name), text).unwrap();
    }
    folder
}

#[test]
fn it_finds_every_file_wherever_it_is() {
    let found = files(room().path()).unwrap();
    assert_eq!(found, ["a", "b/a", "b/c/é"].map(PathBuf::from));
    let empty = tempfile::tempdir().unwrap();
    assert!(files(empty.path()).unwrap().is_empty());
    files(&empty.path().join("nowhere")).unwrap_err();
}

#[test]
fn whatever_changes_the_sum_changes() {
    let own = whole(room().path()).unwrap();
    assert_eq!(whole(room().path()).unwrap(), own);
    let changes: [fn(&Path) -> io::Result<()>; 5] = [
        |room| fs::write(room.join("a"), "Renx"),
        |room| fs::write(room.join("d"), ""),
        |room| fs::remove_file(room.join("b/c/é")),
        |room| fs::rename(room.join("a"), room.join("b/d")),
        // The same letters, only not in the same files.
        |room| {
            fs::write(room.join("a"), "Ren")?;
            fs::write(room.join("b/a"), "tFood")
        },
    ];
    for (at, change) in changes.iter().enumerate() {
        let room = room();
        change(room.path()).unwrap();
        assert_ne!(whole(room.path()).unwrap(), own, "{at}");
    }
}

#[cfg(unix)]
#[test]
fn a_link_counts_by_where_it_leads() {
    let [one, other] = [room(), room()];
    for (room, to) in [(&one, "a"), (&other, "b/a")] {
        std::os::unix::fs::symlink(to, room.path().join("link")).unwrap();
        assert_eq!(files(room.path()).unwrap().len(), 4);
    }
    assert_ne!(whole(one.path()).unwrap(), whole(other.path()).unwrap());
}
