//
//  Zoba
//  assets_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the files a design names.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use super::*;
use crate::testing::Files;

/// The smallest picture there is: one see-through pixel.
const GIF: &[u8] = b"GIF89a\x01\0\x02\0\x80\0\0\0\0\0\xff\xff\xff!\xf9\x04\x01\0\0\0\0,\0\0\0\0\x01\0\x01\0\0\x02\x02D\x01\0;";

#[test]
fn files_beside_a_design_are_read() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("my photo.gif"), GIF).unwrap();
    let beside = Beside(folder.path().to_owned());
    assert_eq!(beside.fetch("my photo.gif").unwrap(), GIF);
    assert_eq!(beside.fetch("my%20photo.gif").unwrap(), GIF);
    assert_eq!(beside.fetch("other.gif").unwrap_err(), "it isn't there");
    fs::create_dir(folder.path().join("folder")).unwrap();
    assert!(beside.fetch("folder").is_err());
    let web = beside.fetch("https://example.com/a.gif").unwrap_err();
    assert_eq!(web, "it is on the web");
}

#[test]
fn codes_in_addresses_are_letters() {
    assert_eq!(percent_decoded("a%20b%C3%A9.png"), "a bé.png");
    for odd in ["100%", "50%zz", "%f", "%FF"] {
        assert_eq!(percent_decoded(odd), odd);
    }
}

#[test]
fn each_kind_of_file_is_kept_for_what_it_is() {
    let files = Files(vec![
        ("img/a.gif", GIF.to_vec()),
        (
            "mark.svg",
            b"<svg xmlns='http://www.w3.org/2000/svg'/>".to_vec(),
        ),
        ("untitled", b"<?xml version='1.0'?><svg/>".to_vec()),
        ("bars.js", b"return []".to_vec()),
        ("glow.glsl", b"void main() {}".to_vec()),
        ("broken.js", vec![0xFF, 0xFE]),
        ("broken.svg", vec![0xFF, 0xFE]),
        ("notes.png", b"not a picture at all".to_vec()),
    ]);
    let mut assets = Assets::new(&files);
    let mut report = Report::default();
    let first = assets.bring("img/a.gif", Use::Picture, &mut report);
    assert_eq!(assets.bring("img/a.gif", Use::Picture, &mut report), first);
    assets.bring("mark.svg", Use::Picture, &mut report);
    assets.bring("untitled", Use::Picture, &mut report);
    assets.bring("bars.js", Use::Script, &mut report);
    assets.bring("glow.glsl", Use::Shader, &mut report);
    assert!(report.notes.is_empty(), "{report:?}");

    for (from, purpose) in [
        ("broken.js", Use::Script),
        ("broken.svg", Use::Picture),
        ("notes.png", Use::Picture),
        ("gone.png", Use::Picture),
        ("gone.png", Use::Picture),
    ] {
        assets.bring(from, purpose, &mut report);
    }
    let said: Vec<_> = report.notes.iter().map(ToString::to_string).collect();
    assert_eq!(
        said,
        [
            "A file couldn't be brought in: it isn't text (broken.js, broken.svg)",
            "A file couldn't be brought in: it isn't a picture (notes.png)",
            "A file couldn't be brought in: it isn't there (gone.png)",
        ]
    );
    let all = assets.into_all();
    let kinds: Vec<_> = all.iter().map(|asset| &*asset.mime).collect();
    assert_eq!(
        kinds,
        [
            "image/gif",
            "image/svg+xml",
            "image/svg+xml",
            "text/javascript",
            "x-shader/x-fragment"
        ]
    );
    assert_eq!(all[0].id, first);
}

#[test]
fn something_missing_has_an_id_that_nothing_else_has() {
    let one = missing("https://example.com/a.png?w=1");
    assert_eq!(one, missing("https://example.com/a.png?w=1"));
    assert_ne!(one, missing("https://example.com/a.png?w=2"));
}
