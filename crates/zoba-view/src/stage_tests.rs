//
//  Zoba
//  stage_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::{sync::Arc, time::Duration};

use proptest::{prelude::*, test_runner::RngSeed};
use serde_json::{Value as Json, json};
use skia_safe::{Image, ImageInfo, Surface, image::CachingHint, surfaces};
use zoba_doc::testing::{design, design_with, path};
use zoba_draw::Look;
use zoba_file::{Asset, AssetData, Color};

use super::{Limits, MEMORY, Moment, Next, PATIENCE, SETTLED, SPARE, Scene, Stage};
use crate::{
    Camera, Subject, View, Views, Wish,
    testing::{changed, page, screen, studio},
};

const SIZE: (i32, i32) = (400, 300);

/// A window with a page in it.
struct Window {
    views: Views,
    view: Arc<View>,
    stage: Stage,
    scene: Scene,
    surface: Surface,
    time: Duration,
    /// How many pixels a point has.
    scale: f64,
}

impl Window {
    fn new(doc: &zoba_doc::Document) -> Self {
        let views = Views::new(&studio());
        let view = views.of(doc);
        let scene = Scene {
            design: 1,
            tops: view.page(page()),
            shifts: Vec::new(),
            fade: None,
            ground: Color::rgb(0xF2, 0xF2, 0xF0),
            camera: Camera::default(),
            folder: None,
            live: None,
            plays: false,
        };
        Self {
            stage: Stage::new(studio().stock()),
            views,
            view,
            scene,
            surface: surfaces::raster_n32_premul(SIZE).unwrap(),
            time: Duration::ZERO,
            scale: 1.0,
        }
    }

    /// Nothing is ever done just because there happens to be time.
    fn with_no_time(mut self) -> Self {
        self.stage.limits.spare = Duration::ZERO;
        self.stage.limits.patience = Duration::ZERO;
        self
    }

    fn show(&mut self, doc: &zoba_doc::Document) {
        self.view = self.views.of(doc);
        self.scene.tops = self.view.page(page());
    }

    fn change(&mut self, id: &str, what: Json) {
        let doc = changed(self.view.doc(), |draft| {
            draft.update(&path(id), what.as_object().unwrap())
        });
        self.show(&doc);
    }

    fn frame(&mut self) -> Next {
        let moment = Moment {
            scale: self.scale,
            time: self.time,
            pointer: Some((50.0, 50.0)),
        };
        self.time += Duration::from_millis(8);
        self.stage
            .paint(self.surface.canvas(), &self.scene, &moment)
    }

    /// Draws until there is nothing left to do, and says how many frames that
    /// took.
    fn settle(&mut self) -> usize {
        for count in 1..200 {
            match self.frame() {
                Next::Rest => return count,
                Next::Again => {}
                Next::In(wait) => self.time += wait,
            }
        }
        panic!("it never comes to rest: {:?}", self.stage.work());
    }

    fn pixels(&mut self) -> Vec<u8> {
        pixels(&self.surface.image_snapshot())
    }

    /// What the window should show, drawn in one go.
    fn expected(&self) -> Vec<u8> {
        let camera = self.scene.camera.steady(self.scale);
        let size = (
            f64::from(SIZE.0) / self.scale,
            f64::from(SIZE.1) / self.scale,
        );
        let subject = Subject::Area(page(), camera.seen(size));
        #[expect(clippy::cast_possible_truncation, reason = "scales are small")]
        let wish = Wish {
            scale: Some((camera.zoom * self.scale) as f32),
            ..Wish::default()
        };
        let taken = self
            .view
            .picture(&subject, &wish, &Look::default())
            .unwrap();
        assert_eq!((taken.image.width(), taken.image.height()), SIZE);
        pixels(&taken.image)
    }

    /// How far off the worst pixel is.
    fn off(&mut self) -> u8 {
        let (is, should) = (self.pixels(), self.expected());
        let off = is.iter().zip(&should).map(|(a, b)| a.abs_diff(*b));
        off.max().unwrap()
    }

    /// How far off the worst part of the picture is. Between two pixels,
    /// letters may stand a quarter of a pixel further, and the side of a box
    /// may fall on the one or the other.
    fn off_by_and_large(&mut self) -> f64 {
        const PART: usize = 8;
        let (is, should) = (self.pixels(), self.expected());
        let (w, h) = (
            usize::try_from(SIZE.0).unwrap(),
            usize::try_from(SIZE.1).unwrap(),
        );
        let mean = |pixels: &[u8], x: usize, y: usize, color: usize| {
            let all = (0..PART * PART).map(|at| {
                let at = (y + at / PART) * w + x + at % PART;
                f64::from(pixels[at * 4 + color])
            });
            all.sum::<f64>() / 64.0
        };
        let mut worst: f64 = 0.0;
        for y in (0..=h - PART).step_by(PART) {
            for x in (0..=w - PART).step_by(PART) {
                for color in 0..3 {
                    let off = mean(&is, x, y, color) - mean(&should, x, y, color);
                    worst = worst.max(off.abs());
                }
            }
        }
        worst
    }
}

#[test]
fn what_is_forgotten_is_drawn_again() {
    let doc = design(&[
        json!({"id": "box00001", "type": "rect", "x": 5, "y": 5, "w": 90, "h": 60, "fill": "#3366CC"}),
    ]);
    let mut window = Window::new(&doc);
    window.settle();
    let before = window.pixels();
    window.stage.forget();
    assert!(window.stage.shown.is_empty());
    window.settle();
    assert!(window.pixels() == before);
}

fn pixels(image: &Image) -> Vec<u8> {
    let info = ImageInfo::new_n32_premul(image.dimensions(), None);
    let row = info.min_row_bytes();
    let mut pixels = vec![0; info.compute_byte_size(row)];
    assert!(image.read_pixels(&info, &mut pixels, row, (0, 0), CachingHint::Disallow));
    pixels
}

fn two_screens() -> zoba_doc::Document {
    design(&[screen("scrnAAAA", 0.0), screen("scrnBBBB", 240.0)])
}

#[test]
fn what_stands_still_is_drawn_once() {
    let mut window = Window::new(&two_screens());
    assert_eq!(window.settle(), 1);
    let work = window.stage.work();
    assert_eq!((work.tiles, work.direct, work.stand_ins), (2, 0, 0));
    assert!(window.off() <= 1);

    // Looking around needs nothing new.
    window.scene.camera = Camera {
        x: 40.0,
        y: 30.0,
        zoom: 1.0,
    };
    assert_eq!(window.frame(), Next::Rest);
    assert_eq!(window.stage.work().tiles, 0);
    assert!(window.off() <= 1);
}

#[test]
fn only_what_changed_is_drawn_again() {
    let mut window = Window::new(&two_screens());
    window.settle();
    window.change("titlAAAA", json!({"text": "Paid"}));
    let next = window.frame();
    // While it changes there is no use in keeping it.
    assert!(matches!(next, Next::In(_)), "{next:?}");
    let work = window.stage.work();
    assert_eq!((work.tiles, work.direct), (0, 1));
    assert!(window.off() <= 1);
    window.settle();
    assert_eq!(window.stage.work().tiles, 1);
    assert!(window.off() <= 1);
    // A new name is nothing to see.
    window.change("scrnAAAA", json!({"name": "First"}));
    assert_eq!(window.frame(), Next::Rest);
    assert_eq!(
        (window.stage.work().tiles, window.stage.work().direct),
        (0, 0)
    );
}

#[test]
fn a_screen_that_moves_keeps_its_pictures() {
    let mut window = Window::new(&two_screens()).with_no_time();
    window.settle();
    for x in 241..245 {
        window.change("scrnBBBB", json!({"x": x, "y": 7}));
        assert_eq!(window.frame(), Next::Rest);
        assert_eq!(
            (window.stage.work().tiles, window.stage.work().direct),
            (0, 0)
        );
        assert!(window.off() <= 1);
    }
    // Between two pixels it looks different, but only once it stands still.
    for x in [244.5, 245.25, 246.5] {
        window.change("scrnBBBB", json!({"x": x}));
        assert!(matches!(window.frame(), Next::In(_)));
        assert_eq!(
            (window.stage.work().tiles, window.stage.work().stand_ins),
            (0, 1)
        );
        assert!(window.off_by_and_large() < 34.0);
    }
    window.settle();
    assert_eq!(window.stage.work().tiles, 1);
    assert!(window.off() <= 1);
}

#[test]
fn pictures_are_stretched_until_there_is_time_for_sharp_ones() {
    let mut window = Window::new(&two_screens()).with_no_time();
    window.settle();
    for zoom in [1.1, 1.2, 1.3] {
        window.scene.camera.zoom = zoom;
        let next = window.frame();
        assert!(matches!(next, Next::In(_)), "{next:?}");
        let work = window.stage.work();
        assert_eq!((work.tiles, work.direct, work.stand_ins), (0, 0, 2));
    }
    window.time += SETTLED;
    // One tile in each frame, because there is no time for more.
    assert_eq!(window.frame(), Next::Again);
    assert_eq!(
        (window.stage.work().tiles, window.stage.work().stand_ins),
        (1, 1)
    );
    window.settle();
    assert_eq!(window.stage.work().stand_ins, 0);
    assert!(window.off_by_and_large() < 5.0);

    // Too far to stretch, so there is one on the way.
    window.scene.camera.zoom = 6.0;
    window.frame();
    assert_eq!(window.stage.work().tiles, 1);
    window.scene.camera.zoom = 6.1;
    window.frame();
    assert_eq!(window.stage.work().tiles, 0);
}

#[test]
fn with_time_to_spare_zooming_stays_sharp() {
    let mut window = Window::new(&two_screens());
    window.settle();
    window.stage.limits.spare = Duration::from_secs(5);
    for zoom in [1.17, 1.34, 0.72] {
        window.scene.camera.zoom = zoom;
        window.frame();
        assert_eq!(window.stage.work().direct, 2);
        let off = window.off_by_and_large();
        assert!(off < 5.0, "{off} at {zoom}");
    }
}

#[test]
fn an_old_picture_is_better_than_a_late_one() {
    let mut window = Window::new(&two_screens()).with_no_time();
    window.settle();
    for screen in ["AAAA", "BBBB"] {
        window.change(&format!("card{screen}"), json!({"fill": "#E4572E"}));
    }
    assert_eq!(window.frame(), Next::Again);
    let work = window.stage.work();
    assert_eq!((work.tiles, work.stand_ins), (1, 1));
    window.settle();
    assert!(window.off() <= 1);
    assert_eq!(
        window
            .stage
            .shown
            .values()
            .map(|own| own.ages().count())
            .sum::<usize>(),
        2
    );
}

#[test]
fn large_layers_are_drawn_as_far_as_one_can_see() {
    let mut tall = screen("scrnAAAA", 0.0);
    tall["h"] = json!(9000);
    let mut window = Window::new(&design(&[tall]));
    window.scale = 2.0;
    window.stage.limits.spare = Duration::from_secs(5);
    window.settle();
    // One for the canvas and one ahead, but not the other sixteen.
    assert_eq!(window.stage.work().tiles, 1);
    assert!(window.off() <= 1);
    for y in [700.0, 1400.0, 5000.0, 8900.0] {
        window.scene.camera.y = y;
        window.settle();
        assert!(window.off() <= 1);
    }
}

#[test]
fn what_is_out_of_sight_goes_when_memory_runs_out() {
    let screens: Vec<Json> = (0..12)
        .map(|at| screen(&format!("scrn{at:04}"), f64::from(at) * 240.0))
        .collect();
    let mut window = Window::new(&design(&screens));
    let one = 202 * 302 * 4;
    window.stage.limits = Limits {
        memory: one * 3,
        spare: SPARE,
        patience: PATIENCE,
    };
    for at in 0..12 {
        window.scene.camera.x = f64::from(at) * 240.0;
        window.settle();
        assert!(
            window.stage.work().kept <= one * 3 + 4096,
            "{:?}",
            window.stage.work()
        );
        assert!(window.off() <= 1);
    }
    assert!(window.stage.work().kept < MEMORY);
}

#[test]
fn layers_that_are_gone_are_forgotten() {
    let mut window = Window::new(&two_screens());
    window.settle();
    window.show(&design(&[screen("scrnAAAA", 0.0)]));
    for _ in 0..1300 {
        window.frame();
    }
    assert_eq!(window.stage.shown.len(), 1);
}

#[test]
fn far_out_nothing_shakes() {
    let near = json!({"id": "nearAAAA", "type": "frame", "x": 0.3, "y": 0.7, "w": 6, "h": 5,
        "fill": "#17231F", "radius": 1.3});
    let mut far = near.clone();
    far["x"] = json!(90_000.3);
    let mut window = Window::new(&design(&[near]));
    window.scene.camera.zoom = 60.0;
    window.settle();
    let here = window.pixels();
    window.show(&design(&[far]));
    window.scene.camera.x = 90_000.0;
    window.settle();
    assert_eq!(window.pixels(), here);
}

/// A card of glass over a colourful screen, and one over nothing.
fn glassy() -> Vec<Json> {
    let glass = |x: f64, id: &str| {
        json!({"id": id, "type": "frame", "x": x, "y": 200, "w": 120, "h": 70, "radius": 20,
            "fill": "#FFFFFF33", "effects": [{"effect": "backdrop-blur", "radius": 9}]})
    };
    let mut bright = screen("scrnAAAA", 0.0);
    bright["children"]
        .as_array_mut()
        .unwrap()
        .push(glass(40.0, "glasAAAA"));
    vec![bright, screen("scrnBBBB", 240.0), glass(180.0, "glasBBBB")]
}

#[test]
fn what_looks_at_things_behind_it_is_drawn_over_them() {
    let mut window = Window::new(&design(&glassy()));
    window.settle();
    let work = window.stage.work();
    assert_eq!((work.tiles, work.direct), (2, 1));
    assert!(window.off() <= 2);
    window.scene.camera = Camera {
        x: 31.0,
        y: 77.0,
        zoom: 2.3,
    };
    window.settle();
    window.frame();
    let work = window.stage.work();
    assert_eq!((work.tiles, work.direct), (0, 1));
    assert!(window.off() <= 2);
}

fn shader(text: &str) -> Asset {
    Asset {
        id: "shaderAAAA".parse().unwrap(),
        mime: "x-shader/x-fragment".into(),
        size: None,
        data: AssetData::Text(text.into()),
        extra: None,
    }
}

#[test]
fn shaders_move_unless_they_are_told_not_to() {
    let moving =
        "uniform float u_time; void main() { gl_FragColor = vec4(fract(u_time), 0.0, 0.0, 1.0); }";
    let layer = json!({"id": "movesAAA", "type": "rect", "w": 100, "h": 100,
        "fill": {"paint": "shader", "asset": "shaderAAAA"}});
    let doc = design_with(&[shader(moving)], &[layer]);
    let mut window = Window::new(&doc);
    window.settle();
    assert_eq!(window.stage.work().tiles, 1);
    window.scene.plays = true;
    window.time = Duration::from_millis(250);
    // It is only known to move once it has been drawn.
    window.stage.shown.clear();
    let red = |window: &mut Window| {
        let snap = window.surface.image_snapshot();
        snap.peek_pixels().unwrap().get_color((50, 50)).r()
    };
    let next = window.frame();
    assert!(matches!(next, Next::In(_)), "{next:?}");
    let first = red(&mut window);
    window.time = Duration::from_millis(750);
    window.frame();
    assert_eq!(window.stage.work().direct, 1);
    assert!(first.abs_diff(red(&mut window)) > 100);
    window.scene.plays = false;
    window.settle();
    assert_eq!(red(&mut window), 0);
}

#[test]
fn pictures_come_in_when_they_have_been_read() {
    let mut surface = surfaces::raster_n32_premul((40, 40)).unwrap();
    surface
        .canvas()
        .clear(skia_safe::Color::from_rgb(15, 143, 95));
    let png = zoba_draw::encode(&surface.image_snapshot(), zoba_draw::Format::Png).unwrap();
    let photo = Asset::from_picture("photo.png", png).unwrap();
    let layer = json!({"id": "photoAAA", "type": "rect", "w": 100, "h": 100,
        "fill": {"paint": "image", "asset": photo.id.as_str()}});
    let mut window = Window::new(&design_with(&[photo], &[layer]));
    // Another test may have read it already, but nobody else has this stock.
    let stock = zoba_draw::Stock::default();
    window.stage = Stage::new(&stock);
    let next = window.frame();
    assert!(matches!(next, Next::In(_)), "{next:?}");
    for _ in 0..500 {
        if stock.pictures.version() > 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    window.settle();
    assert!(window.off() <= 1);
}

#[test]
fn live_pages_are_shown_as_they_are_now() {
    let web = json!({"id": "webAAAAA", "type": "web", "w": 100, "h": 100,
        "url": "https://example.com"});
    let mut window = Window::new(&design(&[web, screen("scrnBBBB", 240.0)]));
    window.settle();
    let shot = |color: skia_safe::Color| {
        let mut surface = surfaces::raster_n32_premul((100, 100)).unwrap();
        surface.canvas().clear(color);
        let image = surface.image_snapshot();
        let live: super::LivePages = Arc::new(move |_| Some(image.clone()));
        live
    };
    for (version, color) in [(1, skia_safe::Color::RED), (2, skia_safe::Color::BLUE)] {
        window.scene.live = Some((shot(color), version));
        window.settle();
        // Only the page is drawn again.
        assert_eq!(window.stage.work().tiles, 1);
        let snap = window.surface.image_snapshot();
        assert_eq!(snap.peek_pixels().unwrap().get_color((50, 50)), color);
    }
}

#[test]
fn it_says_what_it_is_without_saying_everything() {
    let window = Window::new(&two_screens());
    assert!(format!("{:?}", window.scene).contains("tops: 2"));
    assert!(format!("{:?}", window.stage).contains("work"));
}

/// Something a person does.
#[derive(Clone, Debug)]
enum Step {
    Look(Camera),
    Zoom(f64),
    Move(usize, f64, f64),
    Paint(usize, &'static str),
    Wait(u64),
}

fn steps() -> impl Strategy<Value = Step> {
    let color = prop::sample::select(vec!["#E4572E", "#17BEBB66", "#FFC914", "#FFFFFF"]);
    prop_oneof![
        (-100.0..300.0, -100.0..300.0, 0.3..5.0).prop_map(|(x, y, zoom)| Step::Look(Camera {
            x,
            y,
            zoom
        })),
        (0.7..1.4).prop_map(Step::Zoom),
        (0..3_usize, -50.0..250.0, -50.0..250.0).prop_map(|(at, x, y)| Step::Move(at, x, y)),
        (0..3_usize, color).prop_map(|(at, color)| Step::Paint(at, color)),
        (0..300_u64).prop_map(Step::Wait),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 40,
        rng_seed: RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    /// Whatever happens and however little time there is, once it comes to
    /// rest the window shows the page as it is.
    #[test]
    fn it_always_ends_up_showing_the_page(
        steps in prop::collection::vec(steps(), 1..12), hurry in any::<bool>(), scale in 1..3_u8,
    ) {
        let mut window = Window::new(&design(&glassy()));
        window.scale = f64::from(scale);
        if hurry {
            window = window.with_no_time();
        }
        let tops = ["scrnAAAA", "scrnBBBB", "glasBBBB"];
        for step in steps {
            match step {
                Step::Look(camera) => window.scene.camera = camera,
                Step::Zoom(by) => {
                    let camera = window.scene.camera;
                    window.scene.camera = camera.zoomed(camera.zoom * by, (100.0, 100.0));
                }
                Step::Move(at, x, y) => window.change(tops[at], json!({"x": x, "y": y})),
                Step::Paint(at, color) => window.change(tops[at], json!({"fill": color})),
                Step::Wait(time) => window.time += Duration::from_millis(time),
            }
            window.frame();
        }
        window.settle();
        let off = window.off_by_and_large();
        prop_assert!(off < 34.0, "{off}");
        // And it doesn't change its mind.
        let before = window.pixels();
        window.frame();
        prop_assert!(window.pixels() == before);
    }
}

#[test]
fn a_window_without_a_page_is_empty() {
    let mut window = Window::new(&design(&[]));
    assert_eq!(window.settle(), 1);
    let first = window.pixels()[0..4].to_vec();
    assert!(window.pixels().chunks(4).all(|pixel| pixel == first));
}
