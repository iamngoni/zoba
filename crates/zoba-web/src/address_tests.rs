//
//  Zoba
//  address_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for reading what people write when they mean a page.

use std::fs;

use proptest::prelude::*;

use super::*;
use crate::{Screen, testing::browser};

fn of(words: &str) -> Option<String> {
    address_of(words, Path::new("/nowhere"))
}

#[test]
fn addresses_are_read_as_people_write_them() {
    for (words, is) in [
        ("zoba.dev", "https://zoba.dev"),
        (" zoba.dev/docs?a=1#b ", "https://zoba.dev/docs?a=1#b"),
        ("http://zoba.dev", "http://zoba.dev"),
        ("HTTPS://zoba.dev", "HTTPS://zoba.dev"),
        ("example.com:8080/a", "https://example.com:8080/a"),
        ("localhost", "http://localhost"),
        ("localhost:3000", "http://localhost:3000"),
        ("localhost:3000/a:b", "http://localhost:3000/a:b"),
        ("127.0.0.1:5173/x", "http://127.0.0.1:5173/x"),
        ("192.168.1.20", "http://192.168.1.20"),
        ("[::1]:80", "http://[::1]:80"),
        ("printer.local", "http://printer.local"),
        ("studio:3000", "http://studio:3000"),
        ("about:blank", "about:blank"),
        ("data:text/html,<p>Hi", "data:text/html,<p>Hi"),
        ("view-source:https://a.b", "view-source:https://a.b"),
    ] {
        assert_eq!(of(words).as_deref(), Some(is), "{words}");
    }
    for words in [
        "",
        "  ",
        "pricing",
        "the pricing page",
        "a b.c",
        ".com",
        "zoba.",
        "a\u{0}.b",
    ] {
        assert_eq!(of(words), None, "{words:?}");
    }
}

#[test]
fn files_are_found_where_they_are() {
    let folder = tempfile::tempdir().unwrap();
    let here = folder.path();
    fs::create_dir_all(here.join("site/dist")).unwrap();
    for name in ["a page#1.html", "page.html", "site/dist/index.html"] {
        fs::write(here.join(name), "").unwrap();
    }
    let of = |words: &str| address_of(words, here).unwrap();
    let is = |name: &str| format!("{}/{name}", of_file(here));
    assert_eq!(of("page.html"), is("page.html"));
    assert_eq!(of("./page.html?x=1#there"), is("page.html?x=1#there"));
    assert_eq!(of("a page#1.html"), is("a%20page%231.html"));
    assert_eq!(of("site/dist"), is("site/dist/index.html"));
    assert_eq!(of("site"), is("site"));
    // One that isn't there is only a file when it can be nothing else.
    assert_eq!(of("./gone.html"), is("gone.html"));
    assert_eq!(address_of("gone", here), None);
    assert_eq!(of("gone.HTML?a"), is("gone.HTML?a"));
    assert_eq!(of("site.dev"), "https://site.dev");
    // Windows puts the drive before it that `here` is on, such as `/C:`.
    let drive = if cfg!(windows) { &is("")[7..10] } else { "" };
    let gone = format!("file://{drive}/gone/page.html");
    assert_eq!(of("/gone/page.html"), gone);
    let home = of_file(&std::env::home_dir().unwrap());
    assert_eq!(
        of("~/no such page.html"),
        format!("{home}/no%20such%20page.html")
    );
}

#[test]
fn a_browser_finds_the_files() {
    let folder = tempfile::tempdir().unwrap();
    // Names on Windows have no `?`.
    let end = if cfg!(windows) { "" } else { "?" };
    let path = folder.path().join(format!("100% ä #1{end}.html"));
    fs::write(&path, "<title>Found</title>").unwrap();
    let page = browser().open(Screen::default()).unwrap();
    let address = address_of(&path.to_string_lossy(), Path::new("/")).unwrap();
    page.go(&address, std::time::Duration::from_secs(10))
        .unwrap();
    assert_eq!(page.run("document.title").unwrap(), "Found");
}

#[test]
fn an_address_leads_back_to_its_file() {
    let of = |address: &str| path_of(address).map(|own| own.to_string_lossy().into_owned());
    assert_eq!(of("https://zoba.dev/a.html"), None);
    assert_eq!(
        of("file:///a/b%20c.html?x=1#top").as_deref(),
        Some("/a/b c.html")
    );
    assert_eq!(of("file:///C:/a/b.html").as_deref(), Some("C:/a/b.html"));
    // What isn't a number stays as it is.
    assert_eq!(unescaped("100%zz %C3%A4 %"), "100%zz ä %");
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 512,
        rng_seed: proptest::test_runner::RngSeed::Fixed(12),
        ..ProptestConfig::default()
    })]

    #[test]
    fn whatever_a_file_is_called_its_address_leads_to_it(name in "[^/\\\\\\x00]{1,20}") {
        let path = Path::new("/a folder").join(name);
        prop_assert_eq!(path_of(&of_file(&path)), Some(path));
    }

    #[test]
    fn whatever_is_written_stays_in_the_address(words in "[ -~]{0,30}") {
        if let Some(own) = of(&words) {
            let words = words.trim();
            let is_file = own.starts_with("file://") && !words.starts_with("file:");
            prop_assert!(is_file || own.ends_with(words), "{own}");
            prop_assert!(has_scheme(&own), "{own}");
            // Reading it again changes nothing.
            prop_assert_eq!(of(&own), Some(own.clone()));
        }
    }
}
