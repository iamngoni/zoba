//
//  Zoba
//  sizing.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Layers whose size changes with the pointer.
//!
//! The side or corner somebody has hold of moves, and the one across from it
//! stays. ⌥ keeps the middle where it is instead, ⇧ keeps the shape, and ⌃
//! keeps sides from catching on anything.

use zoba_doc::{Draft, EditError, Rect, Shape, Sizing as Size};
use zoba_file::Path;
use zoba_view::{Affine, share};

use super::{
    moving::{CATCH, around},
    part::Part,
};
use crate::{
    event::Keys,
    frame::{Frame, Grip},
    hand::{Base, Hand},
    pick,
    snap::{Caught, Spots, snap},
};

pub(crate) struct Sizing {
    base: Base,
    frame: Frame,
    pub grip: Grip,
    parts: Vec<Part>,
    /// How far the pointer was from what it holds, in the box's own space.
    off: (f64, f64),
    /// Whether it keeps its shape, whichever keys are held.
    is_rigid: bool,
}

/// How the width and the height depend on each other.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shares {
    /// They don't.
    Loose,
    /// They stay in proportion, and the one that grows more says how big.
    Both,
    /// They stay in proportion to the width.
    Across,
    /// They stay in proportion to the height.
    Down,
}

impl Sizing {
    pub fn new(hand: &Hand, frame: Frame, grip: Grip, at: (f64, f64)) -> Self {
        let base = hand.base();
        let picked = pick::outermost(&base.view, &hand.picked);
        let parts = Part::all(&base.view, hand.page, &picked);
        let at = hand.camera.page(at);
        let (x, y) = frame.way.back().unwrap_or_default().apply(at.0, at.1);
        let spot = grip.of(frame.w, frame.h);
        let is_icon = |part: &Part| matches!(part.node().shape, Shape::Icon(_));
        Self {
            is_rigid: parts.iter().all(is_icon),
            parts,
            off: (x - spot.0, y - spot.1),
            base,
            frame,
            grip,
        }
    }

    pub fn moved(&self, hand: &mut Hand, to: (f64, f64)) {
        let keys = hand.keys;
        let at = hand.camera.page(to);
        let back = self.frame.way.back().unwrap_or_default();
        let (x, y) = back.apply(at.0, at.1);
        let to = (x - self.off.0, y - self.off.1);
        let shares = if keys.shift || self.is_rigid {
            Shares::Both
        } else {
            Shares::Loose
        };
        let is_whole = !keys.control;
        let mut now = self.stretched(to, keys.alt, shares, (is_whole, is_whole));
        if is_whole && self.frame.way.is_upright() {
            now = self.caught(hand, to, keys.alt, shares, now);
        }
        // What doesn't fit is told by the size staying the same.
        let placed: Vec<Path> = self.parts.iter().map(|part| part.path.clone()).collect();
        let _ = hand.attempt_with(&self.base, &placed, |draft, _| {
            self.change(draft, &now, keys)
        });
    }

    /// The box in its own space when what somebody holds of it is at `to`.
    /// `whole` says of which sizes only whole numbers will do.
    fn stretched(
        &self,
        to: (f64, f64),
        from_middle: bool,
        shares: Shares,
        whole: (bool, bool),
    ) -> Rect {
        let Frame { w, h, .. } = self.frame;
        let spot = self.grip.of(w, h);
        let times = if from_middle { 2.0 } else { 1.0 };
        let mut now_w = w + (to.0 - spot.0) * f64::from(self.grip.across) * times;
        let mut now_h = h + (to.1 - spot.1) * f64::from(self.grip.down) * times;
        if shares != Shares::Loose && w > 0.0 && h > 0.0 {
            let (across, down) = (now_w / w, now_h / h);
            let by = match (self.grip.across, self.grip.down, shares) {
                (0, ..) | (_, _, Shares::Down) => down,
                (_, 0, _) | (_, _, Shares::Across) => across,
                _ => across.max(down),
            };
            (now_w, now_h) = (w * by, h * by);
        }
        let sized = |now: f64, was: f64, is_whole: bool| {
            if (now - was).abs() < 1e-9 {
                return was;
            }
            let now = if is_whole { now.round() } else { now };
            // A line has no height, but nothing else vanishes.
            now.max(1.0_f64.min(was.max(0.01)))
        };
        let now_w = sized(now_w, w, whole.0);
        let now_h = sized(now_h, h, whole.1);
        let start = |grip: i8, was: f64, now: f64| match grip {
            _ if from_middle => (was - now) / 2.0,
            1 => 0.0,
            -1 => was - now,
            _ => (was - now) / 2.0,
        };
        Rect::new(
            start(self.grip.across, w, now_w),
            start(self.grip.down, h, now_h),
            now_w,
            now_h,
        )
    }

    /// The box once its sides have caught on what is around it.
    fn caught(
        &self,
        hand: &mut Hand,
        to: (f64, f64),
        from_middle: bool,
        shares: Shares,
        now: Rect,
    ) -> Rect {
        let first = &self.parts[0];
        let is_together = self.parts.iter().all(|part| part.parent == first.parent);
        let into = is_together.then_some(&first.parent);
        let is_own = |path: &zoba_file::Path| self.parts.iter().any(|part| part.path == *path);
        let around = around(hand, &self.base.view, into, is_own);
        let near = CATCH / hand.camera.zoom;
        let bounds = self.frame.way.around(&now);
        // Where the sides are that move, on the page.
        let side = Grip::of(self.grip, now.w, now.h);
        let side = self.frame.way.apply(now.x + side.0, now.y + side.1);
        let mut by = (None, None);
        if self.grip.across != 0 {
            let edge = Rect::new(side.0, bounds.y, 0.0, bounds.h);
            let spots = Spots {
                across: &[0.0],
                down: &[],
            };
            let snapped = snap(&edge, &spots, &around, near);
            by.0 = snapped.is_caught.0.then_some(snapped.by.0);
        }
        if self.grip.down != 0 {
            let edge = Rect::new(bounds.x, side.1, bounds.w, 0.0);
            let spots = Spots {
                across: &[],
                down: &[0.0],
            };
            let snapped = snap(&edge, &spots, &around, near);
            by.1 = snapped.is_caught.1.then_some(snapped.by.1);
        }
        let mut shares = shares;
        if shares != Shares::Loose
            && let (across, down) = by
            && (across.is_some() || down.is_some())
        {
            // Only one of them can say how big it is.
            let is_across = across.map_or(f64::MAX, f64::abs) <= down.map_or(f64::MAX, f64::abs);
            shares = if is_across {
                by.1 = None;
                Shares::Across
            } else {
                by.0 = None;
                Shares::Down
            };
        }
        if by == (None, None) {
            return now;
        }
        let back = self.frame.way.back().unwrap_or_default();
        let place = back.apply(side.0 + by.0.unwrap_or(0.0), side.1 + by.1.unwrap_or(0.0));
        let to = (
            if by.0.is_some() { place.0 } else { to.0 },
            if by.1.is_some() { place.1 } else { to.1 },
        );
        let now = self.stretched(to, from_middle, shares, (by.0.is_none(), by.1.is_none()));
        hand.shows.caught = self.lines(&now, &around, by);
        now
    }

    /// The lines that show what the sides have caught on.
    fn lines(
        &self,
        now: &Rect,
        around: &crate::snap::Around,
        by: (Option<f64>, Option<f64>),
    ) -> Vec<Caught> {
        let bounds = self.frame.way.around(now);
        let at = |grip: i8| -> &'static [f64] {
            match grip {
                1 => &[1.0],
                -1 => &[0.0],
                _ => &[],
            }
        };
        let is_mirrored = self.frame.way.apply(1.0, 0.0).0 < self.frame.way.apply(0.0, 0.0).0;
        let is_upended = self.frame.way.apply(0.0, 1.0).1 < self.frame.way.apply(0.0, 0.0).1;
        let across = if is_mirrored { -1 } else { 1 } * self.grip.across;
        let down = if is_upended { -1 } else { 1 } * self.grip.down;
        let spots = Spots {
            across: at(if by.0.is_some() { across } else { 0 }),
            down: at(if by.1.is_some() { down } else { 0 }),
        };
        snap(&bounds, &spots, around, 0.01).marks
    }

    fn change(&self, draft: &mut Draft, now: &Rect, keys: Keys) -> Result<(), EditError> {
        let is_rigid = keys.shift || self.is_rigid;
        let resizes = (
            self.grip.across != 0 || is_rigid,
            self.grip.down != 0 || is_rigid,
        );
        if let [only] = &self.parts[..] {
            let (x, y) = now.center();
            let (x, y) = Affine::of(only.node()).apply(x, y);
            let to = Rect::new(x - now.w / 2.0, y - now.h / 2.0, now.w, now.h);
            return only.put(draft, &to, resizes);
        }
        let by = (share(now.w, self.frame.w), share(now.h, self.frame.h));
        let back = self.frame.way.back().unwrap_or_default();
        for part in &self.parts {
            let node = part.node();
            let (x, y) = node.rect.center();
            let (x, y) = part.outside.apply(x, y);
            let (x, y) = back.apply(x, y);
            let (x, y) = self.frame.way.apply(now.x + x * by.0, now.y + y * by.1);
            let (x, y) = part.outside.back().unwrap_or_default().apply(x, y);
            // One that lies on its side gets higher where the box gets wider.
            let is_on_its_side = part.placed().way.angle().to_radians().sin().abs() > 0.707;
            let own = if is_on_its_side { (by.1, by.0) } else { by };
            // Words that are as wide as they are stay that way.
            let is_text = matches!(node.shape, Shape::Text(_));
            let resizes = (
                (own.0 - 1.0).abs() > 1e-9 && !(is_text && node.w == Size::Hug),
                (own.1 - 1.0).abs() > 1e-9 && !(is_text && node.h == Size::Hug),
            );
            let w = if resizes.0 {
                node.rect.w * own.0
            } else {
                node.rect.w
            };
            let h = if resizes.1 {
                node.rect.h * own.1
            } else {
                node.rect.h
            };
            let to = Rect::new(x - w / 2.0, y - h / 2.0, w, h);
            part.put(draft, &to, resizes)?;
        }
        Ok(())
    }

    pub fn end(self, hand: &mut Hand) {
        let paths: Vec<_> = self.parts.into_iter().map(|part| part.path).collect();
        let what = format!("Resized {}", hand.called(&paths));
        hand.keep(what, None);
    }
}
