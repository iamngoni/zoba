//
//  Zoba
//  hand.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The hand: what is selected, which tool it has, and what it is doing.

use std::sync::Arc;

use zoba_doc::{Delta, Document, Draft, EditError, Rect};
use zoba_draw::Artist;
use zoba_file::{Id, IdMaker, Path, Theme};
use zoba_view::{Camera, Studio, View, Views};

use crate::{
    acts::Trying,
    coat::Painting,
    comments::Remark,
    drag::{Drag, Shows},
    event::{Button, Keys, Press},
    frame::{Frame, Handles, Hold},
    guiding::{Guide, Guiding},
    names::mentioned,
    pick,
    points::Points,
    show::Extras,
    tool::Tool,
    typing::Typing,
};

/// How far the pointer may miss a thin line, in points.
const NEAR: f64 = 4.0;

/// How far the pointer has to move before it drags, in points.
pub(crate) const STILL: f64 = 3.0;

/// How far a page is from the sides of the canvas when all of it is shown.
const MARGIN: f64 = 60.0;

/// A change somebody made by hand, for the design to take in.
#[derive(Clone, Debug)]
pub struct Made {
    /// The version it was made from: its number, and what it was.
    pub from: (u64, Document),
    /// The design with the change.
    pub doc: Document,
    /// What it does, in a few words.
    pub what: Arc<str>,
    /// Changes in a row with the same group are taken back as one.
    pub group: Option<Arc<str>>,
}

/// Something that came of what the hand did.
#[derive(Clone, Debug)]
pub enum Deed {
    /// The design changes.
    Edit(Box<Made>),
    /// Somebody wants to say something about a layer or page, at a place
    /// measured from its top left.
    Comment {
        /// The layer or page.
        on: Id,
        /// How far right.
        x: f64,
        /// How far down.
        y: f64,
    },
    /// Somebody wants to read a comment.
    Read(Id),
    /// Somebody wants to give a layer another name.
    Name(Id),
    /// Something that is good to know about what was done.
    Told(String),
    /// Something can't be done, and why.
    Refused(String),
}

/// A version of the design that a change starts from.
pub(crate) struct Base {
    pub revision: u64,
    pub view: Arc<View>,
    pub views: Views,
    /// Every try gives new layers the same IDs.
    pub ids: IdMaker,
}

/// The design with a change that isn't finished.
pub(crate) struct Trial {
    from: (u64, Document),
    view: Arc<View>,
    views: Views,
}

/// A hand on the canvas.
pub struct Hand {
    views: Views,
    revision: u64,
    now: Arc<View>,
    pub(crate) trial: Option<Trial>,
    pub(crate) page: Id,
    pub(crate) camera: Camera,
    /// How big the canvas is, in points.
    pub(crate) size: (f64, f64),
    pub(crate) tool: Tool,
    pub(crate) picked: Vec<Path>,
    pub(crate) hovered: Option<Path>,
    /// Where the pointer is on the canvas.
    pub(crate) pointer: Option<(f64, f64)>,
    pub(crate) keys: Keys,
    pub(crate) drag: Option<Drag>,
    pub(crate) shows: Shows,
    pub(crate) extras: Extras,
    pub(crate) typing: Option<Typing>,
    /// The path whose points are being changed, or that the pen draws.
    pub(crate) points: Option<Points>,
    /// The paint that is being changed where it is.
    pub(crate) painting: Option<Painting>,
    /// The guide that is selected, when no layer is.
    pub(crate) guide: Option<Guide>,
    /// The comment that somebody reads or writes.
    pub(crate) remark: Option<Remark>,
    /// Keys somebody is still trying out.
    pub(crate) trying: Option<Trying>,
    /// Copies that were made, and what they are copies of.
    pub(crate) copied: Option<(Vec<Path>, Vec<Path>)>,
    /// What was last done again and again, to what, and as which group.
    again: Option<(&'static str, Vec<Path>, Arc<str>)>,
    /// Knows how wide words are and how shapes go.
    pub(crate) artist: Artist,
    deeds: Vec<Deed>,
}

impl std::fmt::Debug for Hand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Hand")
            .field("tool", &self.tool)
            .field("picked", &self.picked)
            .field("camera", &self.camera)
            .finish_non_exhaustive()
    }
}

impl Hand {
    /// A hand on a version of a design.
    #[must_use]
    pub fn new(studio: &Studio, revision: u64, doc: &Document) -> Self {
        let views = Views::new(studio);
        let now = views.of(doc);
        let page = doc.pages().first().map_or(doc.id(), |page| page.id);
        Self {
            views,
            revision,
            now,
            trial: None,
            page,
            camera: Camera::default(),
            size: (0.0, 0.0),
            tool: Tool::Move,
            picked: Vec::new(),
            hovered: None,
            pointer: None,
            keys: Keys::default(),
            drag: None,
            shows: Shows::default(),
            extras: Extras::default(),
            typing: None,
            points: None,
            painting: None,
            guide: None,
            remark: None,
            trying: None,
            copied: None,
            again: None,
            artist: Artist::new(studio.stock()),
            deeds: Vec::new(),
        }
    }

    /// Takes in a new version of the design. What is being dragged goes on,
    /// and joins it when it is let go of.
    pub fn meet(&mut self, revision: u64, doc: &Document) {
        self.revision = revision;
        self.now = self.views.of(doc);
        if doc.page(self.page).is_none()
            && let Some(page) = doc.pages().first()
        {
            self.page = page.id;
            self.picked.clear();
        }
        if self.drag.is_none() && self.trying.is_none() {
            self.trial = None;
        }
        self.forget_the_gone();
        self.settle_typing();
    }

    /// Shows the design in a theme, where the design itself doesn't say. This
    /// changes nothing about the design.
    pub fn see_in(&mut self, theme: Theme) {
        self.stop_typing();
        self.keep_tried();
        self.cancel();
        let doc = self.now.doc().clone();
        self.views.see_in(theme);
        self.now = self.views.of(&doc);
        self.forget_the_gone();
    }

    /// Lets go of layers that aren't there any more.
    pub(crate) fn forget_the_gone(&mut self) {
        let view = Arc::clone(self.view());
        let page = self.page;
        self.picked.retain(|path| is_there(&view, page, path));
        if self
            .hovered
            .as_ref()
            .is_some_and(|path| !is_there(&view, page, path))
        {
            self.hovered = None;
        }
        self.settle_points();
        self.settle_coat();
        self.settle_guide();
    }

    /// The design as it is shown: with the change that is being made.
    #[must_use]
    pub fn view(&self) -> &Arc<View> {
        self.trial.as_ref().map_or(&self.now, |trial| &trial.view)
    }

    /// What has come of everything since this was last asked.
    pub fn deeds(&mut self) -> Vec<Deed> {
        std::mem::take(&mut self.deeds)
    }

    /// Whether something is being dragged.
    #[must_use]
    pub const fn is_busy(&self) -> bool {
        self.drag.is_some()
    }

    /// The page it is on.
    #[must_use]
    pub const fn page(&self) -> Id {
        self.page
    }

    /// Goes to another page.
    pub fn turn_to(&mut self, page: Id) {
        if self.page != page && self.now.doc().page(page).is_some() {
            self.stop_typing();
            self.cancel();
            self.page = page;
            self.picked.clear();
            self.hovered = None;
        }
    }

    /// From where the page is looked at.
    #[must_use]
    pub const fn camera(&self) -> Camera {
        self.camera
    }

    /// Looks from somewhere else.
    pub fn look_from(&mut self, camera: Camera) {
        self.camera = camera;
    }

    /// Says how big the canvas is, in points.
    pub fn resize(&mut self, size: (f64, f64)) {
        self.size = size;
    }

    /// Moves the page under the canvas.
    pub fn scroll(&mut self, by: (f64, f64)) {
        self.camera = self.camera.panned(by);
        self.follow();
    }

    /// Goes closer or farther, about a point of the canvas.
    pub fn zoom(&mut self, by: f64, about: (f64, f64)) {
        self.camera = self.camera.zoomed(self.camera.zoom * by, about);
        self.follow();
    }

    /// Goes as close as `zoom`, about the middle of the canvas.
    pub fn zoom_to(&mut self, zoom: f64) {
        let middle = (self.size.0 / 2.0, self.size.1 / 2.0);
        self.camera = self.camera.zoomed(zoom, middle);
        self.follow();
    }

    /// Shows everything on the page.
    pub fn show_all(&mut self) {
        let tops = self.view().page(self.page);
        let bounds = tops.iter().map(|laid| laid.node.bounds());
        let around = bounds.reduce(|all, one| all.union(&one));
        self.show(around);
    }

    /// Shows what is selected, or everything when nothing is.
    pub fn show_picked(&mut self) {
        match Frame::around(self.view(), &self.picked) {
            Some(frame) => self.show(Some(frame.bounds())),
            None => self.show_all(),
        }
    }

    /// Shows what is selected as wide as it fits, from its top on. That is for
    /// what is much higher than a screen, such as a web page.
    pub fn show_tops(&mut self) {
        let Some(frame) = Frame::around(self.view(), &self.picked) else {
            return;
        };
        let area = frame.bounds();
        self.show(Some(area));
        let wide = Camera::on(&Rect { h: 0.0, ..area }, self.size, MARGIN, 1.0);
        if wide.zoom > self.camera.zoom {
            self.camera = Camera {
                y: area.y - MARGIN / wide.zoom,
                ..wide
            };
        }
    }

    fn show(&mut self, area: Option<Rect>) {
        self.camera = match area {
            Some(area) => Camera::on(&area, self.size, MARGIN, 1.0),
            None => Camera::default(),
        };
    }

    /// Moves the page just enough to see a layer.
    pub fn bring_into_view(&mut self, path: &Path) {
        if let Some(frame) = Frame::around(self.view(), std::slice::from_ref(path)) {
            self.camera = self
                .camera
                .showing(&frame.bounds(), self.size, MARGIN / 2.0);
        }
    }

    /// What is dragged follows when the page moves under the pointer.
    fn follow(&mut self) {
        if let (Some(at), true) = (self.pointer, self.drag.is_some()) {
            self.drag(at, self.keys);
        }
    }

    /// The tool it has.
    #[must_use]
    pub const fn tool(&self) -> &Tool {
        &self.tool
    }

    /// Takes another tool.
    pub fn take(&mut self, tool: Tool) {
        self.stop_typing();
        self.cancel();
        // A path can be changed with the pen and with the usual tool.
        self.points = match (&tool, self.points.take()) {
            (Tool::Pen, points) => Some(points.unwrap_or_default()),
            (Tool::Move, Some(points)) if points.path.is_some() => Some(Points {
                path: points.path,
                picked: points.picked,
                ..Points::default()
            }),
            _ => None,
        };
        self.tool = tool;
        self.painting = None;
        self.hovered = None;
    }

    /// The layers that are selected.
    #[must_use]
    pub fn picked(&self) -> &[Path] {
        &self.picked
    }

    /// Selects some layers and no others.
    pub fn pick(&mut self, picked: Vec<Path>) {
        self.picked = picked;
        self.guide = None;
        self.forget_the_gone();
    }

    /// The layer the pointer is over.
    #[must_use]
    pub const fn hovered(&self) -> Option<&Path> {
        self.hovered.as_ref()
    }

    /// Points at a layer from elsewhere, such as from the list of layers.
    pub fn point_at(&mut self, path: Option<Path>) {
        self.hovered = path;
    }

    /// The box around what is selected.
    #[must_use]
    pub fn frame(&self) -> Option<Frame> {
        Frame::around(self.view(), &self.picked)
    }

    /// A button goes down.
    pub fn press(&mut self, press: Press) {
        self.keep_tried();
        self.again = None;
        self.pointer = Some(press.at);
        self.keys = press.keys;
        if self.drag.is_some() {
            return;
        }
        self.shows = Shows::default();
        let is_typing = self.typing.is_some();
        if press.button == Button::Left && is_typing {
            if let Some(marking) = self.press_text(press) {
                self.drag = Some(Drag::Mark(marking));
                return;
            }
            self.stop_typing();
        }
        self.guide = None;
        if self.is_under_ruler(press.at) {
            let is_upright = self.ruler_at(press.at);
            if let Some(is_upright) = is_upright.filter(|_| press.button == Button::Left) {
                let own = Guiding::new(self, is_upright, None, press.at);
                self.drag = Some(Drag::Guide(Box::new(own)));
            }
            return;
        }
        let has_space = press.keys.space && !is_typing;
        let pans = press.button == Button::Middle || has_space || self.tool == Tool::Hand;
        let is_in_points = self.tool == Tool::Pen || self.tool == Tool::Move && self.is_in_points();
        if pans && press.button != Button::Right {
            self.drag = Some(Drag::Pan { last: press.at });
        } else if press.button == Button::Left && is_in_points {
            self.press_points(press);
        } else if press.button == Button::Left && self.painting.is_some() {
            if !self.press_coat(press) {
                self.stop_coat();
                self.press_layer(press);
            }
        } else if press.button == Button::Right || self.tool == Tool::Move {
            self.press_layer(press);
        } else {
            self.press_tool(press);
        }
    }

    /// The pointer moves with a button down.
    pub fn drag(&mut self, to: (f64, f64), keys: Keys) {
        self.pointer = Some(to);
        self.keys = keys;
        if let Some(drag) = self.drag.take() {
            self.shows = Shows::default();
            self.drag = Some(drag.moved(self, to));
        }
    }

    /// The button comes up.
    pub fn release(&mut self, at: (f64, f64), keys: Keys) {
        if self.drag.is_some() {
            self.drag(at, keys);
        }
        if let Some(drag) = self.drag.take() {
            drag.end(self);
        }
        self.shows = Shows::default();
        self.point(at, keys);
    }

    /// The pointer moves without a button.
    pub fn point(&mut self, at: (f64, f64), keys: Keys) {
        self.pointer = Some(at);
        self.keys = keys;
        self.hovered = None;
        if self.is_under_ruler(at) {
            return;
        }
        if self.points.is_some() {
            self.point_points(at);
            return;
        }
        if self.painting.is_some() && self.point_coat(at) {
            return;
        }
        let is_busy = self.tool != Tool::Move || self.typing.is_some();
        if is_busy || self.comment_at(at).is_some() {
            return;
        }
        self.hovered = self.title_at(at);
        if self.hovered.is_none() && !self.is_on_handle(at) && self.guide_at(at).is_none() {
            let chain = self.chain(at);
            self.hovered = pick::meant(self.view(), &chain, &self.picked, keys.command);
        }
    }

    /// The pointer leaves the canvas.
    pub fn leave(&mut self) {
        self.pointer = None;
        self.hovered = None;
        if let Some(points) = &mut self.points {
            points.over = None;
            points.aim = None;
        }
        if let Some(painting) = &mut self.painting {
            painting.over = None;
        }
    }

    /// Gives up what is being dragged.
    pub fn cancel(&mut self) {
        if let Some(drag) = self.drag.take() {
            drag.undone(self);
        }
        self.trying = None;
        self.trial = None;
        self.shows = Shows::default();
        self.forget_the_gone();
    }

    /// The layers at a point of the canvas, the outermost first.
    pub(crate) fn chain(&self, at: (f64, f64)) -> Vec<Path> {
        let near = NEAR / self.camera.zoom;
        self.view().at(self.page, self.camera.page(at), near)
    }

    /// Which handles there are now.
    pub(crate) fn handles(&self) -> Handles {
        let view = self.view();
        let mut handles = Handles {
            size: true,
            turn: true,
            round: None,
        };
        if let [only] = &self.picked[..] {
            handles.round = view.holder(only).and_then(|laid| {
                let node = laid.find(only)?.node;
                let has_corners =
                    matches!(node.shape, zoba_doc::Shape::Frame | zoba_doc::Shape::Rect);
                has_corners.then(|| node.radius.map(f64::from))
            });
        }
        handles
    }

    /// The handle at a point of the canvas.
    pub(crate) fn hold_at(&self, at: (f64, f64)) -> Option<Hold> {
        let frame = self.frame()?;
        frame.hold(&self.camera, at, &self.handles())
    }

    /// Whether a point of the canvas is on a handle of what is selected.
    pub(crate) fn is_on_handle(&self, at: (f64, f64)) -> bool {
        self.hold_at(at).is_some() || self.bar_at(at).is_some()
    }

    /// Whether a press would select whole layers.
    pub(crate) fn is_selecting(&self) -> bool {
        let is_inside = self.typing.is_some() || self.points.is_some() || self.painting.is_some();
        self.tool == Tool::Move && !is_inside
    }

    /// Where a change that starts now starts from.
    pub(crate) fn base(&self) -> Base {
        Base {
            revision: self.revision,
            view: Arc::clone(&self.now),
            views: self.views.branch(),
            ids: IdMaker::default(),
        }
    }

    /// Shows the design with a change, instead of the last one that was tried.
    pub(crate) fn attempt<T>(
        &mut self,
        base: &Base,
        change: impl FnOnce(&mut Draft, &Views) -> Result<T, EditError>,
    ) -> Result<T, EditError> {
        self.attempt_with(base, &[], change)
    }

    /// The same, when the change says exactly where some layers are.
    pub(crate) fn attempt_with<T>(
        &mut self,
        base: &Base,
        placed: &[Path],
        change: impl FnOnce(&mut Draft, &Views) -> Result<T, EditError>,
    ) -> Result<T, EditError> {
        let views = base.views.branch();
        let doc = base.view.doc();
        let mut draft = Draft::with_ids(doc, base.ids.clone());
        // What can't be done isn't shown either.
        self.trial = None;
        let done = change(&mut draft, &views)?;
        views.steady(&mut draft, &base.view, placed)?;
        let after = draft.finish().0;
        let view = views.of(&after);
        self.trial = Some(Trial {
            from: (base.revision, doc.clone()),
            view,
            views,
        });
        Ok(done)
    }

    /// Makes the change that is shown.
    pub(crate) fn keep(&mut self, what: impl Into<Arc<str>>, group: Option<Arc<str>>) {
        let Some(trial) = self.trial.take() else {
            return;
        };
        let doc = trial.view.doc().clone();
        if Delta::between(&trial.from.1, &doc).is_empty() {
            return;
        }
        self.deeds.push(Deed::Edit(Box::new(Made {
            from: trial.from,
            doc,
            what: what.into(),
            group,
        })));
        // It is shown until the design says how it is now.
        self.now = trial.view;
        self.views = trial.views;
    }

    /// Makes a change in one go.
    ///
    /// Says whether it could be made. Why not is among the deeds.
    pub(crate) fn change(
        &mut self,
        what: impl Into<Arc<str>>,
        change: impl FnOnce(&mut Draft, &Views) -> Result<(), EditError>,
    ) -> bool {
        self.stop_typing();
        self.cancel();
        self.again = None;
        self.change_in(what, None, change)
    }

    /// Makes a change of a kind that people make many of in a row, such as
    /// moving something with the arrow keys. All of those are taken back as
    /// one.
    pub(crate) fn change_again(
        &mut self,
        kind: &'static str,
        what: impl Into<Arc<str>>,
        change: impl FnOnce(&mut Draft, &Views) -> Result<(), EditError>,
    ) -> bool {
        self.stop_typing();
        self.cancel();
        let group = match &self.again {
            Some((own, picked, group)) if *own == kind && *picked == self.picked => {
                Arc::clone(group)
            }
            _ => {
                let group = new_group(kind);
                self.again = Some((kind, self.picked.clone(), Arc::clone(&group)));
                group
            }
        };
        self.change_in(what, Some(group), change)
    }

    /// The same without giving up what is going on. Changes in a row with the
    /// same group are taken back as one.
    pub(crate) fn change_in(
        &mut self,
        what: impl Into<Arc<str>>,
        group: Option<Arc<str>>,
        change: impl FnOnce(&mut Draft, &Views) -> Result<(), EditError>,
    ) -> bool {
        let base = self.base();
        match self.attempt(&base, change) {
            Ok(()) => {
                self.keep(what, group);
                self.forget_the_gone();
                true
            }
            Err(why) => {
                self.refuse(&why);
                false
            }
        }
    }

    /// Gives up what is going on, one thing at a time: a drag, typing, the
    /// points of a path, paint, a tool, and last what is selected.
    pub fn escape(&mut self) {
        if self.drag.is_some() {
            self.cancel();
        } else if self.typing.is_some() {
            self.stop_typing();
        } else if self.points.is_some() {
            self.escape_points();
        } else if self.painting.is_some() {
            self.stop_coat();
        } else if self.tool == Tool::Move {
            self.guide = None;
            self.picked.clear();
        } else {
            self.take(Tool::Move);
        }
    }

    /// Says that something can't be done.
    pub(crate) fn refuse(&mut self, why: &EditError) {
        self.deeds.push(Deed::Refused(why.to_string()));
    }

    /// The same, in words of our own.
    pub(crate) fn cannot(&mut self, why: impl Into<String>) {
        self.deeds.push(Deed::Refused(why.into()));
    }

    /// Says something that is good to know.
    pub(crate) fn told(&mut self, what: impl Into<String>) {
        self.deeds.push(Deed::Told(what.into()));
    }

    pub(crate) fn tell(&mut self, deed: Deed) {
        self.deeds.push(deed);
    }

    /// What to call some layers in the name of a change.
    pub(crate) fn called(&self, paths: &[Path]) -> String {
        let doc = self.view().doc();
        match paths {
            [only] => {
                let layer = doc.layer(only.last());
                layer.map_or_else(|| "a layer".into(), |layer| mentioned(doc, layer))
            }
            many => format!("{} layers", many.len()),
        }
    }
}

/// A name for changes that belong together.
pub(crate) fn new_group(kind: &str) -> Arc<str> {
    let id: Id = IdMaker::default().next(|_| false);
    format!("{kind} {id}").into()
}

/// Whether a layer is on a page. One that is hidden still is.
fn is_there(view: &View, page: Id, path: &Path) -> bool {
    let doc = view.doc();
    let is_on_page = doc.page_of(path.first()) == Some(page) && path.first() != page;
    is_on_page && (path.as_id().is_some() || Draft::new(doc).part(path).is_ok())
}

#[cfg(test)]
#[path = "hand_tests.rs"]
mod tests;
