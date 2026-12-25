//
//  Zoba
//  card_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for frames on a graphics card. Where there is none, the processor
//! plays one.

use proptest::{prelude::*, test_runner::RngSeed};
use skia_safe::{Canvas, Color, ImageInfo};
use zoba_file::Color as Paper;

use super::*;
use crate::testing::{Hidden, one_by_one};

/// Paints everything in one colour.
struct Plain(Color);

impl Painter for Plain {
    fn paint(&mut self, canvas: &Canvas, gpu: Option<&mut DirectContext>, _: Viewport) -> Next {
        assert!(gpu.is_some());
        canvas.clear(self.0);
        Next::Rest
    }
}

fn viewport(width: u32, height: u32) -> Viewport {
    Viewport {
        width,
        height,
        scale: 1.0,
    }
}

fn card(window: &Hidden) -> Card {
    Card::new(window.0.0.expose_provenance().cast_signed(), Cards::Played).unwrap()
}

#[test]
fn frames_are_drawn_in_every_size() {
    let _alone = one_by_one();
    let window = Hidden::new();
    let mut card = card(&window);
    let mut painter = Plain(Color::RED);
    for size in [(640, 480), (641, 480), (1900, 1000), (30, 20)] {
        let spot = Spot {
            at: (240, 80),
            window: size,
            ground: Some(Paper::rgb(1, 2, 3)),
        };
        for _ in 0..4 {
            card.wait();
            let drawn = card.draw(&mut painter, viewport(300, 200), spot).unwrap();
            assert_eq!(drawn.next, Next::Rest);
        }
        assert_eq!(card.size, roomy(size));
    }
    // The canvas is by itself, whatever is around it.
    let mut board = card.board(viewport(300, 200)).unwrap();
    let info = ImageInfo::new((1, 1), ColorType::RGBA8888, AlphaType::Unpremul, None);
    let mut pixel = [0; 4];
    assert!(board.read_pixels(&info, &mut pixel, 4, (299, 199)));
    assert_eq!(pixel, [255, 0, 0, 255]);
    let other = card.board(viewport(10, 10)).unwrap();
    assert_eq!(other.width(), 10);
}

#[test]
fn a_window_that_is_gone_says_so() {
    let _alone = one_by_one();
    assert!(Card::new(0, Cards::Played).is_err());
    let window = Hidden::new();
    let number = window.0.0.expose_provenance().cast_signed();
    drop(window);
    assert!(Card::new(number, Cards::Played).is_err());
}

#[test]
fn a_window_can_have_another_card_after_the_first() {
    let _alone = one_by_one();
    let window = Hidden::new();
    for _ in 0..3 {
        let mut card = card(&window);
        let spot = Spot::default();
        card.wait();
        let drawn = card.draw(&mut Plain(Color::BLUE), viewport(50, 50), spot);
        assert!(drawn.is_ok());
        assert!(card.why("nothing").message().contains("nothing"));
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, rng_seed: RngSeed::Fixed(25), ..ProptestConfig::default() })]

    #[test]
    fn a_frame_has_room_to_grow(width in 0..9000_i32, height in 0..9000_i32) {
        let (w, h) = roomy((width, height));
        prop_assert!(w >= width + ROOM && h >= height + ROOM);
        prop_assert!(w < width + ROOM + STEP && h < height + ROOM + STEP);
        prop_assert_eq!((w % STEP, h % STEP), (0, 0));
    }
}
