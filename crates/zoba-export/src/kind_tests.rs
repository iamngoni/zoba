//
//  Zoba
//  kind_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what a design can be turned into.

use super::*;

#[test]
fn every_kind_is_known_by_its_name_and_its_ending() {
    for kind in Kind::ALL {
        assert_eq!(Kind::named(kind.name()), Some(kind));
        assert_eq!(Kind::named(kind.title()), Some(kind));
        // Settings are kept by name, too.
        assert_eq!(serde_json::to_value(kind).unwrap(), kind.name());
        assert!(kind.takes_ending(kind.ending()), "{kind:?}");
        assert!(
            kind.is_for_layers() || kind.is_for_variables(),
            "{kind:?} is of no use"
        );
    }
    assert_eq!(Kind::named(" .JPG"), Some(Kind::Jpeg));
    assert_eq!(Kind::named("rs"), Some(Kind::Rust));
    assert_eq!(Kind::named("htm"), Some(Kind::Html));
    assert_eq!(Kind::named("SwiftUI"), Some(Kind::Swift));
    assert_eq!(Kind::named("Flutter"), Some(Kind::Dart));
    assert_eq!(Kind::named("gif"), None);
    // Pages with Tailwind's classes end the same way, and are asked for by
    // name.
    assert_eq!(Kind::named("html"), Some(Kind::Html));
}

#[test]
fn an_ending_fits_the_kinds_that_use_it() {
    assert!(Kind::Jpeg.takes_ending("JPEG") && Kind::Jpeg.takes_ending("jpg"));
    assert!(!Kind::Png.takes_ending("jpg"));
    assert!(Kind::Tailwind.takes_ending("css") && Kind::Tailwind.takes_ending("html"));
    assert!(Kind::Html.takes_ending("htm") && !Kind::Html.takes_ending("css"));
}

#[test]
fn some_kinds_have_pixels_and_some_can_be_read() {
    let pixels = Kind::ALL.into_iter().filter(|kind| kind.has_pixels());
    let pixels: Vec<Kind> = pixels.collect();
    assert_eq!(pixels, [Kind::Png, Kind::Jpeg, Kind::Webp]);
    assert!(pixels.iter().all(|kind| !kind.is_text()));
    assert!(Kind::Svg.is_text() && !Kind::Pdf.is_text());
    assert!(!Kind::Dart.is_for_layers() && !Kind::Svg.is_for_variables());
}
