//
//  Zoba
//  shown.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! One layer of a page on the stage, and the pictures there are of it.

use std::{collections::HashMap, sync::Arc, time::Duration, time::Instant};

use skia_safe::{
    AlphaType, Color, FilterMode, IRect, Image, Paint, Rect as SkRect, SamplingOptions,
    canvas::SrcRectConstraint,
};
use zoba_doc::Shape;
use zoba_draw::{Lean, Look, Stir};

use super::{Frame, Next, wait};
use crate::{Camera, Laid};

/// How many pixels the side of a tile has, at most.
const TILE: i32 = 1024;

/// How many tiles that could wait a frame may draw.
const AT_ONCE: usize = 8;

/// How many zooms of a layer are kept.
const LEVELS: usize = 3;

/// How far a picture may be stretched, as a power of two, before it is better
/// to draw a new one.
const STRETCH: f64 = 1.5;

/// How long drawing one layer takes, before anybody has measured it.
const GUESS: Duration = Duration::from_nanos(1_500);

/// When to look again for pictures that are still being read.
const COMING: Duration = Duration::from_millis(60);

/// When shaders move on.
const STEP: Duration = Duration::from_millis(16);

/// A layer on the page and the pictures there are of it.
pub(super) struct Shown {
    laid: Arc<Laid>,
    lean: Lean,
    /// Whether a live web page is in it.
    has_page: bool,
    /// The pictures of live pages it was drawn with.
    live: u64,
    /// Whether something in it moves.
    moves: bool,
    /// How long it takes to draw.
    cost: Duration,
    /// When it last changed.
    changed: Option<Duration>,
    /// When it was last somewhere else on the page.
    moved: Option<Duration>,
    /// How many pictures had been read when one it needs was still missing.
    coming: Option<u64>,
    levels: Vec<Level>,
    /// The last frame it was on the page.
    pub seen: u64,
}

/// Pictures of a layer at one zoom.
struct Level {
    /// How many pixels a unit takes.
    scale: f64,
    /// Where between two pixels the layer starts.
    phase: (f64, f64),
    /// The pixels the layer reaches, counted from the one it starts in.
    area: IRect,
    /// Whether the layer has changed since.
    is_old: bool,
    /// By how many tiles they are from the left and top of the area.
    tiles: HashMap<(i32, i32), Tile>,
    /// The last frame it was shown in.
    used: u64,
}

struct Tile {
    image: Image,
    /// The pixels it covers, counted from the one the layer starts in.
    cut: IRect,
    /// How many more pixels it has on every side.
    margin: i32,
    /// The last frame it was needed for.
    used: u64,
}

/// Where a layer is on the canvas.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stand {
    /// How many pixels a unit takes.
    scale: f64,
    /// Where it starts, in pixels from the top left of the canvas.
    start: (f64, f64),
}

/// How a layer gets on the canvas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    /// It is drawn there.
    Direct,
    /// By the pictures of one of its levels.
    Level(usize),
}

/// What became of the tiles that were missing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Filled {
    /// They are all there now.
    All,
    /// There wasn't time for all of them.
    Some,
    /// It can't be kept as pictures.
    Cant,
}

impl Stand {
    /// Where a layer is from `camera`, when a unit takes `scale` pixels. It is
    /// `shift` away from where it lies on the page, in whole pixels, so that
    /// pictures of it still fit.
    pub fn new(camera: &Camera, laid: &Laid, scale: f64, shift: (f64, f64)) -> Self {
        // The same place comes out a hair's breadth off from frame to frame.
        let steady = |at: f64| (at * scale * 256.0).round() / 256.0;
        Self {
            scale,
            start: (
                steady(laid.node.rect.x - camera.x) + (shift.0 * scale).round(),
                steady(laid.node.rect.y - camera.y) + (shift.1 * scale).round(),
            ),
        }
    }

    /// The pixel it starts in.
    fn pixel(&self) -> (f64, f64) {
        (self.start.0.floor(), self.start.1.floor())
    }

    /// Where in that pixel.
    fn phase(&self) -> (f64, f64) {
        let pixel = self.pixel();
        (self.start.0 - pixel.0, self.start.1 - pixel.1)
    }
}

impl Level {
    fn new(laid: &Laid, scale: f64, phase: (f64, f64)) -> Self {
        Self {
            scale,
            phase,
            area: reach(laid, scale, phase),
            is_old: false,
            tiles: HashMap::new(),
            used: 0,
        }
    }

    /// Whether it is for the same zoom.
    #[expect(clippy::float_cmp, reason = "the same zoom gives the same number")]
    fn is_as_large(&self, stand: &Stand) -> bool {
        self.scale == stand.scale
    }

    #[expect(clippy::float_cmp, reason = "the same zoom gives the same number")]
    fn is_for(&self, scale: f64, phase: (f64, f64)) -> bool {
        self.scale == scale
            && !self.is_old
            && (self.phase.0 - phase.0).abs() < 0.02
            && (self.phase.1 - phase.1).abs() < 0.02
    }

    /// The pixels of this level that part of the canvas shows.
    fn seen(&self, stand: &Stand, window: &IRect) -> Option<IRect> {
        let ratio = self.scale / stand.scale;
        let along = |edge: i32, start: f64, phase: f64| (f64::from(edge) - start) * ratio + phase;
        let (across, down) = (
            |edge| along(edge, stand.start.0, self.phase.0),
            |edge| along(edge, stand.start.1, self.phase.1),
        );
        let cut = IRect::new(
            whole(across(window.left).floor()),
            whole(down(window.top).floor()),
            whole(across(window.right).ceil()),
            whole(down(window.bottom).ceil()),
        );
        IRect::intersect(&cut, &self.area)
    }

    /// The tiles that some of its pixels are on.
    fn tiles_of(&self, cut: &IRect) -> impl Iterator<Item = (i32, i32)> + use<> {
        let along =
            |first: i32, last: i32, from: i32| (first - from) / TILE..(last - 1 - from) / TILE + 1;
        let across = along(cut.left, cut.right, self.area.left);
        let down = along(cut.top, cut.bottom, self.area.top);
        down.flat_map(move |y| across.clone().map(move |x| (x, y)))
    }

    /// The pixels on a tile.
    fn cut(&self, (x, y): (i32, i32)) -> Option<IRect> {
        let (left, top) = (self.area.left + x * TILE, self.area.top + y * TILE);
        IRect::intersect(&IRect::from_xywh(left, top, TILE, TILE), &self.area)
    }

    /// Whether there is a picture of all that part of the canvas shows.
    fn shows(&self, stand: &Stand, window: &IRect) -> bool {
        self.seen(stand, window)
            .is_none_or(|cut| self.tiles_of(&cut).all(|at| self.tiles.contains_key(&at)))
    }

    /// How far its pictures have to be stretched, as a power of two.
    fn stretch(&self, stand: &Stand) -> f64 {
        (stand.scale / self.scale).log2().abs()
    }
}

impl Shown {
    pub fn new(laid: &Arc<Laid>, frame: &mut Frame<'_>) -> Self {
        let mut shown = Self {
            laid: Arc::clone(laid),
            lean: Lean::Yes,
            has_page: false,
            live: 0,
            moves: false,
            cost: Duration::ZERO,
            changed: None,
            moved: None,
            coming: None,
            levels: Vec::new(),
            seen: 0,
        };
        shown.look_at(frame);
        shown
    }

    /// Finds out what there is to know about the layer as it is now.
    fn look_at(&mut self, frame: &mut Frame<'_>) {
        let mut count = 0;
        self.has_page = false;
        self.laid.node.walk(&mut |node| {
            count += 1;
            self.has_page |= matches!(node.shape, Shape::Web { .. });
        });
        self.lean = frame.artist.leans(&self.laid.node);
        self.moves = false;
        self.cost = GUESS * count;
    }

    /// Takes the layer as it is now.
    pub fn meet(&mut self, laid: &Arc<Laid>, frame: &mut Frame<'_>) {
        self.seen = frame.count;
        let live = frame.scene.live.as_ref().map_or(0, |(_, version)| *version);
        let has_new_page = self.has_page && self.live != live;
        self.live = live;
        let has_read = self.coming.is_some_and(|before| before != frame.read);
        let is_same = Arc::ptr_eq(&self.laid, laid) || self.laid.looks_like(laid);
        let place = |laid: &Laid| (laid.node.rect.x, laid.node.rect.y);
        if place(&self.laid) != place(laid) {
            self.moved = Some(frame.moment.time);
        }
        self.laid = Arc::clone(laid);
        if !is_same {
            self.changed = Some(frame.moment.time);
            self.look_at(frame);
        }
        if !is_same || has_read || has_new_page {
            self.coming = None;
            for level in &mut self.levels {
                level.is_old = true;
            }
        }
    }

    pub fn is_in_sight(&self, stand: &Stand, frame: &Frame<'_>) -> bool {
        let reach = reach(&self.laid, stand.scale, stand.phase());
        let (x, y) = stand.pixel();
        // Far off, numbers don't fit in pixels any more.
        let within = |start: f64, first: i32, last: i32, side: i32| {
            start + f64::from(last) > 0.0 && start + f64::from(first) < f64::from(side)
        };
        within(x, reach.left, reach.right, frame.window.right)
            && within(y, reach.top, reach.bottom, frame.window.bottom)
    }

    /// Decides how the layer gets on the canvas, and draws the tiles that
    /// takes.
    pub fn choose(&mut self, stand: &Stand, frame: &mut Frame<'_>) -> (Way, Next) {
        if self.lean == Lean::Yes || self.moves && frame.scene.plays {
            return (Way::Direct, Next::Rest);
        }
        let window = frame.window;
        let shows = |level: &Level| level.shows(stand, &window);
        let exact = self
            .levels
            .iter()
            .position(|level| level.is_for(stand.scale, stand.phase()) && shows(level));
        if let Some(exact) = exact {
            return (Way::Level(exact), Next::Rest);
        }
        let quiet = wait(self.changed, frame.moment.time);
        let is_changing = quiet.is_some() || !frame.is_settled;
        // Getting it to the graphics card takes about as long again.
        let cost = self.cost * 2;
        if is_changing && frame.direct + cost <= frame.limits.spare {
            // It isn't worth keeping yet, and there is time to draw it.
            frame.direct += cost;
            return (Way::Direct, quiet.map_or(Next::Rest, Next::In));
        }
        // The best picture there is until then: as it is now rather than as
        // it was before, and as near to this zoom as can be.
        let stand_in = self
            .levels
            .iter()
            .enumerate()
            .filter(|(_, level)| level.stretch(stand) <= STRETCH && shows(level))
            .min_by(|(_, a), (_, b)| {
                let order = a.is_old.cmp(&b.is_old);
                order.then(a.stretch(stand).total_cmp(&b.stretch(stand)))
            })
            .map(|(at, level)| (at, level.is_old));
        if let Some((at, false)) = stand_in {
            // On the move, half a pixel can't be seen.
            let still = wait(self.moved, frame.moment.time);
            if let (Some(still), true) = (still, self.levels[at].is_as_large(stand)) {
                return (Way::Level(at), Next::In(still));
            }
            if !frame.is_settled {
                return (Way::Level(at), Next::Rest);
            }
        }
        let until = stand_in.map(|(_, is_old)| {
            if is_old {
                frame.limits.patience
            } else {
                frame.limits.spare
            }
        });
        let level = if frame.is_settled {
            self.level(stand.scale, stand.phase())
        } else {
            // On the way to another zoom, one that will do for a while.
            let near = (stand.scale.log2() * 2.0).ceil() / 2.0;
            self.level(near.exp2(), (0.0, 0.0))
        };
        match (self.fill(level, stand, &window, until, frame), stand_in) {
            (Filled::All, _) => (Way::Level(level), Next::Rest),
            (Filled::Some, Some((at, _))) => (Way::Level(at), Next::Again),
            (Filled::Some | Filled::Cant, _) => (Way::Direct, Next::Rest),
        }
    }

    /// The level for a zoom, which may have no tiles yet.
    fn level(&mut self, scale: f64, phase: (f64, f64)) -> usize {
        let there = self.levels.iter().position(|own| own.is_for(scale, phase));
        there.unwrap_or_else(|| {
            self.levels.push(Level::new(&self.laid, scale, phase));
            self.levels.len() - 1
        })
    }

    /// Draws the tiles a level lacks for part of the canvas. With `until`,
    /// only as many as there is time for, but one at least.
    fn fill(
        &mut self,
        level: usize,
        stand: &Stand,
        window: &IRect,
        until: Option<Duration>,
        frame: &mut Frame<'_>,
    ) -> Filled {
        let own = &mut self.levels[level];
        own.used = frame.count;
        let Some(seen) = own.seen(stand, window) else {
            return Filled::All;
        };
        let margin = match self.lean {
            Lean::Within(near) => {
                whole((f64::from(near) * own.scale).ceil() + 2.0).clamp(0, TILE / 2)
            }
            Lean::No | Lean::Yes => 0,
        };
        for at in own.tiles_of(&seen) {
            if own.tiles.contains_key(&at) {
                continue;
            }
            let is_late = until.is_some_and(|until| {
                frame.work.tiles >= AT_ONCE
                    || frame.work.tiles > 0 && frame.started.elapsed() > until
            });
            if is_late {
                return Filled::Some;
            }
            let Some(cut) = own.cut(at) else { continue };
            let began = Instant::now();
            let Some((image, stir)) = own.draw(&self.laid, &cut, margin, frame) else {
                // The graphics card has no room left.
                return Filled::Cant;
            };
            self.cost = began.elapsed();
            frame.work.tiles += 1;
            if stir.coming {
                self.coming = Some(frame.read);
            }
            if (stir.time || stir.pointer) && frame.scene.plays {
                self.moves = true;
                return Filled::Cant;
            }
            let tile = Tile {
                image,
                cut,
                margin,
                used: frame.count,
            };
            own.tiles.insert(at, tile);
        }
        Filled::All
    }

    /// Puts the layer on the canvas.
    pub fn show(&mut self, way: Way, stand: &Stand, frame: &mut Frame<'_>) -> Next {
        match way {
            Way::Direct => {
                let began = Instant::now();
                let stir = self.draw(stand, frame);
                self.cost = began.elapsed();
                frame.work.direct += 1;
                self.moves = (stir.time || stir.pointer) && frame.scene.plays;
                if self.moves && stir.time {
                    return Next::In(STEP);
                }
                if stir.coming {
                    return Next::In(COMING);
                }
            }
            Way::Level(level) => {
                let own = &mut self.levels[level];
                own.used = frame.count;
                if !own.is_for(stand.scale, stand.phase()) {
                    frame.work.stand_ins += 1;
                }
                own.show(stand, frame);
            }
        }
        if self.coming.is_some() {
            Next::In(COMING)
        } else {
            Next::Rest
        }
    }

    /// Draws the layer straight on the canvas.
    fn draw(&self, stand: &Stand, frame: &mut Frame<'_>) -> Stir {
        let canvas = frame.canvas;
        canvas.save();
        canvas.translate((px(stand.start.0), px(stand.start.1)));
        canvas.scale((px(stand.scale), px(stand.scale)));
        let pointer = frame.moment.pointer.map(|(x, y)| {
            let scale = frame.moment.scale;
            (px(x * scale), px(y * scale))
        });
        draw(&self.laid, pointer, canvas, frame);
        canvas.restore();
        frame.artist.stirred()
    }

    /// Draws what is just out of sight, while there is time. Says whether all
    /// of it is there now.
    pub fn look_ahead(
        &mut self,
        way: Way,
        stand: &Stand,
        around: &IRect,
        frame: &mut Frame<'_>,
    ) -> bool {
        let Way::Level(level) = way else { return true };
        if !self.levels[level].is_for(stand.scale, stand.phase()) {
            return true;
        }
        let spare = Some(frame.limits.spare);
        self.fill(level, stand, around, spare, frame) != Filled::Some
    }

    /// Lets go of pictures that aren't needed after the frame `count`.
    pub fn tidy(&mut self, count: u64) {
        self.levels
            .retain(|level| level.used == count || !level.is_old && !level.tiles.is_empty());
        if self.levels.len() > LEVELS {
            self.levels
                .sort_by_key(|level| std::cmp::Reverse(level.used));
            self.levels.truncate(LEVELS);
        }
    }

    /// How much memory its pictures take.
    pub fn bytes(&self) -> usize {
        self.levels
            .iter()
            .flat_map(|level| level.tiles.values())
            .map(|tile| tile.image.image_info().compute_min_byte_size())
            .sum()
    }

    /// The frames its pictures were last needed for.
    pub fn ages(&self) -> impl Iterator<Item = u64> {
        let tiles = self.levels.iter().flat_map(|level| level.tiles.values());
        tiles.map(|tile| tile.used)
    }

    /// Drops the pictures that weren't needed since the frame `count`.
    pub fn drop_older(&mut self, count: u64) {
        for level in &mut self.levels {
            level.tiles.retain(|_, tile| tile.used >= count);
        }
    }
}

impl Level {
    /// Draws a part of the layer as a picture.
    fn draw(
        &self,
        laid: &Laid,
        cut: &IRect,
        margin: i32,
        frame: &mut Frame<'_>,
    ) -> Option<(Image, Stir)> {
        let size = (cut.width() + margin * 2, cut.height() + margin * 2);
        let info = frame.canvas.image_info().with_dimensions(size);
        let info = info.with_alpha_type(AlphaType::Premul);
        let mut surface = frame.canvas.new_surface(&info, None)?;
        let canvas = surface.canvas();
        canvas.clear(Color::TRANSPARENT);
        canvas.translate((
            px(self.phase.0 - f64::from(cut.left - margin)),
            px(self.phase.1 - f64::from(cut.top - margin)),
        ));
        canvas.scale((px(self.scale), px(self.scale)));
        draw(laid, None, canvas, frame);
        Some((surface.image_snapshot(), frame.artist.stirred()))
    }

    /// Puts its pictures on the canvas, stretched when they are for another
    /// zoom.
    fn show(&mut self, stand: &Stand, frame: &Frame<'_>) {
        let Some(seen) = self.seen(stand, &frame.window) else {
            return;
        };
        let has_all_pixels = self.is_as_large(stand);
        let ratio = stand.scale / self.scale;
        // Without smooth edges, tiles that touch leave no line between them.
        let mut paint = Paint::default();
        paint.set_anti_alias(false);
        for at in self.tiles_of(&seen) {
            let Some(tile) = self.tiles.get_mut(&at) else {
                continue;
            };
            tile.used = frame.count;
            let cut = &tile.cut;
            let inner = IRect::from_wh(cut.width(), cut.height());
            let inner = SkRect::from(inner.with_offset((tile.margin, tile.margin)));
            let (place, sampling) = if has_all_pixels {
                let x = (stand.start.0 - self.phase.0).round();
                let y = (stand.start.1 - self.phase.1).round();
                let place = SkRect::from_xywh(
                    px(x + f64::from(cut.left)),
                    px(y + f64::from(cut.top)),
                    inner.width(),
                    inner.height(),
                );
                (place, SamplingOptions::default())
            } else {
                let along = |start: f64, edge: i32, phase: f64| {
                    px(start + (f64::from(edge) - phase) * ratio)
                };
                let place = SkRect::new(
                    along(stand.start.0, cut.left, self.phase.0),
                    along(stand.start.1, cut.top, self.phase.1),
                    along(stand.start.0, cut.right, self.phase.0),
                    along(stand.start.1, cut.bottom, self.phase.1),
                );
                (place, SamplingOptions::from(FilterMode::Linear))
            };
            frame.canvas.draw_image_rect_with_sampling_options(
                &tile.image,
                Some((&inner, SrcRectConstraint::Strict)),
                place,
                sampling,
                &paint,
            );
        }
    }
}

/// Draws a layer on a canvas whose 0, 0 is where the layer is.
fn draw(
    laid: &Laid,
    pointer: Option<(f32, f32)>,
    canvas: &skia_safe::Canvas,
    frame: &mut Frame<'_>,
) {
    let scene = frame.scene;
    let look = Look {
        time: if scene.plays {
            frame.moment.time.as_secs_f32()
        } else {
            0.0
        },
        pointer,
        snap: true,
        wait: false,
        folder: scene.folder.as_deref(),
        live: match &scene.live {
            Some((live, _)) => &**live,
            None => &|_| None,
        },
    };
    frame.artist.draw_in_place(canvas, &laid.node, &look);
}

/// The pixels a layer reaches, counted from the one it starts in.
fn reach(laid: &Laid, scale: f64, phase: (f64, f64)) -> IRect {
    let all = laid.reach.union(&laid.node.bounds());
    let all = all.moved(-laid.node.rect.x, -laid.node.rect.y);
    IRect::new(
        whole((all.x * scale + phase.0).floor() - 1.0),
        whole((all.y * scale + phase.1).floor() - 1.0),
        whole((all.right() * scale + phase.0).ceil() + 1.0),
        whole((all.bottom() * scale + phase.1).ceil() + 1.0),
    )
}

/// A whole number of pixels. Nobody looks at anything as far as a billion
/// away.
#[expect(clippy::cast_possible_truncation, reason = "it is kept small enough")]
fn whole(pixels: f64) -> i32 {
    pixels.clamp(-1e9, 1e9) as i32
}

#[expect(clippy::cast_possible_truncation, reason = "Skia draws in f32")]
const fn px(pixels: f64) -> f32 {
    pixels as f32
}
