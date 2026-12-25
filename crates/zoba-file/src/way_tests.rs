//
//  Zoba
//  way_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the way from one file to another.

use proptest::prelude::*;

use super::*;

#[test]
fn the_way_to_another_file_moves_with_both() {
    let way = |from: &str, to: &str| relative(Path::new(from), Path::new(to));
    assert_eq!(way("/a/b", "/a/b/kit.zob"), "kit.zob");
    assert_eq!(way("/a/b", "/a/kit/ui.zob"), "../kit/ui.zob");
    assert_eq!(way("/a/b/c", "/a/ui.zob"), "../../ui.zob");
    // Nothing is shared but the disk.
    assert_eq!(way("/a/b", "/c/ui.zob"), "/c/ui.zob");
    let there = |from: &str, way: &str| absolute(Path::new(from), way);
    assert_eq!(there("/a/b", "./kit.zob"), Path::new("/a/b/kit.zob"));
    assert_eq!(there("/a/b", "/c/ui.zob"), Path::new("/c/ui.zob"));
}

#[cfg(windows)]
#[test]
fn a_way_is_written_the_same_on_windows() {
    let way = |from: &str, to: &str| relative(Path::new(from), Path::new(to));
    assert_eq!(way(r"C:\a\b", r"C:\a\kit\ui.zob"), "../kit/ui.zob");
    assert_eq!(way(r"C:\Users\Rudo", r"c:\users\rudo\ui.zob"), "ui.zob");
    // Another disk, or another folder that somebody shares.
    assert_eq!(way(r"C:\a\b", r"D:\a\ui.zob"), r"D:\a\ui.zob");
    assert_eq!(way(r"C:\a", r"C:\b\ui.zob"), r"C:\b\ui.zob");
    assert_eq!(way(r"\\pc\one\a", r"\\pc\one\a\ui.zob"), "ui.zob");
    assert_eq!(
        way(r"\\pc\one\a", r"\\pc\two\a\ui.zob"),
        r"\\pc\two\a\ui.zob"
    );
    let there = |from: &str, way: &str| absolute(Path::new(from), way);
    assert_eq!(
        there(r"C:\a\b", "../kit/ui.zob").display().to_string(),
        r"C:\a\kit\ui.zob"
    );
    assert_eq!(there(r"C:\a", r"D:\ui.zob"), Path::new(r"D:\ui.zob"));
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        rng_seed: proptest::test_runner::RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    /// The way from a folder to a file always leads there.
    #[test]
    fn a_way_leads_to_the_file(
        from in proptest::collection::vec("[ab]", 1..5),
        to in proptest::collection::vec("[ab]", 1..5),
    ) {
        let folder = PathBuf::from("/").join(from.join("/"));
        let file = PathBuf::from("/").join(to.join("/")).join("ui.zob");
        prop_assert_eq!(absolute(&folder, &relative(&folder, &file)), file);
    }
}
