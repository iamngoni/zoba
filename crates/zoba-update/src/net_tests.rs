//
//  Zoba
//  net_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::cell::Cell;

use proptest::prelude::*;

use super::*;
use crate::testing::{Mishap, Site};

const NAME: &str = "Zoba-0.3.0-a.bin";
const PART: &str = "/v0.3.0/Zoba-0.3.0-a.bin";

/// Bytes that are different everywhere.
fn bytes(count: u32) -> Vec<u8> {
    (0..count).flat_map(u32::to_le_bytes).collect()
}

fn version() -> Version {
    Version::read("0.3.0").unwrap()
}

/// A place with one file in its newest release, and a folder.
fn site(file: &[u8]) -> (Site, tempfile::TempDir) {
    let site = Site::new();
    site.publish("0.3.0", &[("a.bin", file)]);
    (site, tempfile::tempdir().unwrap())
}

/// Fetches that file, and says how it went.
fn fetch(site: &Site, file: &[u8], folder: &Path) -> Result<(), CantUpdate> {
    let mut on = |_| ControlFlow::Continue(());
    let sum = Sum::of(file);
    let to = folder.join(NAME);
    site.releases().file(version(), (NAME, sum), &to, &mut on)
}

#[test]
fn it_finds_the_newest_list_and_who_signed_it() {
    let (site, _) = site(b"Zoba");
    let (list, signature) = site.releases().newest().unwrap();
    let sum = Sum::of(b"Zoba");
    assert_eq!(list, format!("{sum}  {NAME}\n").into_bytes());
    assert!(crate::testing::keys().signed(&list, &signature));
}

#[test]
fn a_list_that_nobody_signed_is_not_one() {
    let (site, _) = site(b"Zoba");
    site.take_away("0.3.0", "SHA256SUMS.sig");
    let wrong = site.releases().newest().unwrap_err();
    assert!(matches!(wrong, CantUpdate::NotSigned));
    site.take_away("0.3.0", "SHA256SUMS");
    let wrong = site.releases().newest().unwrap_err();
    assert_eq!(wrong.to_string(), "GitHub answered with 404");
}

#[test]
fn a_list_is_asked_for_again_when_the_other_side_is_busy() {
    let (site, _) = site(b"Zoba");
    site.go_wrong(&[Mishap::Refuse(503), Mishap::Cut(3)]);
    site.releases().newest().unwrap();
    site.go_wrong(&[Mishap::Refuse(503); 3]);
    let wrong = site.releases().newest().unwrap_err();
    assert_eq!(wrong.to_string(), "GitHub answered with 503");
}

#[test]
fn a_list_as_long_as_a_book_is_refused() {
    let (site, _) = site(b"Zoba");
    site.put("0.3.0", "SHA256SUMS", &vec![b'a'; 100_000]);
    let wrong = site.releases().newest().unwrap_err();
    assert!(wrong.to_string().contains("limit"), "{wrong}");
}

#[test]
fn a_file_arrives_whole_and_is_never_fetched_twice() {
    let file = bytes(80_000);
    let (site, folder) = site(&file);
    let seen = Cell::new(0);
    let mut hear = |now: Progress| {
        assert!(now.here >= seen.get());
        assert_eq!(now.all, Some(320_000));
        seen.set(now.here);
        ControlFlow::Continue(())
    };
    let to = folder.path().join(NAME);
    let own = (NAME, Sum::of(&file));
    let releases = site.releases();
    releases.file(version(), own, &to, &mut hear).unwrap();
    assert_eq!(seen.get(), 320_000);
    assert_eq!(fs::read(&to).unwrap(), file);
    releases.file(version(), own, &to, &mut hear).unwrap();
    assert_eq!(site.asked(), [PART]);
    // Somebody was at it meanwhile.
    fs::write(&to, "x").unwrap();
    fetch(&site, &file, folder.path()).unwrap();
    assert_eq!(fs::read(&to).unwrap(), file);
}

#[test]
fn it_goes_on_where_the_connection_broke() {
    let file = bytes(100_000);
    let (site, folder) = site(&file);
    let mishaps = [
        Mishap::Cut(100_000),
        Mishap::Refuse(500),
        Mishap::Cut(0),
        Mishap::Stall(50_000),
        Mishap::Cut(200_000),
    ];
    site.go_wrong(&mishaps);
    fetch(&site, &file, folder.path()).unwrap();
    assert_eq!(fs::read(folder.path().join(NAME)).unwrap(), file);
    let asked = site.asked();
    let wanted = [
        "",
        " from 100000",
        " from 100000",
        " from 100000",
        " from 150000",
        " from 350000",
    ];
    assert_eq!(asked, wanted.map(|from| format!("{PART}{from}")));
}

#[test]
fn it_gives_up_when_nothing_comes_and_goes_on_another_day() {
    let file = bytes(1_000);
    let (site, folder) = site(&file);
    site.go_wrong(&[Mishap::Cut(1_000)]);
    site.go_wrong(&[Mishap::Cut(0); 7]);
    let wrong = fetch(&site, &file, folder.path()).unwrap_err();
    assert!(wrong.is_passing(), "{wrong}");
    assert_eq!(site.asked().len(), 7);
    // One of those that go wrong is left.
    fetch(&site, &file, folder.path()).unwrap();
    assert_eq!(site.asked().last().unwrap(), &format!("{PART} from 1000"));
    assert_eq!(fs::read(folder.path().join(NAME)).unwrap(), file);
}

#[test]
fn a_store_that_only_knows_whole_files_is_fine() {
    let file = bytes(1_000);
    let (site, folder) = site(&file);
    site.go_wrong(&[Mishap::Cut(1_000), Mishap::Whole]);
    fetch(&site, &file, folder.path()).unwrap();
    assert_eq!(fs::read(folder.path().join(NAME)).unwrap(), file);
    let other = tempfile::tempdir().unwrap();
    site.go_wrong(&[Mishap::Untold]);
    fetch(&site, &file, other.path()).unwrap();
    assert_eq!(fs::read(other.path().join(NAME)).unwrap(), file);
}

#[test]
fn another_part_than_the_one_it_asked_for_is_thrown_away() {
    let file = bytes(1_000);
    let (site, folder) = site(&file);
    site.go_wrong(&[Mishap::Cut(1_000), Mishap::Other]);
    fetch(&site, &file, folder.path()).unwrap();
    assert_eq!(fs::read(folder.path().join(NAME)).unwrap(), file);
    let asked = site.asked();
    assert_eq!(
        asked,
        ["", " from 1000", ""].map(|from| format!("{PART}{from}"))
    );
}

#[test]
fn a_part_of_something_else_is_fetched_anew_once() {
    let file = bytes(1_000);
    let (site, folder) = site(&file);
    let part = folder.path().join(format!("{NAME}.part"));
    // Shorter, as long, and longer than what is there.
    for wrong in [500, 4_000, 5_000] {
        fs::write(&part, vec![1; wrong]).unwrap();
        fetch(&site, &file, folder.path()).unwrap();
        let to = folder.path().join(NAME);
        assert_eq!(fs::read(&to).unwrap(), file);
        assert_eq!(site.asked().len(), 2);
        assert!(!part.exists());
        fs::remove_file(to).unwrap();
    }
    // All of it was there, and only the name wasn't right yet.
    fs::write(&part, &file).unwrap();
    fetch(&site, &file, folder.path()).unwrap();
    assert_eq!(site.asked(), [format!("{PART} from 4000")]);
}

#[test]
fn what_was_changed_on_the_way_is_never_kept() {
    let file = bytes(1_000);
    let (site, folder) = site(&file);
    let mut other = file.clone();
    other[17] ^= 1;
    site.put("0.3.0", NAME, &other);
    let wrong = fetch(&site, &file, folder.path()).unwrap_err();
    assert!(matches!(wrong, CantUpdate::Damaged));
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
}

#[test]
fn a_file_that_was_taken_away_isnt_waited_for() {
    let (site, folder) = site(b"Zoba");
    site.take_away("0.3.0", NAME);
    let wrong = fetch(&site, b"Zoba", folder.path()).unwrap_err();
    assert!(matches!(wrong, CantUpdate::Refused(404)));
    assert_eq!(site.asked().len(), 1);
}

#[test]
fn it_stops_when_it_is_told_to_and_keeps_what_it_has() {
    let file = bytes(100_000);
    let (site, folder) = site(&file);
    let mut enough = |now: Progress| match now.here {
        0..100_000 => ControlFlow::Continue(()),
        _ => ControlFlow::Break(()),
    };
    let to = folder.path().join(NAME);
    let own = (NAME, Sum::of(&file));
    let wrong = site.releases().file(version(), own, &to, &mut enough);
    assert!(matches!(wrong, Err(CantUpdate::Stopped)));
    let part = length(&folder.path().join(format!("{NAME}.part")));
    assert!((100_000..400_000).contains(&part), "{part}");
    // While it waits for the next turn, too.
    let mut never = |_| ControlFlow::Break(());
    let nobody = Releases::with("http://127.0.0.1:9", SILENCE, |_| SILENCE);
    let wrong = nobody.file(version(), own, &to, &mut never);
    assert!(matches!(wrong, Err(CantUpdate::Stopped)));
}

#[test]
fn nobody_answers_and_it_says_so() {
    let nobody = Releases::with("http://127.0.0.1:9/releases", SILENCE, |_| Duration::ZERO);
    let wrong = nobody.newest().unwrap_err();
    assert!(wrong.is_passing());
    assert!(wrong.to_string().starts_with("GitHub can't be reached: "));
}

#[test]
fn a_real_place_is_only_asked_in_private() {
    let releases = Releases::new("https://github.com/iamngoni/zoba/releases");
    assert!(releases.agent.config().https_only());
    assert!(
        !Releases::new("http://127.0.0.1")
            .agent
            .config()
            .https_only()
    );
}

#[test]
fn it_waits_longer_each_time() {
    let waits: Vec<_> = (0..=TURNS).map(pause).collect();
    assert!(waits.is_sorted());
    let all: Duration = waits.iter().sum();
    assert!((40..90).contains(&all.as_secs()), "{all:?}");
}

#[test]
fn a_part_says_where_it_starts() {
    assert_eq!(range(Some("bytes 5-9/10")), Some((5, Some(10))));
    assert_eq!(range(Some("bytes 5-9/*")), Some((5, None)));
    for wrong in [
        None,
        Some(""),
        Some("bytes */10"),
        Some("5-9/10"),
        Some("bytes x-9/10"),
    ] {
        assert_eq!(range(wrong), None);
    }
}

proptest! {
    #![proptest_config(zoba_file::testing::config(256))]

    #[test]
    fn a_share_grows_with_what_is_here(all: u64, here: u64, more: u64) {
        let share = |here| Progress { here, all: Some(all) }.percent().unwrap();
        prop_assert!(share(here) <= share(here.saturating_add(more)));
        prop_assert_eq!(share(0), 0);
        prop_assert_eq!(share(all.max(1)), 100);
        prop_assert_eq!(Progress { here, all: None }.percent(), None);
    }
}
