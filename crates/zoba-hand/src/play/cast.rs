//
//  Zoba
//  cast.rs
//
//  Created by Ngonidzashe Mangudya on 02/01/2027.
//  Copyright (c) 2027 Codecraft Solutions.
//

//! What is on the canvas while a page is played, and where.
//!
//! Screens keep their place on the page, and are only shown somewhere else.
//! So pictures of them can be used again while they move and scroll.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};

use skia_safe::{Canvas, Color4f, Paint, Rect as Area};
use zoba_doc::Rect;
use zoba_file::{Color, Id, Motion, Path};
use zoba_view::{Laid, Studio};

use super::{HINT, Play, Shown, Spot, Target};

/// How dark it gets behind a screen that lies over another.
const SHADE: f64 = 115.0;

/// The colour of what can be clicked.
const INK: Color4f = Color4f::new(0.184, 0.62, 0.502, 1.0);

/// What is on the canvas.
#[derive(Debug, Default)]
pub struct Cast {
    /// The layers, the lowest first.
    pub tops: Vec<Arc<Laid>>,
    /// How far each is from where it lies on its page.
    pub shifts: Vec<(f64, f64)>,
    /// From which layer on they are drawn together, and how solid that is.
    pub fade: Option<(usize, f32)>,
}

impl Cast {
    fn add(&mut self, laid: Arc<Laid>, shift: (f64, f64)) {
        self.tops.push(laid);
        self.shifts.push(shift);
    }
}

/// A screen without what stays where it is, and what does.
type Half = (Arc<Laid>, Vec<Arc<Laid>>);

/// Screens that were taken apart, each with what it was made from.
#[derive(Debug, Default)]
pub(super) struct Halves(Mutex<HashMap<Id, (Arc<Laid>, Half)>>);

impl Halves {
    fn of(&self, laid: &Arc<Laid>, studio: &Studio) -> Half {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let id = laid.node.path.first();
        if let Some((from, half)) = all.get(&id)
            && Arc::ptr_eq(from, laid)
        {
            return half.clone();
        }
        let half = match laid.apart(studio) {
            Some((rest, stays)) => (Arc::new(rest), stays.into_iter().map(Arc::new).collect()),
            None => (Arc::clone(laid), Vec::new()),
        };
        all.insert(id, (Arc::clone(laid), half.clone()));
        half
    }
}

/// How far from its place something is that stays while its screen scrolls.
/// What is at the top or bottom of the window stays there, and anything else
/// stops at the top once it gets there.
fn held(own: &Rect, screen: &Rect, seen: f64, down: f64) -> f64 {
    let top = own.y - screen.y;
    let under = screen.bottom() - own.bottom();
    if top + own.h <= seen && top <= under {
        down
    } else if under + own.h <= seen && under < top {
        down - (screen.h - seen).max(0.0)
    } else {
        (down - top).max(0.0)
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "it is between 0 and 255"
)]
fn shade(solid: f64) -> Color {
    Color {
        a: (SHADE * solid).clamp(0.0, 255.0) as u8,
        ..Color::rgb(0, 0, 0)
    }
}

impl Play {
    /// The part of the topmost page that the window shows.
    fn window(&self) -> Rect {
        let area = self.area(self.now());
        Rect {
            y: area.y + self.now.base.down,
            h: self.height(),
            ..area
        }
    }

    /// Where a screen is that lies over others, as far as it isn't moving.
    fn over(&self, shown: Shown, motion: Motion) -> Rect {
        let (window, area) = (self.window(), self.area(shown.screen));
        let y = if area.h > window.h {
            window.y - shown.down
        } else if motion == Motion::Up {
            window.bottom() - area.h
        } else {
            window.center().1 - area.h / 2.0
        };
        Rect {
            x: window.center().0 - area.w / 2.0,
            y,
            ..area
        }
    }

    /// Puts a screen on the canvas, with what stays in it, so much away from
    /// where it lies.
    fn put(&self, cast: &mut Cast, shown: Shown, (x, y): (f64, f64)) {
        let Some(laid) = self.view.top(shown.screen) else {
            return;
        };
        let area = laid.node.bounds();
        let (rest, stays) = self.halves.of(&laid, self.view.studio());
        cast.add(rest, (x, y));
        for own in stays {
            let by = held(&own.node.bounds(), &area, self.height(), shown.down);
            cast.add(own, (x, y + by));
        }
    }

    /// Puts all that is shown somewhere on the canvas.
    fn put_all(&self, cast: &mut Cast, spot: &Spot, by: (f64, f64)) {
        let (window, area) = (self.window(), self.area(spot.base.screen));
        // Another screen than the one that is shown is where that is.
        let x = window.center().0 - area.center().0;
        let y = window.y - area.y - spot.base.down;
        self.put(cast, spot.base, (x + by.0, y + by.1));
        for (shown, motion) in &spot.over {
            cast.add(Arc::new(Laid::shade(window, shade(1.0))), by);
            self.put_over(cast, *shown, *motion, by);
        }
    }

    fn put_over(&self, cast: &mut Cast, shown: Shown, motion: Motion, by: (f64, f64)) {
        let (area, to) = (self.area(shown.screen), self.over(shown, motion));
        self.put(cast, shown, (to.x - area.x + by.0, to.y - area.y + by.1));
    }

    /// What is on the canvas now.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "how solid something is fits an f32"
    )]
    #[must_use]
    pub fn cast(&self) -> Cast {
        let mut cast = Cast::default();
        let Some(moving) = &self.moving else {
            self.put_all(&mut cast, &self.now, (0.0, 0.0));
            return cast;
        };
        let window = self.window();
        // What comes or goes is on top, and `away` says how far it is from
        // being there.
        let (coming, under) = if moving.is_back {
            (&moving.was, &self.now)
        } else {
            (&self.now, &moving.was)
        };
        let share = moving.share();
        let away = if moving.is_back { share } else { 1.0 - share };
        let by = match moving.motion {
            Motion::None | Motion::Fade => (0.0, 0.0),
            Motion::Push => (window.w * away, 0.0),
            Motion::Up => (0.0, window.h * away),
        };
        let is_over =
            coming.over.len() == under.over.len() + 1 && coming.base.screen == under.base.screen;
        if let (true, Some((shown, motion))) = (is_over, coming.over.last()) {
            self.put_all(&mut cast, under, (0.0, 0.0));
            cast.add(Arc::new(Laid::shade(window, shade(1.0 - away))), (0.0, 0.0));
            if moving.motion == Motion::Fade {
                cast.fade = Some((cast.tops.len(), (1.0 - away) as f32));
            }
            self.put_over(&mut cast, *shown, *motion, by);
            return cast;
        }
        // What is pushed away goes as far as what pushes it comes.
        let pushed = match moving.motion {
            Motion::Push => (-window.w * (1.0 - away), 0.0),
            _ => (0.0, 0.0),
        };
        self.put_all(&mut cast, under, pushed);
        if moving.motion == Motion::Fade {
            cast.fade = Some((cast.tops.len(), (1.0 - away) as f32));
        }
        self.put_all(&mut cast, coming, by);
        cast
    }

    /// What is at a point of the window.
    pub(super) fn target(&self, at: (f64, f64)) -> Target {
        let (x, y) = self.camera().page(at);
        let mut cast = Cast::default();
        match self.now.over.last() {
            Some((shown, motion)) => self.put_over(&mut cast, *shown, *motion, (0.0, 0.0)),
            None => self.put_all(&mut cast, &self.now, (0.0, 0.0)),
        }
        if !self.window().holds(x, y) {
            return if self.now.over.is_empty() {
                Target::Nothing
            } else {
                Target::Outside
            };
        }
        let studio = self.view.studio();
        for (laid, shift) in cast.tops.iter().zip(&cast.shifts).rev() {
            let chain: Vec<Path> = laid.touched(studio, (x - shift.0, y - shift.1));
            if chain.is_empty() {
                continue;
            }
            let mut links = chain.iter().rev().filter_map(|path| {
                let go = laid.find(path)?.node.go.clone()?;
                Some((path.clone(), go))
            });
            // A bar that stays is still in its screen.
            let whole = || {
                let screen = self.now.top().screen;
                let go = self.view.top(screen)?.node.go.clone()?;
                Some((screen.into(), go))
            };
            return match links.next().or_else(whole) {
                Some((path, go)) if self.leads(&go) => Target::Link { path, go },
                _ => Target::Nothing,
            };
        }
        if self.now.over.is_empty() {
            Target::Nothing
        } else {
            Target::Outside
        }
    }

    /// Whether a link leads to something that is there.
    fn leads(&self, go: &zoba_file::Go) -> bool {
        go.screen().is_none_or(|screen| self.view.can_show(screen))
    }

    /// The boxes of what can be clicked, in the window.
    fn links(&self) -> Vec<Rect> {
        let mut cast = Cast::default();
        match self.now.over.last() {
            Some((shown, motion)) => self.put_over(&mut cast, *shown, *motion, (0.0, 0.0)),
            None => self.put_all(&mut cast, &self.now, (0.0, 0.0)),
        }
        let camera = self.camera();
        let all = cast.tops.iter().zip(&cast.shifts);
        let all = all.flat_map(|(laid, shift)| {
            let links = laid.links().into_iter();
            let links = links.filter(|link| self.leads(&link.go));
            links.map(move |link| link.area.moved(shift.0, shift.1))
        });
        all.map(|area| camera.on_canvas(&area)).collect()
    }

    /// Covers what sticks out of the screen, and shows what can be clicked
    /// after a click on nothing. The canvas counts in points.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a window has fewer points than an f32 can count"
    )]
    pub fn draw(&self, canvas: &Canvas) {
        if !self.hint.is_zero() {
            let solid = (self.hint.as_secs_f32() / HINT.as_secs_f32()).min(1.0);
            let mut paint = Paint::new(INK, None);
            paint.set_anti_alias(true);
            for own in self.links() {
                let own = Area::from_xywh(own.x as f32, own.y as f32, own.w as f32, own.h as f32);
                paint.set_alpha_f(0.28 * solid);
                canvas.draw_round_rect(own, 4.0, 4.0, &paint);
            }
        }
        let own = self.camera().on_canvas(&self.area(self.now()));
        let (w, h) = self.size;
        let around = [
            (0.0, 0.0, w, own.y),
            (0.0, own.bottom(), w, h),
            (0.0, 0.0, own.x, h),
            (own.right(), 0.0, w, h),
        ];
        let paint = Paint::new(Color4f::new(0.0, 0.0, 0.0, 1.0), None);
        for (left, top, right, bottom) in around {
            if right > left && bottom > top {
                let bar = Area::new(left as f32, top as f32, right as f32, bottom as f32);
                canvas.draw_rect(bar, &paint);
            }
        }
    }
}

#[cfg(test)]
#[path = "cast_tests.rs"]
mod tests;
