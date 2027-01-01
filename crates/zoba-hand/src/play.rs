//
//  Zoba
//  play.rs
//
//  Created by Ngonidzashe Mangudya on 31/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Playing a page: one screen at a time, as large as the window, with nothing
//! around it. Clicks lead where the design says they do.
//!
//! A [`Play`] knows which screen is shown, what lies over it, how one came to
//! it, how far down it one is, and which switches somebody has turned. It
//! changes nothing about the design, and others may go on changing that
//! meanwhile.

mod cast;

use std::{sync::Arc, time::Duration};

use serde_json::json;
use zoba_doc::{Draft, Rect};
use zoba_file::{Color, Go, Id, JsonMap, Motion, Path, Theme};
use zoba_view::{Camera, View};

pub use self::cast::Cast;
use self::cast::Halves;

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

/// How long a screen takes to come.
const IN: Duration = Duration::from_millis(300);

/// How long it takes to go again. Nobody wants to wait for that.
const OUT: Duration = Duration::from_millis(200);

/// How long one sees what can be clicked, after a click on nothing.
const HINT: Duration = Duration::from_millis(900);

/// Where in a page's screens one is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    /// Which one is shown, counted from 1. It is 0 for one that isn't among
    /// them, such as a use of a component that a click led to.
    pub at: usize,
    /// How many there are.
    pub of: usize,
}

/// What a click did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clicked {
    /// Something else is shown now.
    Went,
    /// There was nothing to click. What there is can be seen for a moment.
    Missed,
}

/// A screen, and how far down it one is, in the design's own units.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shown {
    screen: Id,
    down: f64,
}

impl Shown {
    const fn new(screen: Id) -> Self {
        Self { screen, down: 0.0 }
    }
}

/// What is shown: a screen, and those that lie over it, the topmost last.
#[derive(Clone, Debug, PartialEq)]
struct Spot {
    base: Shown,
    over: Vec<(Shown, Motion)>,
    /// How it came, and so how it goes again.
    came: Motion,
}

impl Spot {
    const fn new(screen: Id) -> Self {
        Self {
            base: Shown::new(screen),
            over: Vec::new(),
            came: Motion::None,
        }
    }

    /// The one that is on top.
    fn top(&self) -> Shown {
        self.over.last().map_or(self.base, |(shown, _)| *shown)
    }

    fn top_mut(&mut self) -> &mut Shown {
        match self.over.last_mut() {
            Some((shown, _)) => shown,
            None => &mut self.base,
        }
    }

    fn screens(&self) -> impl Iterator<Item = Id> {
        std::iter::once(self.base.screen).chain(self.over.iter().map(|(shown, _)| shown.screen))
    }
}

/// A screen on its way in, or out again.
#[derive(Clone, Debug)]
struct Moving {
    motion: Motion,
    /// What was shown before.
    was: Spot,
    /// Whether what was shown goes, and uncovers what is there now.
    is_back: bool,
    passed: Duration,
}

impl Moving {
    const fn whole(&self) -> Duration {
        if self.is_back { OUT } else { IN }
    }

    /// How far it is, from 0 to 1. It is fast at first, and then slows down.
    fn share(&self) -> f64 {
        let share = self.passed.as_secs_f64() / self.whole().as_secs_f64();
        1.0 - (1.0 - share.min(1.0)).powi(3)
    }
}

/// A page that is being played.
#[derive(Debug)]
pub struct Play {
    /// The design as it is.
    real: Arc<View>,
    /// The design with the switches that somebody has turned.
    view: Arc<View>,
    /// Those switches: uses of components, and the variants they show.
    turned: Vec<(Path, Theme)>,
    page: Id,
    /// The screens, in the order one reads them.
    order: Vec<Id>,
    /// Whether anything in them can be clicked.
    has_links: bool,
    now: Spot,
    /// What one came from, the latest last.
    past: Vec<Spot>,
    moving: Option<Moving>,
    /// Whether nothing is to move.
    is_calm: bool,
    /// How long one still sees what can be clicked.
    hint: Duration,
    /// How big the window is, in points.
    size: (f64, f64),
    /// Screens whose bars are drawn apart from them.
    halves: Halves,
}

impl Play {
    /// Plays a page from the screen on that a layer is or is in, or from the
    /// first. There is nothing to play on a page without screens.
    #[must_use]
    pub fn new(view: &Arc<View>, page: Id, from: Option<Id>) -> Option<Self> {
        let order = view.screens(page);
        let from = from.and_then(|from| view.doc().top_of(from));
        let from = from.filter(|from| order.contains(from));
        let now = Spot::new(from.or_else(|| order.first().copied())?);
        let mut play = Self {
            real: Arc::clone(view),
            view: Arc::clone(view),
            turned: Vec::new(),
            page,
            order,
            has_links: false,
            now,
            past: Vec::new(),
            moving: None,
            is_calm: false,
            hint: Duration::ZERO,
            size: (0.0, 0.0),
            halves: Halves::default(),
        };
        play.look_around();
        Some(play)
    }

    /// Says whether nothing is to move, which some people need.
    pub const fn calm(&mut self, is_calm: bool) {
        self.is_calm = is_calm;
    }

    /// The screen that is shown. Others may lie over it.
    #[must_use]
    pub const fn now(&self) -> Id {
        self.now.base.screen
    }

    /// What the topmost screen is called.
    #[must_use]
    pub fn name(&self) -> String {
        let layer = self.view.doc().layer(self.now.top().screen);
        layer.map_or_else(String::new, |layer| layer.name().to_owned())
    }

    /// Which one that is.
    #[must_use]
    pub fn place(&self) -> Place {
        let at = self.order.iter().position(|own| *own == self.now());
        Place {
            at: at.map_or(0, |at| at + 1),
            of: self.order.len(),
        }
    }

    /// Finds out what there is to show around the screen that is shown.
    fn look_around(&mut self) {
        if let Some(page) = self.view.doc().page_of(self.now()) {
            self.page = page;
        }
        self.order = self.view.screens(self.page);
        let mut screens = self.order.clone();
        screens.extend(self.now.screens());
        let laid = self.view.tops(&screens);
        self.has_links = laid.iter().any(|laid| !laid.links().is_empty());
    }

    /// Takes in a new version of the design. When the screen that is shown has
    /// gone, one is back where one came from, or else at the one that has
    /// taken its place. Says whether there is anything left to play.
    #[must_use]
    pub fn meet(&mut self, view: &Arc<View>) -> bool {
        if Arc::ptr_eq(&self.real, view) {
            return true;
        }
        let at = self.place().at.max(1) - 1;
        self.real = Arc::clone(view);
        self.turn_all();
        let view = Arc::clone(&self.view);
        self.moving = None;
        self.past
            .retain(|spot| spot.screens().all(|own| view.can_show(own)));
        self.now.over.retain(|(own, _)| view.can_show(own.screen));
        if !view.can_show(self.now()) {
            let order = view.screens(self.page);
            let place = order.get(at).or_else(|| order.last());
            let Some(spot) = self.past.pop().or_else(|| place.map(|own| Spot::new(*own))) else {
                return false;
            };
            self.now = spot;
        }
        self.look_around();
        self.settle();
        true
    }

    /// Shows the design with every switch the way somebody left it.
    fn turn_all(&mut self) {
        if self.turned.is_empty() {
            self.view = Arc::clone(&self.real);
            return;
        }
        let mut draft = Draft::new(self.real.doc());
        self.turned.retain(|(path, theme)| {
            let variant = json!({"variant": theme.0.iter().map(|(axis, value)| (axis.to_string(), json!(**value))).collect::<JsonMap>()});
            let keys = variant.as_object().cloned().unwrap_or_default();
            draft.update(path, &keys).is_ok()
        });
        self.view = self.view.branch().of(&draft.finish().0);
    }

    /// Says how big the window is, in points.
    pub fn resize(&mut self, size: (f64, f64)) {
        self.size = size;
        self.settle();
    }

    /// Nobody is further down a screen than it goes.
    fn settle(&mut self) {
        self.now.base.down = self.now.base.down.min(self.most_down(self.now.base.screen));
        for at in 0..self.now.over.len() {
            let most = self.most_down(self.now.over[at].0.screen);
            let shown = &mut self.now.over[at].0;
            shown.down = shown.down.min(most);
        }
    }

    /// Shows something else, and says how that comes.
    fn show(&mut self, spot: Spot, motion: Motion, is_back: bool) {
        let was = std::mem::replace(&mut self.now, spot);
        self.hint = Duration::ZERO;
        self.moving =
            (motion != Motion::None && !self.is_calm && was != self.now).then_some(Moving {
                motion,
                was,
                is_back,
                passed: Duration::ZERO,
            });
        self.look_around();
        self.settle();
    }

    /// Goes on to something else, and remembers what was there.
    fn go(&mut self, mut spot: Spot, motion: Motion) {
        spot.came = motion;
        let is_elsewhere = spot.screens().ne(self.now.screens());
        if is_elsewhere {
            self.past.push(self.now.clone());
            self.show(spot, motion, false);
        }
    }

    /// Goes so many screens on, or back when that is less than nothing. After
    /// the last one there is nothing more.
    pub fn step(&mut self, by: isize) {
        self.step_by(by, Motion::None);
    }

    fn step_by(&mut self, by: isize, motion: Motion) {
        let at = self.order.iter().position(|own| *own == self.now());
        let to = at.map_or(0, |at| at.saturating_add_signed(by));
        let to = to.min(self.order.len().saturating_sub(1));
        if let Some(screen) = self.order.get(to).copied()
            && at != Some(to)
        {
            self.go(Spot::new(screen), motion);
        }
    }

    /// Goes to the first screen.
    pub fn go_to_first(&mut self) {
        if let Some(screen) = self.order.first().copied() {
            self.go(Spot::new(screen), Motion::None);
        }
    }

    /// Goes to the last screen.
    pub fn go_to_last(&mut self) {
        if let Some(screen) = self.order.last().copied() {
            self.go(Spot::new(screen), Motion::None);
        }
    }

    /// Goes back to where one came from.
    pub fn back(&mut self) {
        if let Some(before) = self.past.pop() {
            // What came up goes down again.
            self.show(before, self.now.came, true);
        }
    }

    /// Takes away the screen that lies over the others.
    fn close(&mut self) {
        let mut under = self.now.clone();
        let Some((_, motion)) = under.over.pop() else {
            return;
        };
        if self
            .past
            .last()
            .is_some_and(|last| last.screens().eq(under.screens()))
        {
            self.past.pop();
        }
        self.show(under, motion, true);
    }

    /// Goes on reading: further down the screen, and to the next one at its
    /// end. With `by` less than nothing it goes the other way.
    pub fn read_on(&mut self, by: f64) {
        let shown = self.now.top();
        let most = self.most_down(shown.screen);
        let is_at_end = if by < 0.0 {
            shown.down <= 0.0
        } else {
            shown.down >= most
        };
        if is_at_end {
            self.step(if by < 0.0 { -1 } else { 1 });
        } else {
            let seen = self.size.1 / self.zoom();
            self.now.top_mut().down = (shown.down + by * seen * (1.0 - KEPT)).clamp(0.0, most);
        }
    }

    /// Moves a long screen, by points of the window.
    pub fn scroll(&mut self, by: f64) {
        let most = self.most_down(self.now.top().screen);
        let by = by / self.zoom();
        let shown = self.now.top_mut();
        shown.down = (shown.down + by).clamp(0.0, most);
    }

    /// Lets time pass. Says whether anything moves, and has to be drawn again.
    pub fn pass(&mut self, time: Duration) -> bool {
        let was_moving = self.is_moving();
        self.hint = self.hint.saturating_sub(time);
        if let Some(moving) = &mut self.moving {
            moving.passed += time;
            if moving.passed >= moving.whole() {
                self.moving = None;
            }
        }
        was_moving
    }

    /// Whether something changes by itself.
    #[must_use]
    pub const fn is_moving(&self) -> bool {
        self.moving.is_some() || !self.hint.is_zero()
    }

    /// Whether a click at a point of the window leads anywhere, apart from
    /// closing what is on top.
    #[must_use]
    pub fn can_click(&self, at: (f64, f64)) -> bool {
        matches!(self.target(at), Target::Link { .. })
    }

    /// Clicks somewhere in the window.
    pub fn click(&mut self, at: (f64, f64)) -> Clicked {
        self.moving = None;
        match self.target(at) {
            Target::Outside => self.close(),
            Target::Link { path, go } => self.follow(&path, &go),
            Target::Nothing if !self.has_links => self.step(1),
            Target::Nothing => {
                self.hint = HINT;
                return Clicked::Missed;
            }
        }
        Clicked::Went
    }

    /// Does what a layer says a click on it does.
    fn follow(&mut self, path: &Path, go: &Go) {
        match go {
            Go::Back => self.back(),
            Go::Next { motion } => self.step_by(1, *motion),
            Go::To {
                screen,
                is_over: true,
                motion,
            } => {
                let mut spot = self.now.clone();
                spot.over.push((Shown::new(*screen), *motion));
                self.go(spot, *motion);
            }
            Go::To { screen, motion, .. } => self.go(Spot::new(*screen), *motion),
            Go::Show(theme) => self.turn(path, theme),
        }
    }

    /// Shows another variant of the use that was clicked or is around that. A
    /// use that leads to what it shows already turns back, like a switch.
    fn turn(&mut self, path: &Path, theme: &Theme) {
        let laid = self.view.holder(path);
        let Some(user) = laid.and_then(|laid| laid.use_around(path)) else {
            return;
        };
        let at = self.turned.iter().position(|(own, _)| *own == user);
        let is_so = at.is_some_and(|at| theme.holds_in(&self.turned[at].1));
        match at {
            Some(at) if is_so && *path == user => drop(self.turned.remove(at)),
            Some(at) => self.turned[at].1 = self.turned[at].1.with(theme),
            None => self.turned.push((user, theme.clone())),
        }
        self.turn_all();
        self.look_around();
        self.settle();
    }
}

/// What is at a point of the window.
enum Target {
    /// Something that leads somewhere.
    Link {
        path: Path,
        go: Arc<Go>,
    },
    /// What is under the topmost screen.
    Outside,
    Nothing,
}

/// The size of things, which the camera and clicks go by.
impl Play {
    /// The box of a screen on its page.
    fn area(&self, screen: Id) -> Rect {
        let top = self.view.top(screen);
        top.map_or_else(Rect::default, |own| own.node.bounds())
    }

    /// How close one is, so that as much of a screen can be seen as one sees
    /// of it on what it is made for.
    fn zoom(&self) -> f64 {
        let area = self.area(self.now());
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

    /// How much of a screen that is shown there is room for, down.
    fn height(&self) -> f64 {
        self.area(self.now()).h.min(self.size.1 / self.zoom())
    }

    /// How far down a screen one can go.
    fn most_down(&self, screen: Id) -> f64 {
        (self.area(screen).h - self.height()).max(0.0)
    }

    /// From where the screen is looked at.
    #[must_use]
    pub fn camera(&self) -> Camera {
        let (area, zoom) = (self.area(self.now()), self.zoom());
        let room = self.size.1 / zoom - area.h;
        Camera {
            x: area.center().0 - self.size.0 / 2.0 / zoom,
            y: area.y - (room / 2.0).max(0.0) + self.now.base.down,
            zoom,
        }
    }

    /// The colour around the screen.
    #[must_use]
    pub const fn ground(&self) -> Color {
        GROUND
    }
}

#[cfg(test)]
#[path = "play_tests.rs"]
mod tests;
