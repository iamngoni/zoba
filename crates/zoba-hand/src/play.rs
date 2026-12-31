//
//  Zoba
//  play.rs
//
//  Created by Ngonidzashe Mangudya on 31/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Playing a page: one screen at a time, as large as the window, with nothing
//! around it.
//!
//! A [`Play`] knows which screen is shown, how one came to it, and how far
//! down it one is. It changes nothing about the design, and others may go on
//! changing that meanwhile.

use std::sync::Arc;

use skia_safe::{Canvas, Color4f, Paint, Rect as Area};
use zoba_doc::Rect;
use zoba_file::{Color, Id};
use zoba_view::{Camera, Laid, View};

use crate::acts::screens;

/// What is around a screen.
const GROUND: Color = Color::rgb(0, 0, 0);

/// How wide a phone's screen is at most.
const PHONE: f64 = 600.0;

/// How many times as high as wide a phone is at most. What is higher than
/// that is a long page on a phone.
const PHONE_HEIGHT: f64 = 2.3;

/// The same for everything wider, from sheets of paper to desktops.
const HEIGHT: f64 = 1.5;

/// How high a phone is where all that is known is that its page is longer.
const USUAL_PHONE: f64 = 2.17;

/// How much of what was seen can still be seen a screenful further down.
const KEPT: f64 = 0.1;

/// Where in a page's screens one is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    /// Which one is shown, counted from 1.
    pub at: usize,
    /// How many there are.
    pub of: usize,
}

/// A page that is being played.
#[derive(Debug)]
pub struct Play {
    view: Arc<View>,
    page: Id,
    /// The screens, in the order one reads them.
    order: Vec<Id>,
    /// Which of them is shown.
    at: usize,
    /// The screens one came from, the latest last.
    past: Vec<Id>,
    /// How big the window is, in points.
    size: (f64, f64),
    /// How far down the screen one is, in the design's own units.
    down: f64,
}

impl Play {
    /// Plays a page from the screen on that a layer is or is in, or from the
    /// first. There is nothing to play on a page without screens.
    #[must_use]
    pub fn new(view: &Arc<View>, page: Id, from: Option<Id>) -> Option<Self> {
        let order = order_of(view, page);
        if order.is_empty() {
            return None;
        }
        let from = from.and_then(|from| view.doc().top_of(from));
        let at = from.and_then(|from| order.iter().position(|own| *own == from));
        Some(Self {
            view: Arc::clone(view),
            page,
            order,
            at: at.unwrap_or(0),
            past: Vec::new(),
            size: (0.0, 0.0),
            down: 0.0,
        })
    }

    /// The screen that is shown.
    #[must_use]
    pub fn now(&self) -> Id {
        self.order[self.at]
    }

    /// Which one that is.
    #[must_use]
    pub const fn place(&self) -> Place {
        Place {
            at: self.at + 1,
            of: self.order.len(),
        }
    }

    /// Takes in a new version of the design. When the screen that is shown has
    /// gone, one is back where one came from, or else at the one that has
    /// taken its place. Says whether there is anything left to play.
    #[must_use]
    pub fn meet(&mut self, view: &Arc<View>) -> bool {
        if Arc::ptr_eq(&self.view, view) {
            return true;
        }
        let now = self.now();
        let order = order_of(view, self.page);
        if order.is_empty() {
            return false;
        }
        self.view = Arc::clone(view);
        self.past.retain(|own| order.contains(own));
        let place = |own: Id| order.iter().position(|other| *other == own);
        if let Some(at) = place(now) {
            self.at = at;
        } else {
            let before = self.past.pop().and_then(place);
            self.at = before.unwrap_or(self.at).min(order.len() - 1);
            self.down = 0.0;
        }
        self.order = order;
        self.down = self.down.min(self.most_down());
        true
    }

    /// Says how big the window is, in points.
    pub fn resize(&mut self, size: (f64, f64)) {
        self.size = size;
        self.down = self.down.min(self.most_down());
    }

    /// Shows one of the screens.
    fn go(&mut self, at: usize) {
        if at != self.at {
            self.past.push(self.now());
            self.at = at;
            self.down = 0.0;
        }
    }

    /// Goes so many screens on, or back when that is less than nothing. After
    /// the last one there is nothing more.
    pub fn step(&mut self, by: isize) {
        let to = self.at.saturating_add_signed(by);
        self.go(to.min(self.order.len() - 1));
    }

    /// Goes to the first screen.
    pub fn go_to_first(&mut self) {
        self.go(0);
    }

    /// Goes to the last screen.
    pub fn go_to_last(&mut self) {
        self.go(self.order.len() - 1);
    }

    /// Goes back to where one came from.
    pub fn back(&mut self) {
        let before = self.past.pop();
        let at = before.and_then(|own| self.order.iter().position(|other| *other == own));
        if let Some(at) = at {
            self.at = at;
            self.down = 0.0;
        }
    }

    /// Goes on reading: further down the screen, and to the next one at its
    /// end. With `by` less than nothing it goes the other way.
    pub fn read_on(&mut self, by: f64) {
        let most = self.most_down();
        let is_at_end = if by < 0.0 {
            self.down <= 0.0
        } else {
            self.down >= most
        };
        if is_at_end {
            self.step(if by < 0.0 { -1 } else { 1 });
        } else {
            let seen = self.size.1 / self.camera().zoom;
            self.down = (self.down + by * seen * (1.0 - KEPT)).clamp(0.0, most);
        }
    }

    /// Moves a long screen, by points of the window.
    pub fn scroll(&mut self, by: f64) {
        let zoom = self.camera().zoom;
        self.down = (self.down + by / zoom).clamp(0.0, self.most_down());
    }

    /// The box of the screen that is shown.
    fn area(&self) -> Rect {
        let top = self.view.top(self.now());
        top.map_or_else(Rect::default, |own| own.node.bounds())
    }

    /// How close one is, so that as much of a screen can be seen as one sees
    /// of it on what it is made for.
    fn zoom(&self) -> f64 {
        let area = self.area();
        let is_phone = area.w <= PHONE;
        let most = area.w * if is_phone { PHONE_HEIGHT } else { HEIGHT };
        let high = match (area.h > most, is_phone) {
            (false, _) => area.h,
            (true, true) => area.w * USUAL_PHONE,
            // As wide as the window, however long it is.
            (true, false) => 0.0,
        };
        let shown = Rect { h: high, ..area };
        Camera::on(&shown, self.size, 0.0, Camera::MOST).zoom
    }

    /// How far down one can go.
    fn most_down(&self) -> f64 {
        (self.area().h - self.size.1 / self.zoom()).max(0.0)
    }

    /// From where the screen is looked at.
    #[must_use]
    pub fn camera(&self) -> Camera {
        let (area, zoom) = (self.area(), self.zoom());
        let room = self.size.1 / zoom - area.h;
        Camera {
            x: area.center().0 - self.size.0 / 2.0 / zoom,
            y: area.y - (room / 2.0).max(0.0) + self.down,
            zoom,
        }
    }

    /// What is on the canvas: the screen, and nothing else of the page.
    #[must_use]
    pub fn tops(&self) -> Vec<Arc<Laid>> {
        self.view.top(self.now()).into_iter().collect()
    }

    /// The colour around the screen.
    #[must_use]
    pub const fn ground(&self) -> Color {
        GROUND
    }

    /// Covers what sticks out of the screen. The canvas counts in points.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a window has fewer points than an f32 can count"
    )]
    pub fn draw(&self, canvas: &Canvas) {
        let own = self.camera().on_canvas(&self.area());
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

/// The screens of a page, in the order one reads them. Components that lie
/// beside them are there to be used, and not to be shown.
fn order_of(view: &View, page: Id) -> Vec<Id> {
    let is_part = |id: &Id| {
        let layer = view.doc().layer(*id);
        layer.is_some_and(|own| own.is_component() || own.has_variants())
    };
    let all = screens(view, page).into_iter().map(|path| path.first());
    all.filter(|id| !is_part(id)).collect()
}

#[cfg(test)]
#[path = "play_tests.rs"]
mod tests;
