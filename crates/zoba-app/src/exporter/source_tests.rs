//
//  Zoba
//  source_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what comes of an export, and for the first look at it.

use serde_json::{Value as Json, json};
use zoba_panel::export::Extra;

use super::*;
use crate::{shots::Shot, testing::rect};

const ROOM: (f32, f32) = (300.0, 200.0);

fn screen(id: &str, x: f64, children: &[Json]) -> Json {
    json!({"id": id, "type": "frame", "name": id, "x": x, "y": 0, "w": 600, "h": 200, "layout": "column",
        "fill": "#FFFFFF", "children": children})
}

fn source(shot: &mut Shot, picked: &[&str]) -> Source {
    shot.pick(picked);
    let board = shot.board();
    shot.with(|_, _, cx| Source::of(board.read(cx)))
}

fn choice(of: Of, kind: Kind) -> Choice {
    let mut own = Choice::default();
    own.take(of, kind);
    own
}

fn lines(peek: &Peek) -> Vec<String> {
    match &peek.seen {
        Ok(Seen::Code { lines, .. }) => lines.iter().map(ToString::to_string).collect(),
        other => panic!("{other:?}"),
    }
}

fn size(peek: &Peek) -> (f32, f32) {
    match &peek.seen {
        Ok(Seen::Picture { size, .. }) => *size,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_picture_is_as_big_as_the_room() {
    let words = json!({"id": "title001", "type": "text", "text": "Rent"});
    let mut shot = Shot::with_design(&[
        screen("home0001", 0.0, &[words]),
        screen("bills001", 700.0, &[]),
        rect("dot00001", 0.0, 300.0, 10.0, 10.0),
    ]);
    let own = source(&mut shot, &["home0001"]);
    let png = own.peek(&choice(Of::Layers, Kind::Png), ROOM, 2.0);
    assert_eq!(
        (size(&png), &*png.about),
        ((300.0, 100.0), "1200 × 400 pixels")
    );
    let mut two = choice(Of::Layers, Kind::Png);
    two.take_scale(1, true);
    assert_eq!(
        own.peek(&two, ROOM, 1.0).about,
        "600 × 200 to 1200 × 400 pixels"
    );
    let svg = own.peek(&choice(Of::Layers, Kind::Svg), ROOM, 1.0);
    assert_eq!((size(&svg), &*svg.about), ((300.0, 100.0), "600 × 200"));
    // Something small isn't blown up to all of it.
    let dot = source(&mut shot, &["dot00001"]).peek(&choice(Of::Layers, Kind::Png), ROOM, 2.0);
    assert_eq!((size(&dot), &*dot.about), ((30.0, 30.0), "20 × 20 pixels"));
    // Several are shown as they lie on the page.
    let both = source(&mut shot, &["home0001", "bills001"]);
    let png = both.peek(&two, ROOM, 1.0);
    assert_eq!((size(&png), &*png.about), ((300.0, 47.0), "4 files"));
    let pdf = both.peek(&choice(Of::Layers, Kind::Pdf), ROOM, 1.0);
    assert_eq!(pdf.about, "One file with 2 pages");
}

#[test]
fn shadows_make_a_picture_bigger_but_not_more_than_the_room() {
    let mut card = rect("card0001", 0.0, 0.0, 100.0, 100.0);
    card["effects"] = json!([{"effect": "shadow", "blur": 40, "y": 10, "color": "#000000"}]);
    let mut shot = Shot::with_design(&[card]);
    let own = source(&mut shot, &["card0001"]);
    let mut wanted = choice(Of::Layers, Kind::Png);
    let bare = own.peek(&wanted, ROOM, 1.0);
    assert_eq!(
        (size(&bare), &*bare.about),
        ((200.0, 200.0), "200 × 200 pixels")
    );
    wanted.turn(Extra::Shadows);
    let wide = own.peek(&wanted, ROOM, 1.0);
    assert!(
        size(&wide).1 <= ROOM.1 && wide.about != bare.about,
        "{}",
        wide.about
    );
}

#[test]
fn code_is_shown_as_it_is_written() {
    let long = "Rent ".repeat(200);
    let words =
        json!({"id": "title001", "type": "text", "text": long, "font": "Georgia", "w": 300});
    let mut shot = Shot::with_design(&[
        screen("home0001", 0.0, &[words]),
        screen("bills001", 700.0, &[]),
    ]);
    let html = choice(Of::Layers, Kind::Html);
    let one = source(&mut shot, &["home0001"]).peek(&html, ROOM, 1.0);
    let all = lines(&one);
    assert_eq!(all[0], "<!doctype html>");
    assert!(
        all.iter()
            .any(|line| line.ends_with('…') && line.chars().count() == LETTERS + 1)
    );
    assert!(one.about.starts_with("home0001.html, "), "{}", one.about);
    assert_eq!(one.notes.len(), 1, "{:?}", one.notes);
    // Of several, the first is shown.
    let two = source(&mut shot, &[]).peek(&html, ROOM, 1.0);
    assert!(two.about.ends_with("KB, one of 2"), "{}", two.about);
    let css = source(&mut shot, &["bills001"]).peek(&choice(Of::Layers, Kind::Css), ROOM, 1.0);
    assert_eq!(lines(&css)[0], ".bills001 {");
}

#[test]
fn a_page_says_where_its_pictures_go() {
    let mut shot = Shot::with_design(&[screen("home0001", 0.0, &[])]);
    shot.hand(|hand| {
        hand.edit("Added a picture", |draft| {
            let red = zoba_file::Asset::from_picture("red", crate::testing::png(4, 4));
            let id = draft.add_asset(red.unwrap());
            let fill = json!({"fill": {"paint": "image", "asset": id.as_str(), "fit": "tile"}});
            draft.update(
                &zoba_doc::testing::path("home0001"),
                &zoba_doc::testing::map(&fill),
            )
        })
    });
    let own = source(&mut shot, &["home0001"]);
    let peek = own.peek(&choice(Of::Layers, Kind::Html), ROOM, 1.0);
    assert_eq!(
        peek.notes,
        ["Its pictures go in assets/ beside it, so copying leaves them behind"]
    );
}

#[test]
fn variables_and_what_is_missing_are_said() {
    let mut shot = Shot::with_design(&[]);
    let own = source(&mut shot, &[]);
    let dart = choice(Of::Variables, Kind::Dart);
    let said = |own: &Source, choice: &Choice| own.peek(choice, ROOM, 1.0).seen.unwrap_err();
    assert_eq!(said(&own, &dart), "The design has no variables.");
    assert_eq!(
        said(&own, &Choice::default()),
        "There is nothing to export."
    );
    assert_eq!(own.names(&dart), Err(CantMake::NoVariables));
    assert_eq!(own.names(&Choice::default()), Err(CantMake::Nothing));
    shot.hand(|hand| {
        hand.edit("Made a variable", |draft| {
            draft.set_vars(json!({"ink": "#112233"}).as_object().unwrap())
        })
    });
    let own = source(&mut shot, &[]);
    let peek = own.peek(&dart, ROOM, 1.0);
    assert!(lines(&peek).iter().any(|line| line.contains("0xFF112233")));
    assert_eq!(own.names(&dart), Ok(vec!["test_tokens.dart".into()]));
}
