//
//  Zoba
//  painter_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use serde_json::json;
use skia_safe::PictureRecorder;
use zoba_doc::testing::{PAGE, design, id};
use zoba_file::Color;
use zoba_view::{Camera, Studio};

use super::*;
use crate::testing::rect;

const VIEW: Viewport = Viewport {
    width: 200,
    height: 120,
    scale: 2.0,
};

/// A sheet with a red card on a blue ground, and a green mark over it.
fn sheet() -> (Sheet, Stock) {
    let stock = Stock::default();
    let studio = Studio::with(stock.clone()).unwrap();
    let mut card = rect("card0001", 10.0, 10.0, 40.0, 40.0);
    card["fill"] = json!("#FF0000");
    let view = zoba_view::Views::new(&studio).of(&design(&[card]));
    let mut recorder = PictureRecorder::new();
    let canvas = recorder.begin_recording(Rect::from_wh(100.0, 60.0), false);
    let green = Paint::new(Color4f::new(0.0, 1.0, 0.0, 1.0), None);
    canvas.draw_rect(Rect::from_xywh(20.0, 20.0, 10.0, 10.0), &green);
    let sheet = Sheet::default();
    *sheet.lock() = Shown {
        scene: Some(Scene {
            design: 1,
            tops: view.page(id(PAGE)),
            shifts: Vec::new(),
            fade: None,
            ground: Color::rgb(0, 0, 255),
            camera: Camera::default(),
            folder: None,
            live: None,
            plays: false,
        }),
        marks: recorder.finish_recording_as_picture(None),
        pointer: None,
        turn: None,
    };
    (sheet, stock)
}

/// A pixel of a picture, with red first.
fn pixel(pixels: &[u8], x: usize, y: usize) -> [u8; 3] {
    let at = (y * VIEW.width as usize + x) * 4;
    [pixels[at + 2], pixels[at + 1], pixels[at]]
}

#[test]
fn a_picture_of_the_sheet_has_the_page_and_the_marks_over_it() {
    let (sheet, stock) = sheet();
    let pixels = Brush::new(&stock, sheet).still(VIEW).unwrap();
    // Two pixels for a point.
    assert_eq!(pixel(&pixels, 4, 4), [0, 0, 255]);
    assert_eq!(pixel(&pixels, 30, 30), [255, 0, 0]);
    assert_eq!(pixel(&pixels, 50, 50), [0, 255, 0]);
    assert_eq!(pixel(&pixels, 110, 50), [0, 0, 255]);
}

#[test]
fn a_sheet_without_a_page_is_empty() {
    let (sheet, stock) = sheet();
    sheet.lock().scene = None;
    let pixels = Brush::new(&stock, sheet).still(VIEW).unwrap();
    assert!(pixels.iter().all(|own| *own == 0));
}

#[test]
fn the_pointer_for_turning_is_where_the_macs_would_be() {
    let (sheet, stock) = sheet();
    let mut brush = Brush::new(&stock, sheet.clone());
    let before = brush.still(VIEW).unwrap();
    let changed = |brush: &mut Brush, at: (f64, f64)| {
        sheet.lock().pointer = Some(at);
        sheet.lock().turn = Some(0.0);
        let after = brush.still(VIEW).unwrap();
        let width = VIEW.width as usize;
        let own = before.chunks(4).zip(after.chunks(4)).enumerate();
        let own = own.filter(|(_, (before, after))| before != after);
        let own: Vec<(usize, usize)> = own.map(|(at, _)| (at % width, at / width)).collect();
        assert!(!own.is_empty());
        let near = |(x, y): &(usize, usize)| {
            let far =
                |own: usize, at: f64| (f64::from(u32::try_from(own).unwrap()) / 2.0 - at).abs();
            far(*x, at.0) < 20.0 && far(*y, at.1) < 20.0
        };
        assert!(own.iter().all(near));
    };
    changed(&mut brush, (70.0, 30.0));
    changed(&mut brush, (30.0, 30.0));
}
