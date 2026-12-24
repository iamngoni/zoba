//
//  Zoba
//  show.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What a hand shows over the design: titles, outlines, handles, distances,
//! and where agents are at work.

use std::sync::Arc;

use skia_safe::{BlurStyle, Canvas, MaskFilter, RRect};
use zoba_doc::{Node, Rect, Shape};
use zoba_draw::{Look, SetText};
use zoba_file::{Color, Id, Kind, Path};
use zoba_view::{Affine, View};

use crate::{
    drag::Drag,
    easel::{Easel, Hang, Pen, boxed, fill, label, number, px},
    frame::{Frame, Grip},
    hand::Hand,
    pick,
    snap::Caught,
    tool::Tool,
};

/// From how close single units can be told apart.
const UNITS: f64 = 8.0;
/// How far a title is above its screen, in points.
const ABOVE: f64 = 5.0;
/// How narrow a screen can be on the canvas and still have a title.
const NARROW: f64 = 28.0;
/// How big the mark of a comment is.
const PIN: f64 = 26.0;
/// How wide rulers are.
pub(crate) const RULER: f64 = 20.0;

/// The colours of what is shown over a design.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inks {
    /// What is selected or pointed at.
    pub pick: Color,
    /// Components and uses of them.
    pub reuse: Color,
    /// Distances, and what lines up.
    pub near: Color,
    /// Titles of screens.
    pub title: Color,
    /// What handles are filled with, and words on a colour.
    pub paper: Color,
    /// Rulers.
    pub ruler: Color,
    /// What is on rulers.
    pub scale: Color,
}

impl Default for Inks {
    fn default() -> Self {
        Self {
            pick: Color::rgb(0x2D, 0x6B, 0xFF),
            reuse: Color::rgb(0x8E, 0x44, 0xEC),
            near: Color::rgb(0xF2, 0x3D, 0x5E),
            title: Color::rgb(0x6E, 0x6E, 0x6A),
            paper: Color::WHITE,
            ruler: Color::rgb(0xFB, 0xFB, 0xFA),
            scale: Color::rgb(0x8A, 0x8A, 0x86),
        }
    }
}

/// Somebody else at work, such as an agent.
#[derive(Clone, Debug, PartialEq)]
pub struct Busy {
    /// Who.
    pub name: Arc<str>,
    /// Their colour.
    pub color: Color,
    /// The layers they are at.
    pub on: Vec<Id>,
}

/// What else there is to know before drawing.
#[derive(Clone, Copy, Debug)]
pub struct Showing<'a> {
    /// How many pixels a point of the canvas has.
    pub scale: f64,
    /// The colours.
    pub inks: Inks,
    /// Who else is at work.
    pub others: &'a [Busy],
    /// The folder of the design, where pictures it links to are.
    pub folder: Option<&'a std::path::Path>,
    /// Whether the caret can be seen while it blinks.
    pub caret: bool,
}

impl Default for Showing<'_> {
    fn default() -> Self {
        Self {
            scale: 1.0,
            inks: Inks::default(),
            others: &[],
            folder: None,
            caret: true,
        }
    }
}

/// What somebody wants to see besides the design.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "each is a wish of its own")]
pub struct Extras {
    /// Rulers along the top and the left.
    pub rulers: bool,
    /// Guides.
    pub guides: bool,
    /// Lines between units, from close by.
    pub units: bool,
    /// Comments that aren't dealt with.
    pub comments: bool,
}

impl Default for Extras {
    fn default() -> Self {
        Self {
            rulers: false,
            guides: true,
            units: true,
            comments: true,
        }
    }
}

/// The name above a screen.
struct Title {
    path: Path,
    /// Where it is on the canvas.
    at: Rect,
    set: Arc<SetText>,
    is_reuse: bool,
}

/// The mark of a comment.
struct Pin {
    id: Id,
    /// The point it is about, on the canvas.
    at: (f64, f64),
    letter: String,
    color: Color,
}

/// Colours that can be told apart, for people and agents.
const CROWD: [Color; 8] = [
    Color::rgb(0xE8, 0x59, 0x0C),
    Color::rgb(0x0C, 0x8C, 0x6A),
    Color::rgb(0xC2, 0x25, 0x5C),
    Color::rgb(0x1C, 0x7E, 0xD6),
    Color::rgb(0x7A, 0x3F, 0xD9),
    Color::rgb(0x5C, 0x94, 0x0D),
    Color::rgb(0xB0, 0x6A, 0x00),
    Color::rgb(0x0B, 0x72, 0x85),
];

impl Busy {
    /// A colour for somebody, which is always the same for the same name.
    #[must_use]
    pub fn color_of(name: &str) -> Color {
        let sum = name.bytes().fold(7_usize, |sum, letter| {
            sum.wrapping_mul(31).wrapping_add(usize::from(letter))
        });
        CROWD[sum % CROWD.len()]
    }
}

/// Whether a layer directly on a page has its name above it.
fn is_titled(node: &Node) -> bool {
    node.of.is_some() || matches!(node.shape, Shape::Frame | Shape::Web { .. })
}

impl Hand {
    /// What somebody wants to see besides the design.
    #[must_use]
    pub const fn extras(&self) -> Extras {
        self.extras
    }

    /// Shows more or less than before.
    pub const fn show_extras(&mut self, extras: Extras) {
        self.extras = extras;
    }

    fn titles(&mut self) -> Vec<Title> {
        let view = Arc::clone(self.view());
        let camera = self.camera;
        let canvas = Rect::new(-200.0, 0.0, self.size.0 + 400.0, self.size.1 + 40.0);
        let mut titles = Vec::new();
        for laid in view.page(self.page) {
            let node = &laid.node;
            let place = camera.on_canvas(&node.bounds());
            let line = Rect::new(place.x, place.y - 20.0, place.w, 20.0);
            if !is_titled(node) || place.w < NARROW || !line.overlaps(&canvas) {
                continue;
            }
            let id = node.path.last();
            let layer = view.doc().layer(id);
            let name = layer.and_then(|layer| view.doc().title(layer));
            let name = name.map_or_else(
                || layer.map_or("Frame".into(), |layer| capital(layer.kind.name())),
                std::borrow::Cow::into_owned,
            );
            let set = label(&mut self.artist, &name, 500.0, Some(place.w));
            let at = Rect::new(
                place.x,
                place.y - ABOVE - set.size.h,
                set.size.w.min(place.w),
                set.size.h,
            );
            titles.push(Title {
                is_reuse: node.of.is_some() || layer.is_some_and(|layer| layer.is_component()),
                path: node.path.clone(),
                at,
                set,
            });
        }
        titles
    }

    /// The screen whose title is at a point of the canvas.
    pub fn title_at(&mut self, (x, y): (f64, f64)) -> Option<Path> {
        let titles = self.titles();
        let found = titles.into_iter().rev().find(|title| {
            let around = title.at.grown(3.0);
            around.holds(x, y)
        });
        found.map(|title| title.path)
    }

    /// Where the title of a screen is on the canvas, to write in it.
    pub fn title_place(&mut self, path: &Path) -> Option<Rect> {
        let titles = self.titles();
        titles
            .into_iter()
            .find(|title| title.path == *path)
            .map(|title| title.at)
    }

    fn pins(&self) -> Vec<Pin> {
        if !self.extras.comments {
            return Vec::new();
        }
        let view = self.view();
        let doc = view.doc();
        let place = |comment: &zoba_file::Comment| {
            let (x, y) = (comment.x.get(), comment.y.get());
            if comment.on == self.page {
                return Some((x, y));
            }
            if doc.page_of(comment.on) != Some(self.page) {
                return None;
            }
            let own = comment.on.into();
            let laid = view.holder(&own)?;
            Some(laid.find(&own)?.way.apply(x, y))
        };
        let open = doc.comments().filter(|comment| !comment.resolved);
        open.filter_map(|comment| {
            let letter = comment.first.by.chars().next().unwrap_or('?');
            Some(Pin {
                id: comment.id,
                at: self.camera.canvas(place(comment)?),
                letter: letter.to_uppercase().to_string(),
                color: Busy::color_of(&comment.first.by),
            })
        })
        .collect()
    }

    /// The comment whose mark is at a point of the canvas.
    #[must_use]
    pub fn comment_at(&self, (x, y): (f64, f64)) -> Option<Id> {
        let pins = self.pins();
        let found = pins
            .iter()
            .rev()
            .find(|pin| Rect::new(pin.at.0, pin.at.1 - PIN, PIN, PIN).holds(x, y));
        found.map(|pin| pin.id)
    }

    /// Where the mark of a comment is on the canvas.
    #[must_use]
    pub fn comment_place(&self, id: Id) -> Option<Rect> {
        let pins = self.pins();
        let pin = pins.iter().find(|pin| pin.id == id)?;
        Some(Rect::new(pin.at.0, pin.at.1 - PIN, PIN, PIN))
    }

    /// Draws everything there is to see over the design. The canvas counts in
    /// points.
    pub fn draw(&mut self, canvas: &Canvas, showing: &Showing<'_>) {
        let easel = Easel {
            canvas,
            scale: showing.scale,
        };
        let inks = &showing.inks;
        let view = Arc::clone(self.view());
        if self.extras.units {
            self.draw_units(&easel);
        }
        if self.extras.guides {
            self.draw_guides(&easel, inks);
        }
        for title in self.titles() {
            let is_picked = self.picked.contains(&title.path);
            let color = if title.is_reuse {
                inks.reuse
            } else if is_picked || self.hovered.as_ref() == Some(&title.path) {
                inks.pick
            } else {
                inks.title
            };
            easel.words(&title.set, (title.at.x, title.at.y), color);
        }
        for busy in showing.others {
            self.draw_other(&easel, &view, busy, inks);
        }
        let is_moving = matches!(self.drag, Some(Drag::Move(_)));
        let is_idle = self.drag.is_none() && self.tool == Tool::Move;
        let is_measuring = is_idle && self.keys.alt && !self.picked.is_empty();
        if let Some(hovered) = self.hovered.clone()
            && !self.picked.contains(&hovered)
            && self.drag.is_none()
            && !is_measuring
        {
            self.outline(
                &easel,
                &view,
                &hovered,
                Pen::new(ink(&view, &hovered, inks), 2.0),
            );
        }
        if let Some(into) = &self.shows.into {
            let pen = Pen::new(ink(&view, into, inks), 2.0);
            if let Some(corners) = self.corners(&view, into) {
                easel.quad(&corners, pen, None);
            }
        }
        if self.typing.is_some() {
            self.draw_typing(&easel, inks, showing.caret);
        } else if self.points.is_some() {
            self.draw_points(&easel, inks);
        } else {
            self.draw_picked(&easel, &view, inks, is_moving);
        }
        self.draw_ghosts(&easel, showing);
        self.draw_trace(&easel, inks);
        if let Some(line) = self.shows.line {
            let [from, to] = line.map(|at| self.camera.canvas(at));
            easel.stick(from, to, Pen::new(inks.pick, 2.0));
        }
        self.draw_caught(&easel, inks);
        if is_measuring {
            self.draw_distances(&easel, &view, inks);
        }
        if let Some(area) = &self.shows.select {
            let area = self.camera.on_canvas(area);
            easel.area(
                &area,
                Pen::new(inks.pick, 1.0),
                Some(inks.pick.with_alpha(24)),
            );
        }
        self.draw_pins(&easel, inks);
        if let (Some(says), Some(at)) = (&self.shows.says, self.pointer) {
            let set = label(&mut self.artist, says, 500.0, None);
            let at = (at.0 + 14.0, at.1 + 36.0);
            easel.tag(&set, at, Hang::Above, inks.pick, inks.paper);
        }
        if self.extras.rulers {
            self.draw_rulers(&easel, inks);
        }
    }

    /// The corners of a layer on the canvas.
    fn corners(&self, view: &View, path: &Path) -> Option<[(f64, f64); 4]> {
        let laid = view.holder(path)?;
        let corners = laid.find(path)?.corners();
        Some(corners.map(|at| self.camera.canvas(at)))
    }

    /// Draws a line around a layer, the way it is shaped.
    fn outline(&mut self, easel: &Easel<'_>, view: &View, path: &Path, pen: Pen) {
        let Some(laid) = view.holder(path) else {
            return;
        };
        let Some(placed) = laid.find(path) else {
            return;
        };
        let way = self.camera.way().after(&placed.way);
        match &placed.node.shape {
            Shape::Ellipse { .. } | Shape::Polygon { .. } | Shape::Path { .. } => {
                if let Some(own) = self.artist.silhouette(placed.node) {
                    easel.shape(&own.with_transform(&way.matrix()), pen, None);
                    return;
                }
            }
            Shape::Text(words) => {
                // A line under each line of words.
                let size = (placed.node.rect.w, placed.node.rect.h);
                let set = self.artist.set(words, Some(size.0));
                let lines = set.marked(words, size, 0..words.text().len());
                for line in lines.iter().filter(|line| line.w > 0.0) {
                    let y = line.y + line.h * 0.86;
                    easel.line(way.apply(line.x, y), way.apply(line.right(), y), pen);
                }
                return;
            }
            _ => {}
        }
        easel.quad(&way.corners(&placed.own()), pen, None);
    }

    fn draw_picked(&mut self, easel: &Easel<'_>, view: &View, inks: &Inks, is_moving: bool) {
        let picked = self.picked.clone();
        let mut color = inks.pick;
        let mut found = 0;
        for path in &picked {
            let own = ink(view, path, inks);
            let Some(corners) = self.corners(view, path) else {
                continue;
            };
            found += 1;
            color = own;
            easel.quad(&corners, Pen::new(own, 1.0), None);
        }
        if found != 1 {
            color = inks.pick;
        }
        let Some(frame) = self.frame() else { return };
        if is_moving {
            return;
        }
        let camera = self.camera;
        let pen = Pen::new(color, 1.0);
        if found > 1 {
            easel.quad(&frame.corners().map(|at| camera.canvas(at)), pen, None);
        }
        let angle = frame.angle();
        let handles = self.handles();
        let size = (frame.w * camera.zoom).min(frame.h * camera.zoom);
        for grip in Grip::CORNERS {
            // Four handles on something tiny would hide it.
            if size < 9.0 && grip != Grip::new(1, 1) {
                continue;
            }
            easel.knob(camera.canvas(frame.at(grip)), angle, 7.0, pen, inks.paper);
        }
        let is_inside = self.pointer.is_some_and(|at| frame.holds(camera.page(at)));
        let is_rounding = matches!(self.drag, Some(Drag::Round(_)));
        if let Some(radii) = handles.round.filter(|_| {
            (is_inside && self.drag.is_none() || is_rounding) && frame.is_roomy(&camera)
        }) {
            for (grip, radius) in Grip::CORNERS.into_iter().zip(radii) {
                let (x, y) = frame.round_handle(&camera, grip, radius);
                let at = camera.canvas(frame.way.apply(x, y));
                easel.dot(at, 3.5, pen, inks.paper);
            }
        }
        self.draw_size(easel, &frame, color, inks);
    }

    /// How big what is selected is, below it.
    fn draw_size(&mut self, easel: &Easel<'_>, frame: &Frame, color: Color, inks: &Inks) {
        let bounds = self.camera.on_canvas(&frame.bounds());
        let (x, y) = (bounds.center().0, bounds.bottom());
        let text = format!("{} × {}", number(frame.w), number(frame.h));
        let set = label(&mut self.artist, &text, 500.0, None);
        easel.tag(&set, (x, y + 8.0), Hang::Below, color, inks.paper);
    }

    fn draw_ghosts(&mut self, easel: &Easel<'_>, showing: &Showing<'_>) {
        for ghost in std::mem::take(&mut self.shows.ghosts) {
            if let Some(placed) = ghost.laid.find(&ghost.path) {
                let back = Affine::of(placed.node).back().unwrap_or_default();
                let outside = placed.way.after(&back);
                let by = Affine::moved(ghost.by.0, ghost.by.1);
                let way = self.camera.way().after(&by).after(&outside);
                let canvas = easel.canvas;
                canvas.save_layer_alpha_f(None, 0.55);
                canvas.concat(&way.matrix());
                let look = Look {
                    folder: showing.folder,
                    ..Look::default()
                };
                self.artist.draw(canvas, placed.node, &look);
                canvas.restore();
                let corners = way.after(&Affine::of(placed.node)).corners(&placed.own());
                easel.quad(&corners, Pen::new(showing.inks.pick, 1.0), None);
            }
            self.shows.ghosts.push(ghost);
        }
    }

    /// Where the pencil has been.
    fn draw_trace(&self, easel: &Easel<'_>, inks: &Inks) {
        let trace = &self.shows.trace;
        if trace.len() < 2 {
            return;
        }
        let trace: Vec<_> = trace.iter().map(|at| self.camera.canvas(*at)).collect();
        easel.trace(&trace, Pen::new(inks.pick, 2.0));
    }

    fn draw_caught(&mut self, easel: &Easel<'_>, inks: &Inks) {
        let pen = Pen::new(inks.near, 1.0);
        for caught in self.shows.caught.clone() {
            match caught {
                Caught::Line { from, to } => {
                    easel.line(self.camera.canvas(from), self.camera.canvas(to), pen);
                }
                Caught::Gap { from, to } => self.draw_gap(easel, from, to, inks),
            }
        }
    }

    /// A distance between two points of the page, with how far it is.
    fn draw_gap(&mut self, easel: &Easel<'_>, from: (f64, f64), to: (f64, f64), inks: &Inks) {
        let pen = Pen::new(inks.near, 1.0);
        let far = (to.0 - from.0).hypot(to.1 - from.1);
        if far < 0.005 {
            return;
        }
        let (from, to) = (self.camera.canvas(from), self.camera.canvas(to));
        easel.line(from, to, pen);
        let is_level = (from.1 - to.1).abs() < (from.0 - to.0).abs();
        for (x, y) in [from, to] {
            if is_level {
                easel.line((x, y - 3.5), (x, y + 3.5), pen);
            } else {
                easel.line((x - 3.5, y), (x + 3.5, y), pen);
            }
        }
        let set = label(&mut self.artist, &number(far), 500.0, None);
        let middle = (f64::midpoint(from.0, to.0), f64::midpoint(from.1, to.1));
        // Beside the line, so that it can still be seen.
        let (at, hang) = if is_level {
            ((middle.0, middle.1 + 6.0), Hang::Below)
        } else {
            ((middle.0 + 12.0 + set.size.w / 2.0, middle.1), Hang::Middle)
        };
        easel.tag(&set, at, hang, inks.near, inks.paper);
    }

    /// How far what is selected is from what the pointer is over, or from what
    /// it is in.
    fn draw_distances(&mut self, easel: &Easel<'_>, view: &View, inks: &Inks) {
        let Some(own) = self.frame().map(|frame| frame.bounds()) else {
            return;
        };
        let other = self
            .hovered
            .clone()
            .filter(|own| !self.picked.contains(own));
        let other = other.or_else(|| pick::around(view, &self.picked[..1]).pop());
        let Some(other) = other else { return };
        let bounds = view
            .holder(&other)
            .and_then(|laid| laid.find(&other).map(|placed| placed.bounds()));
        let Some(bounds) = bounds else { return };
        let corners = self.camera.on_canvas(&bounds);
        easel.area(&corners, Pen::new(inks.near, 1.0), None);
        for distance in distances(&own, &bounds) {
            if let Some(lead) = distance.lead {
                let [from, to] = lead.map(|at| self.camera.canvas(at));
                easel.line(from, to, Pen::new(inks.near, 1.0).dashed());
            }
            self.draw_gap(easel, distance.from, distance.to, inks);
        }
    }

    fn draw_other(&mut self, easel: &Easel<'_>, view: &View, busy: &Busy, inks: &Inks) {
        for id in &busy.on {
            let path = Path::from(*id);
            let Some(corners) = self.corners(view, &path) else {
                continue;
            };
            easel.quad(&corners, Pen::new(busy.color, 2.0), None);
            let right = corners.iter().map(|at| at.0).fold(f64::MIN, f64::max);
            let top = corners.iter().map(|at| at.1).fold(f64::MAX, f64::min);
            let set = label(&mut self.artist, &busy.name, 600.0, None);
            let left = right - set.size.w - 9.0;
            easel.tag(&set, (left, top - 3.0), Hang::Above, busy.color, inks.paper);
        }
    }

    fn draw_pins(&mut self, easel: &Easel<'_>, inks: &Inks) {
        for pin in self.pins() {
            let own = Rect::new(pin.at.0, pin.at.1 - PIN, PIN, PIN);
            let round = px(PIN / 2.0);
            // Its sharp corner is at the point it is about.
            let corners = [round, round, round, 2.0].map(|r| (r, r).into());
            let shape = RRect::new_rect_radii(boxed(&own), &corners);
            let mut shade = fill(Color::BLACK.with_alpha(60));
            shade.set_mask_filter(MaskFilter::blur(BlurStyle::Normal, 2.0, None));
            easel
                .canvas
                .draw_rrect(shape.with_offset((0.0, 1.0)), &shade);
            easel.canvas.draw_rrect(shape, &fill(inks.paper));
            let inner = RRect::new_rect_radii(
                boxed(&own.grown(-2.5)),
                &corners.map(|corner| corner * 0.85),
            );
            easel.canvas.draw_rrect(inner, &fill(pin.color));
            let set = label(&mut self.artist, &pin.letter, 700.0, None);
            let (x, y) = own.center();
            let at = (x - set.size.w / 2.0, y - set.size.h / 2.0);
            easel.words(&set, at, inks.paper);
        }
    }

    /// Lines between single units, when one is close enough to tell them
    /// apart.
    fn draw_units(&self, easel: &Easel<'_>) {
        if self.camera.zoom < UNITS {
            return;
        }
        let seen = self.camera.seen(self.size);
        let mut paint = fill(Color::rgb(0x80, 0x80, 0x80).with_alpha(56));
        paint
            .set_stroke_width(px(1.0 / easel.scale))
            .set_anti_alias(false);
        let (w, h) = (px(self.size.0), px(self.size.1));
        let mut x = seen.x.ceil();
        while x <= seen.right() {
            let at = px(self.camera.canvas((x, 0.0)).0);
            easel.canvas.draw_line((at, 0.0), (at, h), &paint);
            x += 1.0;
        }
        let mut y = seen.y.ceil();
        while y <= seen.bottom() {
            let at = px(self.camera.canvas((0.0, y)).1);
            easel.canvas.draw_line((0.0, at), (w, at), &paint);
            y += 1.0;
        }
    }

    fn draw_guides(&self, easel: &Easel<'_>, inks: &Inks) {
        let Some(page) = self.view().doc().page(self.page) else {
            return;
        };
        let pen = Pen::new(inks.near.with_alpha(170), 1.0);
        for x in &page.guides.x {
            let at = self.camera.canvas((x.get(), 0.0)).0;
            easel.line((at, 0.0), (at, self.size.1), pen);
        }
        for y in &page.guides.y {
            let at = self.camera.canvas((0.0, y.get())).1;
            easel.line((0.0, at), (self.size.0, at), pen);
        }
    }

    fn draw_rulers(&mut self, easel: &Easel<'_>, inks: &Inks) {
        let (w, h) = self.size;
        let seen = self.camera.seen(self.size);
        let step = ruler_step(self.camera.zoom);
        let picked = self
            .frame()
            .map(|frame| self.camera.on_canvas(&frame.bounds()));
        let canvas = easel.canvas;
        let paper = fill(inks.ruler);
        canvas.draw_rect(boxed(&Rect::new(0.0, 0.0, w, RULER)), &paper);
        canvas.draw_rect(boxed(&Rect::new(0.0, 0.0, RULER, h)), &paper);
        if let Some(picked) = picked {
            let shade = fill(inks.pick.with_alpha(40));
            let across = Rect::new(picked.x, 0.0, picked.w, RULER);
            let down = Rect::new(0.0, picked.y, RULER, picked.h);
            canvas.draw_rect(boxed(&across), &shade);
            canvas.draw_rect(boxed(&down), &shade);
        }
        let pen = Pen::new(inks.scale.with_alpha(130), 1.0);
        let mut x = (seen.x / step).floor() * step;
        while x <= seen.right() {
            let at = self.camera.canvas((x, 0.0)).0;
            easel.line((at, RULER - 6.0), (at, RULER), pen);
            let set = label(&mut self.artist, &number(x), 400.0, None);
            easel.words(&set, (at + 3.0, 2.0), inks.scale);
            x += step;
        }
        let mut y = (seen.y / step).floor() * step;
        while y <= seen.bottom() {
            let at = self.camera.canvas((0.0, y)).1;
            easel.line((RULER - 6.0, at), (RULER, at), pen);
            let set = label(&mut self.artist, &number(y), 400.0, None);
            // Numbers on the left are read from below.
            canvas.save();
            canvas.translate((2.0, px(at - 3.0)));
            canvas.rotate(-90.0, None);
            easel.words(&set, (0.0, 0.0), inks.scale);
            canvas.restore();
            y += step;
        }
        canvas.draw_rect(boxed(&Rect::new(0.0, 0.0, RULER, RULER)), &paper);
        let edge = Pen::new(inks.scale.with_alpha(70), 1.0);
        easel.line((0.0, RULER), (w, RULER), edge);
        easel.line((RULER, 0.0), (RULER, h), edge);
    }
}

/// How far the numbers on a ruler are apart, in units.
fn ruler_step(zoom: f64) -> f64 {
    let least = 56.0 / zoom;
    let mut step = 1.0;
    loop {
        for by in [1.0, 2.0, 5.0] {
            if step * by >= least {
                return step * by;
            }
        }
        step *= 10.0;
    }
}

/// The colour of a layer's outline.
fn ink(view: &View, path: &Path, inks: &Inks) -> Color {
    let doc = view.doc();
    let is_reuse = path.as_id().is_none()
        || doc
            .layer(path.last())
            .is_some_and(|layer| layer.is_component() || layer.kind == Kind::Use);
    if is_reuse { inks.reuse } else { inks.pick }
}

fn capital(name: &str) -> String {
    let mut letters = name.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// How far apart two sides are.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Distance {
    from: (f64, f64),
    to: (f64, f64),
    /// The line that leads to where it is measured, when that is past the
    /// other box.
    lead: Option<[(f64, f64); 2]>,
}

/// How far a box is from the sides of another one. When one is in the other
/// that is all four, and otherwise only the space between them.
fn distances(own: &Rect, other: &Rect) -> Vec<Distance> {
    let across = gaps((own.x, own.right()), (other.x, other.right()));
    let down = gaps((own.y, own.bottom()), (other.y, other.bottom()));
    let is_apart = across.len() == 1 || down.len() == 1;
    let is_shown = |gaps: &[Gap]| !is_apart || gaps.len() == 1;
    let (x, y) = own.center();
    // From the side of the other box to where the middle of this one is.
    let lead = |at: f64, start: f64, end: f64| {
        if at < start {
            Some(start)
        } else if at > end {
            Some(end)
        } else {
            None
        }
    };
    let mut all = Vec::new();
    if is_shown(&across) {
        let lead = lead(y, other.y, other.bottom());
        all.extend(across.iter().map(|gap| Distance {
            from: (gap.from, y),
            to: (gap.to, y),
            lead: lead.map(|from| [(gap.side, from), (gap.side, y)]),
        }));
    }
    if is_shown(&down) {
        let lead = lead(x, other.x, other.right());
        all.extend(down.iter().map(|gap| Distance {
            from: (x, gap.from),
            to: (x, gap.to),
            lead: lead.map(|from| [(from, gap.side), (x, gap.side)]),
        }));
    }
    all
}

/// The space between two sides, one way.
struct Gap {
    from: f64,
    to: f64,
    /// Where the side of the other box is.
    side: f64,
}

/// The space between two spans when they are apart, or else between their
/// starts and between their ends.
fn gaps(own: (f64, f64), other: (f64, f64)) -> Vec<Gap> {
    let gap = |one: f64, side: f64| Gap {
        from: one.min(side),
        to: one.max(side),
        side,
    };
    if own.1 <= other.0 {
        vec![gap(own.1, other.0)]
    } else if other.1 <= own.0 {
        vec![gap(own.0, other.1)]
    } else {
        vec![gap(own.0, other.0), gap(own.1, other.1)]
    }
}

#[cfg(test)]
#[path = "show_tests.rs"]
mod tests;
