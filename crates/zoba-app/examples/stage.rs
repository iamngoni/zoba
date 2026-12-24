//
//  Zoba
//  stage.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Measures how fast a design can be looked around in, on the graphics card
//! but without a window.
//!
//! `cargo run -p zoba-app --release --example stage -- fonts design.zob [out.png]`
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::too_many_lines,
    unsafe_code,
    reason = "a tool for whoever works on Zoba"
)]

use std::{
    env, fs,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use objc2::rc::Retained;
use objc2_metal::{MTLCreateSystemDefaultDevice, MTLDevice};
use serde_json::json;
use skia_safe::{
    ImageInfo,
    gpu::{self, Budgeted, DirectContext, SurfaceOrigin, mtl},
};
use zoba_doc::{Document, Draft};
use zoba_draw::{Format, encode};
use zoba_file::Color;
use zoba_view::{Camera, Moment, Next, Scene, Stage, Studio, Views};

const SIZE: (i32, i32) = (3000, 2000);
const SCALE: f64 = 2.0;

struct Window {
    gpu: DirectContext,
    surface: skia_safe::Surface,
    stage: Stage,
    scene: Scene,
    started: Instant,
}

impl Window {
    /// Draws a frame and waits until the graphics card is done with it.
    fn frame(&mut self) -> (Duration, Duration, Next) {
        let began = Instant::now();
        let moment = Moment {
            scale: SCALE,
            time: self.started.elapsed(),
            pointer: None,
        };
        let next = self
            .stage
            .paint(self.surface.canvas(), &self.scene, &moment);
        let drawn = began.elapsed();
        self.gpu.flush_and_submit().unwrap();
        self.gpu.flush_submit_and_sync_cpu().unwrap();
        (drawn, began.elapsed(), next)
    }

    fn settle(&mut self) -> (usize, Duration) {
        let began = Instant::now();
        for count in 1..2000 {
            match self.frame().2 {
                Next::Rest => return (count, began.elapsed()),
                Next::Again => {}
                Next::In(wait) => std::thread::sleep(wait),
            }
        }
        (2000, began.elapsed())
    }

    fn run(&mut self, name: &str, count: usize, mut step: impl FnMut(usize, &mut Scene)) {
        let mut all = Vec::new();
        let (mut tiles, mut direct, mut stand_ins) = (0, 0, 0);
        for at in 0..count {
            step(at, &mut self.scene);
            let (drawn, whole, _) = self.frame();
            all.push((whole, drawn));
            let work = self.stage.work();
            tiles += work.tiles;
            direct += work.direct;
            stand_ins += work.stand_ins;
        }
        all.sort_unstable();
        let sum: Duration = all.iter().map(|(whole, _)| *whole).sum();
        let late = all
            .iter()
            .filter(|(whole, _)| whole.as_secs_f64() > 1.0 / 120.0)
            .count();
        println!(
            "{name}: {:.1} ms each, worst {:.1} ms (drawing {:.1}), {late} of {count} late; {tiles} tiles, {direct} direct, {stand_ins} stand-ins, {} MB",
            sum.as_secs_f64() * 1000.0 / count as f64,
            all[count - 1].0.as_secs_f64() * 1000.0,
            all[count - 1].1.as_secs_f64() * 1000.0,
            self.stage.work().kept >> 20,
        );
    }
}

fn main() {
    let mut args = env::args().skip(1);
    let studio = Studio::open(args.next().expect("a folder of fonts")).unwrap();
    let file = args.next().expect("a design");
    let read = zoba_file::read(&fs::read_to_string(&file).unwrap()).unwrap();
    let mut doc = Document::from_file(read.file);
    let page = doc.pages()[0].id;
    let views = Views::new(&studio);
    let began = Instant::now();
    let tops = doc.children(&page.into()).to_vec();
    let view = views.settled(&doc, &tops, Duration::from_secs(20));
    println!(
        "{} screens, {} layers, laid out in {:?}",
        tops.len(),
        doc.layer_count(),
        began.elapsed()
    );

    let device = MTLCreateSystemDefaultDevice().unwrap();
    let queue = device.newCommandQueue().unwrap();
    // SAFETY: Both are alive until the end.
    let backend = unsafe {
        mtl::BackendContext::new(
            Retained::as_ptr(&device).cast_mut().cast(),
            Retained::as_ptr(&queue).cast_mut().cast(),
        )
    };
    let mut gpu = gpu::direct_contexts::make_metal(&backend, None).unwrap();
    let info = ImageInfo::new_n32_premul(SIZE, skia_safe::ColorSpace::new_srgb());
    let surface = gpu::surfaces::render_target(
        &mut gpu,
        Budgeted::No,
        &info,
        None,
        SurfaceOrigin::TopLeft,
        None,
        false,
        None,
    )
    .unwrap();
    let laid = view.page(page);
    let all = laid
        .iter()
        .map(|top| top.node.bounds())
        .reduce(|a, b| a.union(&b))
        .unwrap();
    let points = (f64::from(SIZE.0) / SCALE, f64::from(SIZE.1) / SCALE);
    let mut window = Window {
        gpu,
        surface,
        stage: Stage::new(studio.stock()),
        scene: Scene {
            design: 1,
            tops: laid,
            ground: Color::rgb(0xF2, 0xF2, 0xF0),
            camera: Camera::on(&all, points, 40.0, 1.0),
            folder: Path::new(&file).parent().map(Arc::from),
            live: None,
            plays: true,
        },
        started: Instant::now(),
    };
    let (drawn, whole, _) = window.frame();
    println!(
        "first frame {drawn:?}, on the canvas {whole:?}, {:?}",
        window.stage.work()
    );
    let (count, took) = window.settle();
    println!("at rest after {count} more frames, {took:?}");
    window.run("standing still", 60, |_, _| {});
    window.run("panning over everything", 120, |_, scene| {
        scene.camera = scene.camera.panned((6.0, 3.0));
    });
    let middle = (points.0 / 2.0, points.1 / 2.0);
    window.run("zooming in", 240, |_, scene| {
        scene.camera = scene.camera.zoomed(scene.camera.zoom * 1.02, middle);
    });
    let (count, took) = window.settle();
    println!(
        "sharp after {count} frames, {took:?}, at {:.2}",
        window.scene.camera.zoom
    );
    window.run("panning close by", 240, |_, scene| {
        scene.camera = scene.camera.panned((9.0, 5.0));
    });
    window.run("panning fast", 120, |_, scene| {
        scene.camera = scene.camera.panned((-90.0, -40.0));
    });
    window.run("zooming out", 240, |_, scene| {
        scene.camera = scene.camera.zoomed(scene.camera.zoom / 1.02, middle);
    });

    // Somebody changes a screen they are looking at.
    let largest = window.scene.tops.iter().max_by_key(|top| {
        let mut count = 0;
        top.node.walk(&mut |_| count += 1);
        count
    });
    let largest = Arc::clone(largest.unwrap());
    let id = largest.node.path.first();
    window.scene.camera = Camera::on(&largest.node.bounds(), points, 40.0, 1.0);
    window.settle();
    let mut laying = Duration::ZERO;
    window.run("changing the largest screen", 60, |at, scene| {
        let began = Instant::now();
        let mut draft = Draft::new(&doc);
        let what = json!({"opacity": 1.0, "radius": at});
        draft.update(&id.into(), what.as_object().unwrap()).unwrap();
        doc = draft.finish().0;
        scene.tops = views.of(&doc).page(page);
        laying += began.elapsed();
    });
    println!(
        "  of which laying out {:.1} ms each",
        laying.as_secs_f64() * 1000.0 / 60.0
    );
    laying = Duration::ZERO;
    window.run("moving the largest screen", 60, |at, scene| {
        let began = Instant::now();
        let mut draft = Draft::new(&doc);
        let what = json!({"x": largest.node.rect.x + at as f64});
        draft.update(&id.into(), what.as_object().unwrap()).unwrap();
        doc = draft.finish().0;
        scene.tops = views.of(&doc).page(page);
        laying += began.elapsed();
    });
    println!(
        "  of which laying out {:.1} ms each",
        laying.as_secs_f64() * 1000.0 / 60.0
    );
    if let Some(out) = args.next() {
        window.settle();
        let image = window.surface.image_snapshot();
        let image = image.make_raster_image(&mut window.gpu, None).unwrap();
        fs::write(out, encode(&image, Format::Png).unwrap()).unwrap();
    }
}
