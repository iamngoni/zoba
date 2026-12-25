//
//  Zoba
//  make_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::sync::Arc;

use proptest::prelude::*;
use serde_json::json;
use zoba_file::{AssetData, testing::config};
use zoba_image::{Photo, Shelf};

use super::*;
use crate::{
    Tint, Wish,
    testing::{Asks as _, HOME, Office, Pixels as Seen, drawn, png, screen, workshop},
};

/// A cup on a table, as far as this needs one.
fn cup(size: (i32, i32)) -> Vec<u8> {
    drawn(size, "#FFFFFF", &[(100.0, 100.0, 60.0, "#C8562F")])
}

fn dot() -> Vec<u8> {
    drawn((300, 200), "#0000", &[(150.0, 100.0, 60.0, "#17231F")])
}

fn wish(kind: Kind) -> Wish {
    Wish {
        kind,
        is_cut: false,
        holes: None,
        pick: None,
        painter: None,
        colors: Vec::new(),
    }
}

fn is(file: Vec<u8>) -> Source {
    Source::Is(Arc::new(Asset::from_picture("cup.png", file).unwrap()))
}

/// Has something made for a place without putting it anywhere.
fn made(office: &Office, wish: Wish, shape: Option<(f64, f64)>) -> Answer<Made> {
    let order = Order {
        design: office.any(),
        by: zoba_engine::Author::User,
        part_of: None,
        stand_ins: vec![(wish.stand_in(0, shape).id, shape)],
        wish,
        on: Vec::new(),
        is_loose: false,
    };
    office.desk.easel().make(&office.desk, 0, &order)
}

fn picture_of(made: Answer<Made>) -> (Asset, Seen) {
    let Ok(Made::Picture { asset, .. }) = made else {
        panic!("{made:?}")
    };
    let AssetData::Bytes(file) = &asset.data else {
        panic!("{:?}", asset.data)
    };
    let seen = Seen::of(file);
    (asset, seen)
}

#[test]
fn a_picture_is_cut_out() {
    let office = Office::new();
    let cut = Wish {
        is_cut: true,
        ..wish(Kind::Is(is(cup((300, 200)))))
    };
    let (asset, seen) = picture_of(made(&office, cut, None));
    assert_eq!(asset.id.name(), "cup");
    assert_eq!((seen.w, seen.h), (300, 200));
    assert_eq!(seen.at(100, 100), "#C8562F");
    assert!(seen.at(5, 5).ends_with("00"), "{}", seen.at(5, 5));
    // There is nothing in this one.
    let plain = Wish {
        is_cut: true,
        ..wish(Kind::Is(is(png(300, 200))))
    };
    assert!(made(&office, plain, None).is_err());
}

#[test]
fn a_painter_gets_the_picture_as_it_is_and_nobody_gets_a_drawing() {
    let office = Office::with(Shelf::default(), &[(Painter::Codex, dot())]);
    let of = is(cup((300, 200)));
    let night = Kind::Change {
        of: of.clone(),
        how: "at night".to_owned(),
    };
    let (asset, _) = picture_of(made(&office, wish(night), None));
    assert_eq!(asset.id.name(), "cup");
    let beach = Kind::Background {
        of,
        shows: "a beach".to_owned(),
    };
    picture_of(made(&office, wish(beach), None));
    let asked = office.asked();
    assert!(
        asked[0].contains("at night") && asked[0].contains("-i "),
        "{asked:?}"
    );
    assert!(
        asked[1].contains("a beach") && asked[1].contains("-i "),
        "{asked:?}"
    );
    let svg = Asset::text(
        "logo.svg",
        "image/svg+xml",
        "<svg xmlns='http://www.w3.org/2000/svg'/>",
    );
    let logo = Source::Is(svg.into());
    let change = Kind::Change {
        of: logo.clone(),
        how: "in red".to_owned(),
    };
    let why = made(&office, wish(change), None).unwrap_err();
    assert!(
        why.contains("whose shapes can be changed one by one"),
        "{why}"
    );
    let cut = Wish {
        is_cut: true,
        ..wish(Kind::Is(logo.clone()))
    };
    let why = made(&office, cut, None).unwrap_err();
    assert!(
        why.contains("no background to remove but its own shapes"),
        "{why}"
    );
    // As shapes it is itself.
    let traced = made(&office, wish(Kind::Trace(logo)), None);
    assert!(matches!(&traced, Ok(Made::Shapes(all)) if matches!(all[..], [Some(Shapes::Svg(_))])));
    assert_eq!(office.asked().len(), 2);
}

#[test]
fn a_new_picture_can_be_see_through() {
    // This painter can only make solid ones.
    let office = Office::with(Shelf::default(), &[(Painter::Antigravity, cup((300, 200)))]);
    let clear = Wish {
        is_cut: true,
        ..wish(Kind::New("a cup".to_owned()))
    };
    let (asset, seen) = picture_of(made(&office, clear, None));
    assert_eq!(asset.id.name(), "a-cup");
    assert!(seen.at(5, 5).ends_with("00"));
    assert_eq!(seen.at(100, 100), "#C8562F");
}

#[test]
fn pictures_are_as_large_as_their_place_needs() {
    let office = Office::new();
    let large = || wish(Kind::Is(is(cup((3_000, 2_000)))));
    let size = |shape| {
        let (asset, _) = picture_of(made(&office, large(), shape));
        asset.size.unwrap()
    };
    // Light pictures stay as they are, unless they are far too large.
    let (w, h) = size(Some((300.0, 200.0)));
    assert!((450..3_000).contains(&w), "{w}");
    assert!((f64::from(w) / f64::from(h) - 1.5).abs() < 0.01);
}

#[test]
fn a_photo_that_cant_be_had_makes_room_for_the_next() {
    let photo = |title, color: &str| Photo {
        title,
        size: (3_000, 2_000),
        licence: "CC BY 4.0",
        file: drawn((300, 200), color, &[]),
    };
    let mut web =
        Shelf::default().photos(&[photo("Bread one", "#C08040"), photo("Bread two", "#4080C0")]);
    // Of the first one there is only the small version.
    let small = web.has[0].1.clone();
    web.has[0] = ("/photo-0.jpg/500px".to_owned(), small);
    let office = Office::with(web, &[]);
    let bread = || wish(Kind::Photo("bread".to_owned()));
    let Ok(Made::Picture { asset, about }) = made(&office, bread(), None) else {
        panic!("there is another one")
    };
    assert_eq!(
        about.as_deref(),
        Some(
            "\"Bread two\" by Ana, CC BY 4.0, Wikimedia Commons. Whoever shows it has to name its maker"
        )
    );
    assert_eq!(asset.extra.unwrap()["credit"]["title"], "Bread two");
    // Somebody who chose the first one wants no other.
    let first = Wish {
        pick: Some(1),
        ..bread()
    };
    assert!(made(&office, first, None).is_err());
}

#[test]
fn it_is_the_painter_that_the_user_chose() {
    let both = [(Painter::Codex, dot()), (Painter::Antigravity, dot())];
    let office = Office::with(Shelf::default(), &both);
    let mug = || wish(Kind::New("a mug".to_owned()));
    let is_codex = |office: &Office| office.asked().last().unwrap().starts_with("exec ");
    made(&office, mug(), None).unwrap();
    assert!(is_codex(&office));
    let data = &office.desk.engine().places().data;
    std::fs::write(data.join("settings.json"), "{\"painter\": \"antigravity\"}").unwrap();
    made(&office, mug(), None).unwrap();
    assert!(!is_codex(&office));
    // What the wish says goes first.
    let own = Wish {
        painter: Some(Painter::Codex),
        ..mug()
    };
    made(&office, own, None).unwrap();
    assert!(is_codex(&office));
    // When one fails, the other one may still have pictures left.
    office.exhaust(true);
    let why = made(&office, mug(), None).unwrap_err();
    assert!(
        why.ends_with("No more today. Codex is here too: {painter: \"codex\"}"),
        "{why}"
    );
    // Settings that can't be understood are as good as none.
    std::fs::write(data.join("settings.json"), "{\"painter\": 3").unwrap();
    assert_eq!(chosen(&office.desk), Painter::Codex);
}

#[test]
fn whoever_is_there_paints() {
    let mug = |painter| Wish {
        painter,
        ..wish(Kind::New("a mug".to_owned()))
    };
    let office = Office::with(Shelf::default(), &[(Painter::Antigravity, dot())]);
    made(&office, mug(None), None).unwrap();
    let why = made(&office, mug(Some(Painter::Codex)), None).unwrap_err();
    assert_eq!(why, "Codex isn't installed here, and Antigravity is");
    office.exhaust(true);
    let why = made(&office, mug(None), None).unwrap_err();
    assert!(!why.contains("is here too"), "{why}");
    let nobody = Office::new();
    let why = made(&nobody, mug(None), None).unwrap_err();
    assert!(
        why.ends_with("{photo: …} and {art: …} find pictures without them"),
        "{why}"
    );
}

#[test]
fn many_icons_come_on_several_sheets() {
    // Nine places, with a dot in each.
    let dots: Vec<_> = [200.0, 600.0, 1_000.0]
        .iter()
        .flat_map(|y| [200.0, 600.0, 1_000.0].map(|x| (x, *y, 100.0, "#17231F")))
        .collect();
    let sheet = drawn((1_200, 1_200), "#0000", &dots);
    let office = Office::with(Shelf::default(), &[(Painter::Codex, sheet)]);
    let icons = Kind::Icons {
        show: (0..11).map(|number| format!("thing {number}")).collect(),
        style: "thin".to_owned(),
    };
    let Ok(Made::Shapes(all)) = made(&office, wish(icons), None) else {
        panic!("they are shapes")
    };
    assert_eq!(all.len(), 11);
    assert!(all[..9].iter().all(Option::is_some));
    let asked = office.asked();
    assert_eq!(asked.len(), 2);
    // The second sheet has the first one to go by.
    assert!(
        !asked[0].contains("-i ") && asked[1].contains("-i "),
        "{asked:?}"
    );
    assert!(asked[1].contains("1. thing 9\n2. thing 10\n"), "{asked:?}");
}

#[test]
fn a_traced_picture_takes_on_the_colours_it_may_have() {
    let office = Office::new();
    let near = Tint {
        color: "#C9572E".parse().unwrap(),
        name: Some("accent".into()),
    };
    let trace = Wish {
        is_cut: true,
        colors: vec![near],
        ..wish(Kind::Trace(is(cup((300, 200)))))
    };
    let Ok(Made::Shapes(all)) = made(&office, trace, None) else {
        panic!("it is a shape")
    };
    let [Some(Shapes::Traced(traced, room))] = &all[..] else {
        panic!("{all:?}")
    };
    assert_eq!(traced.shapes.len(), 1);
    assert_eq!(traced.shapes[0].color, [201, 87, 46, 255]);
    // What is around it is gone.
    assert!(
        (room.0 - 120.0).abs() < 3.0 && (room.1 - 120.0).abs() < 3.0,
        "{room:?}"
    );
    let nothing = Wish {
        is_cut: true,
        ..wish(Kind::Trace(is(png(30, 20))))
    };
    assert_eq!(
        made(&office, nothing, None).unwrap_err(),
        "nothing stands out in it"
    );
}

#[test]
fn the_picture_of_a_file_beside_the_design_is_read_there() {
    let (office, design, agent) = workshop(&[screen()], Shelf::default(), &[]);
    std::fs::write(office.at("cup.png"), cup((300, 200))).unwrap();
    agent.run("insert('Card', {type: 'rect', name: 'Cup', w: 90, h: 60, fill: {cut: 'cup.png'}})");
    office.land(&design);
    let said = agent.told("asset", json!({"file": HOME}));
    assert!(said.contains("cup-") && !said.contains("wait-"), "{said}");
}

proptest! {
    #![proptest_config(config(500))]

    #[test]
    fn a_picture_covers_its_place_or_is_as_large_as_any(
        own in (1.0..9_000.0f64, 1.0..9_000.0f64),
        place in (1.0..4_000.0f64, 1.0..4_000.0f64),
    ) {
        let side = needed(own, Some(place));
        prop_assert!((400.0..=SIDE).contains(&side));
        let by = side / own.0.max(own.1);
        let (w, h) = (own.0 * by, own.1 * by);
        let covers = w >= place.0 * DENSITY - 0.01 && h >= place.1 * DENSITY - 0.01;
        prop_assert!(covers || side >= SIDE, "{w} × {h} for {place:?}");
        // It isn't larger than that takes, either.
        let is_close = w <= place.0 * DENSITY + 0.01 || h <= place.1 * DENSITY + 0.01;
        prop_assert!(is_close || side <= 400.0);
    }
}
