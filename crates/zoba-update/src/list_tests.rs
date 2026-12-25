//
//  Zoba
//  list_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::{collection::btree_map, prelude::*};
use zoba_file::testing::config;

use super::*;

/// The lines of a release that has files of these kinds.
fn lines(version: Version, files: &BTreeMap<String, [u8; 32]>) -> String {
    let line =
        |(kind, sum): (&String, &[u8; 32])| format!("{}  Zoba-{version}-{kind}\n", Sum(*sum));
    files.iter().map(line).collect()
}

#[test]
fn a_real_list_says_the_version_and_each_file() {
    let text = "\
        9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08  Zoba-0.3.0-linux-x64.AppImage\n\
        60303ae22b998861bce3b28f33eec1be758a213c86c93c076dbe9f558c11c752  Zoba-0.3.0-macos-arm64.tar.xz\n";
    let list = List::read(text).unwrap();
    assert_eq!(list.version().to_string(), "0.3.0");
    let (name, sum) = list.file("linux-x64.AppImage").unwrap();
    assert_eq!(name, "Zoba-0.3.0-linux-x64.AppImage");
    assert_eq!(sum, Sum::of(b"test"));
    assert_eq!(list.file("linux-arm64.AppImage"), None);
}

#[test]
fn it_reads_past_what_it_doesnt_know() {
    let sum = Sum::of(b"test");
    let text = format!(
        "# Zoba\n\nneeds macos 15.0\n{sum}  notes.txt\n{sum} *Zoba-1.2.3-windows-x64.zip\r\n\
         {sum}  Zoba-1.2.3\nzz{}  Zoba-9.9.9-macos-x64.dmg\n{sum}  Zoba-next-macos-x64.dmg\n\
         {}é  Zoba-9.9.9-a\n",
        &sum.to_string()[2..],
        &sum.to_string()[2..],
    );
    let list = List::read(&text).unwrap();
    assert_eq!(list.version().to_string(), "1.2.3");
    assert_eq!(list.file("windows-x64.zip").unwrap().1, sum);
    assert_eq!(list.files.len(), 1);
}

#[test]
fn it_is_of_no_use_without_files_or_with_two_versions() {
    assert_eq!(List::read("").unwrap_err(), BadList::Empty);
    assert_eq!(
        List::read("<html>Not Found</html>")
            .unwrap_err()
            .to_string(),
        "it has no files"
    );
    let sum = Sum::of(b"");
    let two = format!("{sum}  Zoba-1.2.3-a\n{sum}  Zoba-1.2.4-b\n");
    assert_eq!(
        List::read(&two).unwrap_err().to_string(),
        "it has files of both 1.2.3 and 1.2.4"
    );
}

proptest! {
    #![proptest_config(config(128))]

    #[test]
    fn whatever_is_in_a_list_is_found_again(
        numbers in (0u32..100, 0u32..100, 0u32..100),
        files in btree_map("[a-z]{1,8}-[a-z0-9]{1,5}(\\.[a-zA-Z]{1,8}){1,2}", any::<[u8; 32]>(), 1..12),
    ) {
        let version = Version::read(&format!("{}.{}.{}", numbers.0, numbers.1, numbers.2)).unwrap();
        let list = List::read(&lines(version, &files)).unwrap();
        prop_assert_eq!(list.version(), version);
        prop_assert_eq!(list.files.len(), files.len());
        for (kind, sum) in &files {
            let (name, found) = list.file(kind).unwrap();
            prop_assert_eq!(name, format!("Zoba-{version}-{kind}"));
            prop_assert_eq!(found, Sum(*sum));
        }
    }

    #[test]
    fn no_text_makes_it_stumble(text in "(\\PC|\n| ){0,200}") {
        let _ = List::read(&text);
    }
}
