//
//  Zoba
//  stage.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A page as a window shows it: drawn again and again, while somebody looks
//! around and changes it.
//!
//! Large designs have tens of thousands of layers, too many to draw for every
//! frame. So what stands still is kept as pictures, in tiles, and only what
//! has changed or comes into view is drawn. When the zoom changes, the
//! pictures there are stand in for a moment, stretched, until there is time
//! to draw sharp ones.
//!
//! Tiles are made wherever the canvas is. In a window that is the graphics
//! card, and in tests it is memory.

mod shown;

use std::{
    collections::HashMap,
    fmt,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use skia_safe::{Canvas, Color4f, IRect, Image};
use zoba_doc::Node;
use zoba_draw::{Artist, Pictures, Stock};
use zoba_file::Color;

use self::shown::{Shown, Stand};
use crate::{Camera, Laid};

/// How much memory tiles may take, in bytes, before those out of sight go.
const MEMORY: usize = 384 << 20;

/// How long the zoom or a layer has to stay the same before it is worth
/// keeping a picture of it.
const SETTLED: Duration = Duration::from_millis(140);

/// How long a frame may take over things that could wait.
const SPARE: Duration = Duration::from_millis(5);

/// How long a frame may take over things that have changed.
const PATIENCE: Duration = Duration::from_millis(14);

/// How many pixels around the canvas are drawn ahead.
const AHEAD: i32 = 512;

/// After how many frames a layer that isn't on the page any more is forgotten.
const GONE: u64 = 600;

/// The latest pictures of live web pages.
pub type LivePages = Arc<dyn Fn(&Node) -> Option<Image> + Send + Sync>;

/// What is on the canvas.
#[derive(Clone)]
pub struct Scene {
    /// Tells designs apart, so that going from one to another and back needs
    /// nothing drawn again.
    pub design: u64,
    /// The layers on the page, the lowest first.
    pub tops: Vec<Arc<Laid>>,
    /// How far each of them is from where it lies on the page. Those that
    /// aren't in the list are where they lie.
    pub shifts: Vec<(f64, f64)>,
    /// From which layer on they are drawn together, and how solid that is.
    pub fade: Option<(usize, f32)>,
    /// The colour of the page behind them.
    pub ground: Color,
    /// From where the page is looked at.
    pub camera: Camera,
    /// The folder of the design, where pictures it links to are.
    pub folder: Option<Arc<Path>>,
    /// Pictures of live web pages, and a number that goes up with each new
    /// one.
    pub live: Option<(LivePages, u64)>,
    /// Whether shaders move.
    pub plays: bool,
}

impl fmt::Debug for Scene {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Scene")
            .field("design", &self.design)
            .field("tops", &self.tops.len())
            .field("camera", &self.camera)
            .finish_non_exhaustive()
    }
}

/// The moment a frame is for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    /// How many pixels a point of the canvas has.
    pub scale: f64,
    /// The time since the canvas was made.
    pub time: Duration,
    /// Where the pointer is on the canvas, in points.
    pub pointer: Option<(f64, f64)>,
}

/// What has to happen after a frame. The most urgent is the least.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Next {
    /// Draw again straight away. There is more to do.
    Again,
    /// Draw again after a while, unless something changes sooner.
    In(Duration),
    /// Wait until something changes.
    Rest,
}

/// What a frame took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Work {
    /// Tiles that were drawn.
    pub tiles: usize,
    /// Layers that were drawn straight on the canvas.
    pub direct: usize,
    /// Layers that were shown by a stretched or older picture.
    pub stand_ins: usize,
    /// How much memory all tiles take, in bytes.
    pub kept: usize,
}

/// Draws a page again and again, as fast as it can.
pub struct Stage {
    artist: Artist,
    pictures: Pictures,
    shown: HashMap<(u64, zoba_file::Path), Shown>,
    /// How many frames there have been.
    count: u64,
    /// The zoom of the last frame, and when it last changed.
    zoom: Option<(f64, Option<Duration>)>,
    work: Work,
    limits: Limits,
}

/// How much a stage may take.
#[derive(Clone, Copy, Debug)]
struct Limits {
    memory: usize,
    spare: Duration,
    patience: Duration,
}

/// One frame while it is drawn.
struct Frame<'a> {
    canvas: &'a Canvas,
    scene: &'a Scene,
    moment: &'a Moment,
    artist: &'a mut Artist,
    /// Which frame it is.
    count: u64,
    started: Instant,
    /// The canvas, in pixels.
    window: IRect,
    /// Whether the zoom stays the same.
    is_settled: bool,
    /// How many pictures have been read.
    read: u64,
    /// How long what is drawn straight on the canvas will take.
    direct: Duration,
    limits: Limits,
    work: Work,
}

impl fmt::Debug for Stage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stage")
            .field("work", &self.work)
            .finish_non_exhaustive()
    }
}

impl Stage {
    /// A stage with the fonts and pictures of others.
    #[must_use]
    pub fn new(stock: &Stock) -> Self {
        Self {
            artist: Artist::new(stock),
            pictures: stock.pictures.clone(),
            shown: HashMap::new(),
            count: 0,
            zoom: None,
            work: Work::default(),
            limits: Limits {
                memory: MEMORY,
                spare: SPARE,
                patience: PATIENCE,
            },
        }
    }

    /// What the last frame took.
    #[must_use]
    pub const fn work(&self) -> Work {
        self.work
    }

    /// Lets go of every picture. Those that a graphics card has are of no use
    /// to another one.
    pub fn forget(&mut self) {
        self.shown.clear();
    }

    /// Draws a frame over the whole canvas.
    pub fn paint(&mut self, canvas: &Canvas, scene: &Scene, moment: &Moment) -> Next {
        let scale = scene.camera.zoom * moment.scale;
        let mut next = self.follow(scale, moment.time);
        self.count += 1;
        let ground = scene.ground;
        canvas.clear(Color4f::from(skia_safe::Color::from_argb(
            ground.a, ground.r, ground.g, ground.b,
        )));
        // The page moves by whole pixels, so that pictures of it still fit.
        let camera = scene.camera.steady(moment.scale);
        let mut frame = Frame {
            canvas,
            scene,
            moment,
            artist: &mut self.artist,
            count: self.count,
            started: Instant::now(),
            window: IRect::from_size(canvas.base_layer_size()),
            is_settled: next == Next::Rest,
            read: self.pictures.version(),
            direct: Duration::ZERO,
            limits: self.limits,
            work: Work::default(),
        };

        let mut ways = Vec::with_capacity(scene.tops.len());
        for (at, laid) in scene.tops.iter().enumerate() {
            let key = (scene.design, laid.node.path.clone());
            let shown = self
                .shown
                .entry(key.clone())
                .or_insert_with(|| Shown::new(laid, &mut frame));
            shown.meet(laid, &mut frame);
            let shift = scene.shifts.get(at).copied().unwrap_or_default();
            let stand = Stand::new(&camera, laid, scale, shift);
            if shown.is_in_sight(&stand, &frame) {
                let (way, after) = shown.choose(&stand, &mut frame);
                next = next.min(after);
                ways.push((key, stand, way, at));
            }
        }
        // Tiles are made before anything goes on the canvas, so the graphics
        // card doesn't have to go back and forth.
        let mut is_faded = false;
        for (key, stand, way, at) in &ways {
            if let Some((_, solid)) = scene.fade.filter(|(from, _)| !is_faded && at >= from) {
                canvas.save_layer_alpha_f(None, solid.clamp(0.0, 1.0));
                is_faded = true;
            }
            if let Some(shown) = self.shown.get_mut(key) {
                next = next.min(shown.show(*way, stand, &mut frame));
            }
        }
        if is_faded {
            canvas.restore();
        }
        if frame.is_settled && next != Next::Again {
            let around = frame.window.with_outset((AHEAD, AHEAD));
            for (key, stand, way, _) in &ways {
                let shown = self.shown.get_mut(key);
                if shown.is_some_and(|shown| !shown.look_ahead(*way, stand, &around, &mut frame)) {
                    next = Next::Again;
                    break;
                }
            }
        }
        self.work = frame.work;
        self.tidy();
        next
    }

    /// Notices when the zoom changes, and says how long it is until it counts
    /// as settled.
    fn follow(&mut self, scale: f64, now: Duration) -> Next {
        #[expect(clippy::float_cmp, reason = "any change counts")]
        let changed = match self.zoom {
            Some((before, changed)) if before == scale => changed,
            Some(_) => Some(now),
            None => None,
        };
        self.zoom = Some((scale, changed));
        wait(changed, now).map_or(Next::Rest, Next::In)
    }

    /// Lets go of pictures that weren't needed for longest, until the rest
    /// fits.
    fn tidy(&mut self) {
        let count = self.count;
        for shown in self.shown.values_mut() {
            shown.tidy(count);
        }
        if count.is_multiple_of(GONE) {
            self.shown.retain(|_, shown| shown.seen + GONE >= count);
        }
        let mut kept: usize = self.shown.values().map(Shown::bytes).sum();
        if kept > self.limits.memory {
            let mut ages: Vec<u64> = self.shown.values().flat_map(Shown::ages).collect();
            ages.sort_unstable();
            ages.dedup();
            // What is on the canvas now stays whatever it takes.
            for age in ages.into_iter().filter(|age| *age < count) {
                for shown in self.shown.values_mut() {
                    shown.drop_older(age + 1);
                }
                kept = self.shown.values().map(Shown::bytes).sum();
                if kept <= self.limits.memory {
                    break;
                }
            }
        }
        self.work.kept = kept;
    }
}

/// How long it is until something that changed counts as settled.
fn wait(changed: Option<Duration>, now: Duration) -> Option<Duration> {
    let left = SETTLED.saturating_sub(now.saturating_sub(changed?));
    (!left.is_zero()).then_some(left)
}

#[cfg(test)]
#[path = "stage_tests.rs"]
mod tests;
