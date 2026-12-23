//
//  Zoba
//  canvas_proof.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Proves the canvas: 20,000 layers panning and zooming under GPUI panels.
//!
//! Opens in the background, measures each way of drawing for a few seconds,
//! prints the results and quits. `--hold` keeps the window open.

use std::{
    f32::consts::TAU,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use gpui::{
    App, Bounds, Context, NativeView, Window, WindowBounds, WindowOptions, canvas, div, prelude::*,
    px, rgb, rgba, size,
};
use skia_safe::{
    Canvas, Color, Font, FontMgr, FontStyle, Image, Paint, RRect, Rect, TextBlob,
    canvas::SaveLayerRec,
    gpu::{self, DirectContext},
    image_filters, surfaces,
};
use zoba_app::canvas::surface::{Next, Painter, Surface, Viewport};

const SCREENS: usize = 32;
const LAYERS_PER_SCREEN: usize = 625;
const SCREEN: (f32, f32) = (402., 874.);
const MODES: [&str; 3] = [
    "every layer, every frame",
    "cached screens",
    "one screen at 100%",
];

struct Results {
    mode: usize,
    paints: [Vec<Duration>; 3],
    shown: [Vec<Instant>; 3],
}

struct Scene {
    blobs: Vec<TextBlob>,
    cache: Vec<Option<Image>>,
    started: Instant,
    results: Arc<Mutex<Results>>,
}

impl Scene {
    fn new(results: Arc<Mutex<Results>>) -> Self {
        let face = FontMgr::new()
            .match_family_style("Helvetica Neue", FontStyle::normal())
            .expect("a system font");
        let font = Font::new(face, 13.);
        let blobs = (0..64)
            .filter_map(|n| TextBlob::new(format!("Rent ${}.00 due Friday", 400 + n * 7), &font))
            .collect();
        Self {
            blobs,
            cache: vec![None; SCREENS],
            started: Instant::now(),
            results,
        }
    }

    fn draw_screen(&self, canvas: &Canvas, screen: usize) {
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_color(Color::from_rgb(250, 249, 245));
        canvas.draw_rrect(
            RRect::new_rect_xy(Rect::from_wh(SCREEN.0, SCREEN.1), 24., 24.),
            &paint,
        );
        for layer in 0..LAYERS_PER_SCREEN {
            let (column, row) = (layer % 5, layer / 5);
            let (x, y) = (12. + column as f32 * 76., 12. + row as f32 * 6.8);
            if layer % 2 == 0 {
                let shade = (layer * 37 + screen * 61) % 200;
                paint.set_color(Color::from_rgb(shade as u8, 158, 128));
                canvas.draw_rrect(
                    RRect::new_rect_xy(Rect::from_xywh(x, y, 70., 5.), 2.5, 2.5),
                    &paint,
                );
            } else {
                paint.set_color(Color::from_rgb(23, 35, 31));
                canvas.draw_text_blob(
                    &self.blobs[(layer + screen) % self.blobs.len()],
                    (x, y + 5.),
                    &paint,
                );
            }
        }
    }
}

impl Painter for Scene {
    fn paint(&mut self, canvas: &Canvas, skia: &mut DirectContext, viewport: Viewport) -> Next {
        let started = Instant::now();
        let mode = self.results.lock().expect("results").mode;
        canvas.clear(Color::from_rgb(234, 233, 228));
        let time = self.started.elapsed().as_secs_f32();
        let zoom = if mode == 2 {
            1.0
        } else {
            0.22 + 0.05 * (time * TAU / 5.).sin()
        } * viewport.scale;
        canvas.save();
        canvas.translate((40. + 60. * (time * TAU / 3.).sin(), 60.));
        canvas.scale((zoom, zoom));
        let screens = if mode == 2 { 2 } else { SCREENS };
        for screen in 0..screens {
            canvas.save();
            canvas.translate(((screen % 8) as f32 * 460., (screen / 8) as f32 * 940.));
            if mode == 1 {
                if self.cache[screen].is_none() {
                    let info = skia_safe::ImageInfo::new_n32_premul(
                        ((SCREEN.0 * 0.6) as i32, (SCREEN.1 * 0.6) as i32),
                        None,
                    );
                    let mut surface = gpu::surfaces::render_target(
                        skia,
                        gpu::Budgeted::Yes,
                        &info,
                        None,
                        gpu::SurfaceOrigin::TopLeft,
                        None,
                        true,
                        false,
                    )
                    .unwrap_or_else(|| {
                        surfaces::raster(&info, None, None).expect("a raster surface")
                    });
                    surface.canvas().scale((0.6, 0.6));
                    self.draw_screen(surface.canvas(), screen);
                    self.cache[screen] = Some(surface.image_snapshot());
                }
                if let Some(image) = &self.cache[screen] {
                    canvas.draw_image_rect_with_sampling_options(
                        image,
                        None,
                        Rect::from_wh(SCREEN.0, SCREEN.1),
                        skia_safe::SamplingOptions::from(skia_safe::CubicResampler::mitchell()),
                        &Paint::default(),
                    );
                }
            } else {
                self.draw_screen(canvas, screen);
            }
            canvas.restore();
        }
        // Background blur over live content: the thing GPUI can't draw.
        let glass = RRect::new_rect_xy(Rect::from_xywh(300., 300., 700., 240.), 48., 48.);
        canvas.save();
        canvas.clip_rrect(glass, None, true);
        if let Some(blur) = image_filters::blur((24., 24.), None, None, None) {
            canvas.save_layer(&SaveLayerRec::default().bounds(glass.rect()).backdrop(&blur));
            canvas.draw_color(Color::from_argb(90, 255, 255, 255), None);
            canvas.restore();
        }
        canvas.restore();
        canvas.restore();
        let mut results = self.results.lock().expect("results");
        results.paints[mode].push(started.elapsed());
        results.shown[mode].push(Instant::now());
        Next::Again
    }
}

struct Proof {
    surface: Surface,
    view: NativeView,
}

impl Render for Proof {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.weak_entity();
        div()
            .size_full()
            .flex()
            .bg(rgb(0xF7F6F2))
            .text_color(rgb(0x17231F))
            .text_sm()
            .child(
                div()
                    .w(px(240.))
                    .h_full()
                    .p_4()
                    .bg(rgb(0xFFFFFF))
                    .child("Layers"),
            )
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .relative()
                    .child(self.view.clone())
                    .child(
                        canvas(
                            move |bounds: Bounds<gpui::Pixels>, window, cx| {
                                let scale = window.scale_factor();
                                this.update(cx, |this, _| {
                                    this.surface.resize(Viewport {
                                        width: (f32::from(bounds.size.width) * scale).round()
                                            as u32,
                                        height: (f32::from(bounds.size.height) * scale).round()
                                            as u32,
                                        scale,
                                    })
                                })
                                .ok();
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .child(
                        div()
                            .absolute()
                            .bottom_4()
                            .left_8()
                            .px_4()
                            .py_2()
                            .rounded_lg()
                            .bg(rgba(0x17231FE6))
                            .text_color(rgb(0xFFFFFF))
                            .child("A GPUI toolbar over the Skia canvas"),
                    ),
            )
            .child(
                div()
                    .w(px(280.))
                    .h_full()
                    .p_4()
                    .bg(rgb(0xFFFFFF))
                    .child("Design"),
            )
    }
}

fn report(results: &Results) {
    for (mode, name) in MODES.iter().enumerate() {
        let mut paints = results.paints[mode].clone();
        paints.sort();
        let shown = &results.shown[mode];
        let (Some(first), Some(last)) = (shown.first(), shown.last()) else {
            continue;
        };
        let fps = (shown.len() - 1) as f32 / last.duration_since(*first).as_secs_f32();
        let at =
            |part: f32| paints[((paints.len() - 1) as f32 * part) as usize].as_secs_f32() * 1000.;
        println!(
            "{name:>26}: {fps:5.1} fps, drawing p50 {:.2} ms, p95 {:.2} ms, worst {:.2} ms ({} frames)",
            at(0.5),
            at(0.95),
            at(1.),
            paints.len()
        );
    }
}

fn main() {
    let hold = std::env::args().any(|arg| arg == "--hold");
    gpui_platform::application().run(move |cx: &mut App| {
        let results = Arc::new(Mutex::new(Results {
            mode: 1,
            paints: Default::default(),
            shown: Default::default(),
        }));
        let bounds = Bounds::centered(None, size(px(1440.), px(900.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            focus: false,
            inactive_frame_interval: None,
            ..Default::default()
        };
        cx.open_window(options, {
            let results = Arc::clone(&results);
            move |window, cx| {
                let surface = Surface::new(Scene::new(results)).expect("a canvas");
                // SAFETY: The view is a live NSView that is in no other hierarchy.
                let view =
                    unsafe { NativeView::new(surface.view(), window, cx) }.expect("a native view");
                view.set_background(rgb(0xEAE9E4), cx);
                cx.new(|_| Proof { surface, view })
            }
        })
        .detach_and_log_err(cx);
        cx.spawn(async move |cx| {
            let timer = cx.background_executor().clone();
            for mode in [1, 0, 2] {
                results.lock().expect("results").mode = mode;
                timer.timer(Duration::from_secs(3)).await;
            }
            if hold {
                results.lock().expect("results").mode = 1;
                timer.timer(Duration::from_secs(25)).await;
            }
            report(&results.lock().expect("results"));
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}
