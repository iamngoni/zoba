//
//  Zoba
//  sketch_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the pencil.

use zoba_draw::Curve;

use super::*;
use crate::{Keys, Tool, testing::Table};

/// Draws past some places without letting go.
fn draw(table: &mut Table, places: &[Place]) {
    table.hand.take(Tool::Pencil);
    table.start(places[0], places[0], Keys::default());
    for place in places {
        table.hand.drag(*place, Keys::default());
    }
}

fn round(share: f64) -> Vec<Place> {
    let places = (0..=100).map(|at| {
        let angle = f64::from(at) / 100.0 * std::f64::consts::TAU * share;
        (400.0 + 100.0 * angle.cos(), 300.0 + 100.0 * angle.sin())
    });
    places.collect()
}

fn curve(table: &Table) -> Curve {
    let [only] = <[String; 1]>::try_from(table.picked()).unwrap();
    Curve::read(table.keys(&only)["d"].as_str().unwrap()).unwrap()
}

#[test]
fn a_stroke_becomes_a_smooth_path() {
    let mut table = Table::new(&[]);
    let places = round(0.6);
    draw(&mut table, &places);
    assert!(
        table.hand.shows.trace.len() > 50,
        "it can be seen meanwhile"
    );
    assert!(table.made.is_empty());
    table.finish(places[100], Keys::default());
    assert_eq!(table.made, ["Drew a line"]);
    let curve = curve(&table);
    assert!(curve.strands[0].knots.len() <= 5);
    assert!(!curve.strands[0].is_closed);
    let [only] = <[String; 1]>::try_from(table.picked()).unwrap();
    assert_eq!(table.keys(&only)["stroke"]["cap"], "round");
    // It is ready for the next one.
    assert_eq!(table.hand.tool(), &Tool::Pencil);
    draw(&mut table, &[(10.0, 10.0), (60.0, 10.0), (110.0, 12.0)]);
    table.finish((110.0, 12.0), Keys::default());
    assert_eq!(table.made.len(), 2);
}

#[test]
fn a_stroke_that_comes_back_is_closed() {
    let mut table = Table::new(&[]);
    let places = round(0.99);
    draw(&mut table, &places);
    table.finish(places[100], Keys::default());
    let curve = curve(&table);
    assert!(curve.strands[0].is_closed);
    let [x, y, w, h] = table.place(&table.picked()[0]);
    for (own, wanted) in [(x, 300.0), (y, 200.0), (w, 200.0), (h, 200.0)] {
        assert!((own - wanted).abs() < 4.0, "{x} {y} {w} {h}");
    }
    assert_ne!(curve.strands[0].knots[0].bond(), zoba_draw::Bond::Loose);
    // A corner where it started stays one.
    draw(
        &mut table,
        &[
            (100.0, 100.0),
            (200.0, 100.0),
            (200.0, 200.0),
            (103.0, 103.0),
        ],
    );
    table.finish((103.0, 103.0), Keys::default());
    let curve = self::curve(&table);
    assert!(curve.strands[0].is_closed);
    assert_eq!(curve.strands[0].knots[0].bond(), zoba_draw::Bond::Loose);
    // A short one that ends near its start is still a line.
    draw(&mut table, &[(10.0, 10.0), (15.0, 10.0), (12.0, 14.0)]);
    table.finish((12.0, 14.0), Keys::default());
    assert!(!self::curve(&table).strands[0].is_closed);
}

#[test]
fn a_stroke_goes_into_the_frame_it_starts_in() {
    let mut table = Table::new(&[json!({
        "id": "screen01", "type": "frame", "x": 100, "y": 100, "w": 200, "h": 200})]);
    draw(
        &mut table,
        &[(150.0, 150.0), (180.0, 170.0), (190.0, 190.0)],
    );
    assert!(table.hand.shows.into.is_some());
    table.finish((190.0, 190.0), Keys::default());
    assert_eq!(table.parent(&table.picked()[0]), "screen01");
    assert_eq!(table.at(&table.picked()[0]), (150.0, 150.0));
}

#[test]
fn a_click_or_a_change_of_mind_draws_nothing() {
    let mut table = Table::new(&[]);
    table.hand.take(Tool::Pencil);
    table.click((100.0, 100.0));
    assert!(table.made.is_empty() && table.picked().is_empty());
    draw(&mut table, &round(0.5));
    table.hand.escape();
    table.finish((100.0, 100.0), Keys::default());
    assert!(table.made.is_empty());
    assert_eq!(table.hand.tool(), &Tool::Pencil);
    table.hand.escape();
    assert_eq!(table.hand.tool(), &Tool::Move);
}
