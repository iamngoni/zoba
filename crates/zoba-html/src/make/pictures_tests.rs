//
//  Zoba
//  pictures_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the pictures of a page.

use super::*;
use crate::testing::{gallery, kids, turned};

#[test]
fn a_picture_is_called_what_its_file_is() {
    for (address, wanted) in [
        (
            "https://zoba.dev/img/lilac-roller.jpg?w=2#top",
            "lilac-roller",
        ),
        (
            "https://zoba.dev/_next/image?url=%2Fbirds%2Ffish%20eagle.png&w=640",
            "fish eagle",
        ),
        ("https://zoba.dev/hero-3f2a9c1b.webp", "hero"),
        ("https://zoba.dev/hero.3f2a9c1b.webp", "hero"),
        ("https://zoba.dev/hero@2x.png", "hero"),
        ("https://zoba.dev/river-crossing.png", "river-crossing"),
        ("https://zoba.dev/.png", "picture"),
        ("data:image/png;base64,AAAA", "picture"),
        ("blob:https://zoba.dev/1", "picture"),
    ] {
        assert_eq!(called(address), wanted, "{address}");
    }
    assert_eq!(decoded("a%20b%C3%A9%2"), "a bé%2", "what is no sign stays");
}

#[test]
fn a_picture_that_others_can_get_has_its_address() {
    let page = |address: &str| credit(address).map(|own| own["credit"]["page"].clone());
    let own = "https://zoba.dev/a.png";
    assert_eq!(page(own), Some(json!(own)));
    for own in [
        "http://localhost:3000/a.png",
        "http://127.0.0.1/a.png",
        "https://mac.local/a.png",
        "file:///a.png",
        "data:image/png;base64,AAAA",
    ] {
        assert_eq!(page(own), None, "{own}");
    }
}

#[test]
fn a_drawing_is_as_solid_as_it_was() {
    let half = Color::rgb(1, 2, 3).with_alpha(128);
    let red = Color::rgb(255, 0, 0);
    assert_eq!(as_solid(red, half), red.with_alpha(128));
    assert_eq!(as_solid(red.with_alpha(128), half), red.with_alpha(64));
}

#[test]
fn a_picture_says_how_large_it_is() {
    let of = |svg: &str| {
        let asset = Asset::from_picture("a.svg", svg.as_bytes().to_vec()).unwrap();
        Natural::of(&asset).unwrap()
    };
    let loose = of("<svg viewBox='0 0 40 20'/>");
    assert!(loose.is_loose && loose.size == (40.0, 20.0));
    assert!(loose.is_like((80.0, 40.0)) && !loose.is_like((80.0, 80.0)));
    assert_eq!(
        loose.seen((5.0, 5.0), (80.0, 80.0)),
        ((5.0, 25.0), (80.0, 40.0)),
        "it keeps its shape"
    );
    let told = of("<svg width='40' height='20'/>");
    assert!(!told.is_loose);
    let box_ = ((5.0, 5.0), (80.0, 80.0));
    assert_eq!(told.seen(box_.0, box_.1), box_);
}

#[test]
fn images_fill_their_boxes_as_they_are_told() {
    gallery("pictures", |own| {
        let all = own.all(&|own| own["fill"]["paint"] == "image" || own["fill"].is_array());
        let fits: Vec<_> = all.iter().map(|own| own["fill"]["fit"].as_str()).collect();
        assert!(
            fits.contains(&Some("cover")) && fits.contains(&Some("stretch")),
            "{fits:?}"
        );
        let missing = "the picture http://127.0.0.1";
        assert!(own.layers.notes[0].starts_with(missing));
        // Each is kept once, however often it is seen.
        let mut ids: Vec<_> = own
            .layers
            .assets
            .iter()
            .map(|own| own.id.to_string())
            .collect();
        let count = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!((ids.len(), count), (3, 3));
    });
}

#[test]
fn what_only_a_browser_draws_is_a_picture_of_it() {
    gallery("canvas", |own| {
        let taken = own.all(&|own| own["fill"]["fit"] == "stretch");
        assert!(!taken.is_empty(), "{:?}", own.names());
        assert!(own.layers.assets.iter().all(|own| own.size.is_some()));
    });
    gallery("standin", |own| {
        // A sign that only the page's font has is seen all the same.
        let row = own.at("Row");
        assert_eq!(kids(row)[1]["fill"]["paint"], "image");
    });
}

#[test]
fn a_picture_with_space_around_it_is_as_large_as_it_was() {
    let own = turned(
        "<style>img{display:block;width:40px;height:40px;margin:10px}</style>
         <img src=/photo.png style='padding:0 6px 0 0'>
         <img src=/photo.png style='padding:8px;background:#C8562F;border-radius:14px'>
         <img src=/photo.png style='border:10px solid #2D6BFF'>
         <img src=/photo.png style='border:1px solid #2D6BFF'>",
    );
    let all = own.all(&|own| own["fill"]["paint"] == "image");
    assert_eq!(all.len(), 4, "{:?}", own.names());
    // Those in a box fill what its padding or its border leaves. The last one
    // is under its border, which is so slim that nobody sees it.
    let sizes: Vec<_> = all.iter().map(|own| json!([own["w"], own["h"]])).collect();
    let is = json!([[40, 40], ["fill", 40], ["fill", 40], [42, 42]]);
    assert_eq!(json!(sizes), is);
    assert_eq!(all[1]["radius"], 6, "{:?}", all[1]);
    own.is_like("padded", 0.004);
}

#[test]
fn drawings_only_hide_what_sticks_out_when_the_page_does() {
    let drawing = |style: &str| {
        format!(
            "<svg width=60 height=60 style='display:block;margin:30px;{style}'>
               <circle cx=30 cy=60 r=20 fill='#C8562F'/><path d='M0 0H30V9z' fill='#2D6BFF'/></svg>"
        )
    };
    let own = turned(&(drawing("overflow:visible") + &drawing("")));
    let clips: Vec<_> = own
        .all(&|own| own["about"] == "svg")
        .iter()
        .map(|own| own["clip"].as_bool().unwrap_or(false))
        .collect();
    assert_eq!(clips, [false, true]);
    own.is_like("visible", 0.001);
}
