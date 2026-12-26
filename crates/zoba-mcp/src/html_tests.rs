//
//  Zoba
//  html_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for pages that become layers.

use std::fs;

use proptest::prelude::*;
use serde_json::json;
use zoba_doc::testing::map;
use zoba_file::testing::config;
use zoba_web::Site;

use super::*;
use crate::testing::{Office, png};

fn text_of(written: &Written) -> String {
    fs::read_to_string(&written.path).unwrap()
}

fn written(html: &str) -> Written {
    let to = std::env::temp_dir();
    Written::new(html, Path::new("/my project"), None, &to).unwrap()
}

#[test]
fn a_window_is_as_large_as_somebody_says() {
    let window = |keys: Json| {
        let mut keys = map(&keys);
        let page = WebPage::take("a.html".to_owned(), Path::new("/a"), &mut keys)?;
        let screen = page.screen();
        Ok::<_, String>((screen.w, screen.h, screen.is_touched, Json::Object(keys)))
    };
    let rest = json!({"x": 4});
    assert_eq!(window(json!({"x": 4})), Ok((1440, 900, false, rest)));
    for (keys, w, h, is_touched) in [
        (json!({"w": 402}), 402, 874, false),
        (json!({"width": 800}), 800, 1194, false),
        (json!({"w": 1200}), 1200, 900, false),
        (json!({"w": 402, "h": 300}), 402, 300, false),
        (json!({"device": "phone"}), 402, 874, true),
        (json!({"device": "Tablet", "w": 700}), 700, 1194, true),
        (json!({"w": 1e9}), 10_000, 900, false),
    ] {
        assert_eq!(
            window(keys.clone()),
            Ok((w, h, is_touched, json!({}))),
            "{keys}"
        );
    }
    // That is about the layer.
    let own = json!({"w": "fill", "h": "hug"});
    assert_eq!(window(own.clone()), Ok((1440, 900, false, own)));
    assert!(window(json!({"w": 0})).unwrap_err().contains("above zero"));
    let why = window(json!({"device": "watch"})).unwrap_err();
    assert!(
        why.starts_with("`device` is one of desktop, tablet,"),
        "{why}"
    );
    assert!(why.ends_with("not `\"watch\"`"), "{why}");
}

#[test]
fn how_a_page_is_seen_is_taken_from_what_is_said() {
    let mut keys = map(&json!({"part": "#total", "dark": true, "h": 500, "opacity": 0.5}));
    let page = WebPage::take("a.dev".to_owned(), Path::new("/a"), &mut keys).unwrap();
    let is = WebPage {
        from: "a.dev".to_owned(),
        folder: "/a".into(),
        part: Some("#total".to_owned()),
        h: Some(500.0),
        is_dark: true,
        ..WebPage::default()
    };
    assert_eq!(page, is);
    assert!(page.screen().is_dark);
    assert_eq!(Json::Object(keys), json!({"opacity": 0.5}));
    let mut keys = map(&json!({"part": " "}));
    let page = WebPage::take(String::new(), Path::new("/a"), &mut keys).unwrap();
    assert_eq!(
        page,
        WebPage {
            folder: "/a".into(),
            ..WebPage::default()
        }
    );
    // Pictures of a large window have fewer pixels for each unit.
    let density = |w, h| {
        let page = WebPage {
            w: Some(w),
            h: Some(h),
            ..WebPage::default()
        };
        page.screen().density
    };
    assert!((density(1_440.0, 900.0) - 2.0).abs() < 1e-9);
    assert!((density(4_000.0, 4_000.0) - 1.0).abs() < 1e-9);
    assert!((density(9_999.0, 9_999.0) - 0.5).abs() < 1e-9);
}

#[test]
fn only_pages_are_opened() {
    let address = |from: &str| {
        let page = WebPage {
            from: from.to_owned(),
            folder: "/a".into(),
            ..WebPage::default()
        };
        page.address().map_err(|error| error.to_string())
    };
    for (from, is) in [
        ("zoba.dev", "https://zoba.dev"),
        ("HTTP://zoba.dev/", "HTTP://zoba.dev/"),
        ("localhost:3000/bills", "http://localhost:3000/bills"),
        ("data:text/html,<p>A", "data:text/html,<p>A"),
    ] {
        assert_eq!(address(from).as_deref(), Ok(is), "{from}");
    }
    for from in [
        "chrome://settings",
        "javascript:alert(1)",
        "about:blank",
        "devtools://a",
    ] {
        let why = format!("`{from}` isn't the address of a page on the web or on this computer");
        assert_eq!(address(from), Err(why));
    }
    let why = "`the bills` is neither HTML nor a file or an address that has some";
    assert_eq!(address(" the bills\n"), Err(why.to_owned()));
}

#[test]
fn a_design_is_called_after_its_page() {
    for (address, name) in [
        ("https://stripe.com/", "stripe.com"),
        ("https://www.stripe.com/pricing?a=1#b", "stripe.com pricing"),
        ("stripe.com/docs/api.html", "stripe.com docs api"),
        ("http://localhost:3000", "localhost 3000"),
        ("http://[::1]:80/a", "[ 1] 80 a"),
        (
            "https://de.wikipedia.org/wiki/B%C3%A4r",
            "de.wikipedia.org wiki Bär",
        ),
        ("https://a.dev/100%25/%zz/%", "a.dev 100% %zz %"),
        ("https://a.dev/%ff", "a.dev %ff"),
        ("file:///Users/tari/my%20bills.html#rent", "my bills"),
        ("file:///Users/tari/my%20site/index.html", "my site"),
        ("https://stripe.com/pricing/index.php", "stripe.com pricing"),
        ("file:///index.html", "index"),
        ("https://a.dev/a:b*c|d", "a.dev a b c d"),
        ("data:text/html,<p>Rent", "Page"),
        ("https://www.", "Page"),
        ("", "Page"),
    ] {
        assert_eq!(name_of(address), name, "{address}");
    }
    let long = format!("https://a.dev/{}", "bread ".repeat(50));
    assert_eq!(name_of(&long).chars().count(), 59);
}

#[test]
fn a_page_says_whether_it_may_be_one() {
    let page = |from: &str| WebPage {
        from: from.to_owned(),
        folder: "/my project".into(),
        ..WebPage::default()
    };
    for (from, name, file) in [
        (
            "www.stripe.com/pricing/",
            "stripe.com/pricing",
            "stripe.com pricing",
        ),
        ("localhost:3000/a?b", "localhost:3000/a", "localhost 3000 a"),
        ("/my project/site/index.html", "site", "site"),
        ("<div>Rent</div>", "Page", "Page"),
    ] {
        assert!(page(from).check().is_ok(), "{from}");
        assert_eq!(
            (page(from).name(), page(from).file_name()),
            (name.into(), file.into())
        );
    }
    for from in ["", "the bills", "chrome://settings"] {
        assert!(page(from).check().is_err(), "{from}");
    }
}

#[test]
fn several_pages_come_at_once_in_their_order() {
    let office = Office::new();
    let page = |from: &str| WebPage {
        from: from.to_owned(),
        folder: office.folder.clone(),
        ..WebPage::default()
    };
    let all: Vec<WebPage> = [
        "<p>One</p>",
        "chrome://settings",
        "<p>Two</p>",
        "<p>Three</p>",
    ]
    .into_iter()
    .chain(["<p>Four</p>", "<p>Five</p>"])
    .map(page)
    .collect();
    let arrived = std::sync::atomic::AtomicUsize::new(0);
    let made = office.desk.all_layers(&all, &|| {
        arrived.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    });
    let words = |own: &Result<Layers, CantTurn>| match own {
        Ok(own) => own.layer.to_string().contains("Four"),
        Err(why) => why.to_string().contains("chrome"),
    };
    let found: Vec<bool> = made.iter().map(words).collect();
    assert_eq!(found, [false, true, false, false, true, false]);
    // Also for the one that never will.
    assert_eq!(arrived.into_inner(), all.len());
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn every_name_is_one_that_a_file_can_have(address in "(https?://|file://)?.{0,90}") {
        let name = name_of(&address);
        prop_assert!(!name.is_empty() && name.chars().count() <= NAMED);
        prop_assert!(!name.contains(['<', '>', ':', '"', '/', '\\', '|', '?', '*']));
        prop_assert!(!name.contains(char::is_control));
        prop_assert!(!name.starts_with(['.', ' ']) && !name.ends_with(['.', ' ']));
    }
}

#[test]
fn a_piece_gets_a_page_around_it() {
    let own = written("<div className=\"card\">Ä</div>");
    assert!(own.is_piece && !own.has_tailwind);
    assert!(own.address().starts_with("file:///"));
    assert_eq!(own.path.extension(), Some("html".as_ref()));
    let text = text_of(&own);
    assert!(
        text.contains("<base href=\"file:///my%20project/\">"),
        "{text}"
    );
    assert!(text.contains("width:max-content"), "{text}");
    assert!(
        text.contains("<body><div class=\"card\">Ä</div></body>"),
        "{text}"
    );
    // The folder for it may not be there yet.
    let folder = tempfile::tempdir().unwrap();
    let to = folder.path().join("a/b");
    let wide = Written::new("<p>Hi</p>", Path::new("/a"), Some(300.0), &to).unwrap();
    assert!(wide.path.starts_with(&to));
    assert!(text_of(&wide).contains("width:auto"));
    let path = own.path.to_path_buf();
    drop(own);
    assert!(!path.exists());
}

#[test]
fn a_whole_page_stays_as_it_is() {
    let base = "<base href=\"file:///my%20project/\"><meta name=\"viewport\" \
                content=\"width=device-width\">";
    let set = "<meta charset=\"utf-8\">";
    for (html, is) in [
        (
            "<!DOCTYPE html><html><HEAD lang=a><title>A</title>",
            format!("<!DOCTYPE html><html><HEAD lang=a>{set}{base}<title>A</title>"),
        ),
        ("<html><body>B", format!("<html>{set}{base}<body>B")),
        ("<!doctype html>C", format!("<!doctype html>{set}{base}C")),
        ("<body>D", format!("{set}{base}<body>D")),
        (
            "<head><meta charset=latin1><base href=/x><meta name=viewport>E",
            "<head><meta charset=latin1><base href=/x><meta name=viewport>E".to_owned(),
        ),
    ] {
        let own = written(html);
        assert!(!own.is_piece);
        assert_eq!(text_of(&own), is);
    }
}

#[test]
fn tailwind_is_known_by_its_classes() {
    for (html, wants) in [
        ("<div class='flex items-center bg-slate-900/50'>", true),
        ("<div class=\"md:text-xl hover:bg-red-500\">", true),
        ("<b class='text-sm'><i class='font-semibold'>", true),
        // Others have such names too, and one alone may be anybody's.
        ("<div class='text-sm'>", false),
        (
            "<div class='row mt-3 text-center bg-primary shadow'>",
            false,
        ),
        ("<div class=card>", false),
        (
            "<style>.items-center{}</style><p class='items-center text-sm'>",
            false,
        ),
        (
            "<script src='https://cdn.tailwindcss.com'></script><p class='items-center text-sm'>",
            false,
        ),
        (
            "<link rel=\"stylesheet\" href=a.css><p class='items-center text-sm'>",
            false,
        ),
        ("<p class='bg-black-hole bg--500 text-9'>", false),
    ] {
        assert_eq!(wants_tailwind(html), wants, "{html}");
    }
    let own = written("<p class='items-center text-sm'>");
    assert!(own.has_tailwind && text_of(&own).contains(TAILWIND));
}

#[test]
fn a_page_becomes_layers_wherever_it_is() {
    let office = Office::new();
    let layers = |from: &str, own: WebPage| {
        let page = WebPage {
            from: from.to_owned(),
            folder: office.at(""),
            ..own
        };
        office.desk.layers(&page).map_err(|error| error.to_string())
    };
    let usual = WebPage::default;
    fs::write(office.at("photo.png"), png(40, 20)).unwrap();
    let piece = layers(
        "<div style='padding:10px;background:#123456'><img src=photo.png style='display:block'>",
        usual(),
    );
    let piece = piece.unwrap();
    assert_eq!(
        (
            &piece.layer["w"],
            &piece.layer["padding"],
            &piece.layer["fill"]
        ),
        (&json!(60), &json!(10), &json!("#123456"))
    );
    assert_eq!((piece.assets.len(), piece.notes.len()), (1, 0));
    let page = "<!doctype html><title>Bills</title><body style='margin:0'><p>Rent</p>";
    fs::write(office.at("bills.html"), page).unwrap();
    let small = WebPage {
        w: Some(402.0),
        ..usual()
    };
    let file = layers("bills.html", small).unwrap();
    assert_eq!(
        (&file.layer["w"], &file.layer["name"]),
        (&json!(402), &json!("Bills"))
    );
    let phone = |from: &str| {
        let phone = WebPage {
            device: Some(Device::Phone),
            ..usual()
        };
        let own = layers(from, phone).unwrap();
        (own.layer["w"].clone(), own.notes.len())
    };
    assert_eq!(phone(page), (json!(402), 0));
    assert_eq!(phone("bills.html"), (json!(980), 1));
    let site = Site::new(&[]);
    site.send("/gone", 404, "text/html", page.as_bytes());
    let gone = layers(&site.at("/gone"), usual()).unwrap();
    assert_eq!(gone.layer["w"], 1440);
    assert_eq!(
        gone.notes,
        ["The server answered 404, so this may not be the page"]
    );
    let why = layers("nothing.html", usual()).unwrap_err();
    assert!(
        why.contains("nothing.html can't be opened: there is no such file"),
        "{why}"
    );
    let empty = layers("<p></p>", usual()).unwrap_err();
    assert_eq!(empty, "The HTML shows nothing that could become a layer");
}

#[test]
fn a_part_of_a_page_becomes_layers_and_in_the_dark_if_wanted() {
    let office = Office::new();
    let page = "<!doctype html><style>body{margin:0;background:#fff}\
                @media (prefers-color-scheme:dark){body{background:#111}}\
                #total{width:300px;height:80px;border-radius:9px}</style>\
                <h1>Bills</h1><div id=total>Rent</div>";
    let layers = |part: Option<&str>, is_dark: bool| {
        let page = WebPage {
            from: page.to_owned(),
            part: part.map(str::to_owned),
            is_dark,
            ..WebPage::default()
        };
        office.desk.layers(&page).map_err(|error| error.to_string())
    };
    let total = layers(Some("#total"), false).unwrap().layer;
    assert_eq!((&total["w"], &total["h"]), (&json!(300), &json!(80)));
    // It looks as it does there, with the ground it is on.
    assert_eq!(total["fill"], "#FFFFFF");
    let dark = layers(Some("#total"), true).unwrap().layer;
    assert_eq!(dark["fill"], "#111111");
    let why = layers(Some("#water"), false).unwrap_err();
    assert!(why.contains("nothing on the page fits `#water`"), "{why}");
}
