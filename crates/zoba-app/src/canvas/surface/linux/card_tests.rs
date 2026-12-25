//
//  Zoba
//  card_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for frames on a graphics card. Where there is none, the processor
//! plays one, which needs Mesa's Vulkan drivers.

use proptest::{prelude::*, test_runner::RngSeed};
use skia_safe::{
    AlphaType, Canvas, Color, ColorSpace, ColorType, Image, Paint, Rect, gpu::DirectContext,
};

use super::*;

/// Paints one half in a colour, and keeps a picture that the card has.
#[derive(Default)]
struct Half {
    color: Color,
    kept: Option<Image>,
    /// How often it was told that the card is another one.
    forgot: usize,
    /// Breaks the card this often.
    breaks: usize,
}

impl Painter for Half {
    fn paint(
        &mut self,
        canvas: &Canvas,
        gpu: Option<&mut DirectContext>,
        viewport: Viewport,
    ) -> Next {
        let gpu = gpu.unwrap();
        #[expect(clippy::cast_precision_loss, reason = "sizes are small")]
        let (w, h) = (viewport.width as f32, viewport.height as f32);
        let mut paint = Paint::default();
        paint.set_color(self.color);
        canvas.clear(Color::WHITE);
        canvas.draw_rect(Rect::from_wh((w / 2.0).floor(), h), &paint);
        let info = ImageInfo::new_n32_premul((8, 8), None);
        let mut own = canvas.new_surface(&info, None).unwrap();
        self.kept = Some(own.image_snapshot());
        if self.breaks > 0 {
            self.breaks -= 1;
            gpu.abandon();
        }
        Next::Rest
    }

    fn forget(&mut self) {
        self.kept = None;
        self.forgot += 1;
    }
}

fn some_card() -> Option<Vulkan> {
    Vulkan::among(|_| true)
}

fn viewport(width: u32, height: u32) -> Viewport {
    Viewport {
        width,
        height,
        scale: 1.0,
    }
}

fn layout(at: Viewport) -> ImageInfo {
    let size = (at.width.cast_signed(), at.height.cast_signed());
    let color = ColorSpace::new_srgb();
    ImageInfo::new(size, ColorType::BGRA8888, AlphaType::Premul, color)
}

fn draw(card: &mut Card, painter: &mut Half, at: Viewport) -> Option<Vec<u8>> {
    card.draw(painter, at, &layout(at)).map(|(pixels, next)| {
        assert_eq!(next, Next::Rest);
        pixels
    })
}

#[test]
fn a_picture_may_outlive_its_card() {
    let mut half = Half::default();
    let mut card = Card::with(some_card);
    draw(&mut card, &mut half, viewport(20, 20)).unwrap();
    drop(card);
    assert!(half.kept.is_some_and(|own| own.width() == 8));
}

#[test]
fn a_card_that_stops_is_started_again_once() {
    let mut half = Half {
        breaks: 1,
        ..Half::default()
    };
    let mut card = Card::with(some_card);
    assert!(draw(&mut card, &mut half, viewport(20, 20)).is_some());
    assert_eq!(half.forgot, 1);
    half.breaks = 1;
    assert!(draw(&mut card, &mut half, viewport(20, 20)).is_none());
    assert!(card.own.is_none(), "the processor does it from now on");
    assert_eq!(half.forgot, 2);
    assert!(draw(&mut card, &mut half, viewport(20, 20)).is_none());
}

#[test]
fn without_a_card_nothing_is_drawn_on_one() {
    let mut card = Card::with(|| None);
    assert!(draw(&mut card, &mut Half::default(), viewport(20, 20)).is_none());
    assert!(Vulkan::among(|_| false).is_none());
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, rng_seed: RngSeed::Fixed(25), ..ProptestConfig::default() })]

    #[test]
    fn every_pixel_comes_back(sizes in prop::collection::vec((2..400_u32, 1..300_u32), 1..4), rgb in any::<[u8; 3]>()) {
        let [r, g, b] = rgb;
        let mut half = Half { color: Color::from_rgb(r, g, b), ..Half::default() };
        let mut card = Card::with(some_card);
        for (w, h) in sizes {
            let pixels = draw(&mut card, &mut half, viewport(w, h)).unwrap();
            prop_assert_eq!(pixels.len(), (w * h * 4) as usize);
            for (at, pixel) in pixels.chunks(4).enumerate() {
                let is_left = at % (w as usize) < (w / 2) as usize;
                let wanted = if is_left { [b, g, r, 255] } else { [255; 4] };
                prop_assert_eq!(pixel, wanted);
            }
        }
    }
}
