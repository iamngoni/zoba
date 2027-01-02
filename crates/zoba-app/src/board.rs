//
//  Zoba
//  board.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! An open design in the window: the hand that works on it, and what everybody
//! else does to it meanwhile.
//!
//! Every change goes through [`Board::with`], which hands the edits the hand
//! makes to the design and shows the hand what became of them.

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use gpui_kit::{AppContext as _, Context, EventEmitter, SharedString, Task};
use skia_safe::{PictureRecorder, Rect as Bounds};
use zoba_doc::{Delta, Document, Rect};
use zoba_engine::{Author, Design, Edit, Moment, Selection, Stopped, Undone, Worker};
use zoba_file::{Color, Id, Path, Theme};
use zoba_hand::{Act, Busy, Deed, Extras, Hand, Inks, Made, Play, Remark, Showing, Tool};
use zoba_mcp::Desk;
use zoba_view::{Scene, View};

use crate::canvas::Shown;

/// How many screens may be laid out while the window waits. More than these
/// are laid out beside it.
const FEW: usize = 6;

/// How often an edit is tried when others change the same things meanwhile.
const TRIES: usize = 5;

/// Something a board has to say.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    /// Something that is good to know.
    Told(SharedString),
    /// Something can't be done, and why.
    Refused(SharedString),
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
}

/// What panels show of a hand. When it is the same, they needn't be drawn
/// again.
struct Seen {
    view: Arc<View>,
    page: Id,
    picked: Vec<Path>,
    hovered: Option<Path>,
    tool: Tool,
    zoom: f64,
    extras: Extras,
    /// Whether it is typing, changing points, or changing paint, and which
    /// colour of that.
    deep: (bool, bool, bool, Option<usize>),
    /// The comment that somebody reads, and where its mark is.
    remark: Option<(Remark, Option<Rect>)>,
}

impl Seen {
    fn of(hand: &Hand) -> Self {
        Self {
            view: Arc::clone(hand.view()),
            page: hand.page(),
            picked: hand.picked().to_vec(),
            hovered: hand.hovered().cloned(),
            tool: hand.tool().clone(),
            zoom: hand.camera().zoom,
            extras: hand.extras(),
            deep: (
                hand.is_typing(),
                hand.is_in_points(),
                hand.coat().is_some(),
                hand.stop(),
            ),
            remark: hand.remark().map(|own| (own, hand.comment_place(own))),
        }
    }

    fn is_the_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.view, &other.view)
            && self.page == other.page
            && self.picked == other.picked
            && self.hovered == other.hovered
            && self.tool == other.tool
            && (self.zoom - other.zoom).abs() < f64::EPSILON
            && self.extras == other.extras
            && self.deep == other.deep
            && self.remark == other.remark
    }
}

/// An open design in the window.
pub struct Board {
    desk: Desk,
    design: Design,
    hand: Hand,
    /// Tells it from others that are or were open.
    number: u64,
    seen: Seen,
    /// The page that is being laid out beside the window.
    warming: Option<(Id, Task<()>)>,
    /// Whether nobody has seen it yet.
    is_new: bool,
    /// Layers to show as soon as they can be seen.
    wanted: Vec<Path>,
    size: (f64, f64),
    /// The page, while it is played.
    playing: Option<Play>,
    workers: Vec<Worker>,
    /// Goes up whenever the canvas may have to show something else.
    turn: u64,
}

impl EventEmitter<Said> for Board {}

impl Board {
    /// A board for a design that is open.
    pub fn new(desk: &Desk, design: Design, cx: &mut Context<Self>) -> Self {
        static COUNT: AtomicU64 = AtomicU64::new(1);
        let now = design.now();
        let hand = Hand::new(desk.studio(), now.revision, &now.doc);
        let mut board = Self {
            desk: desk.clone(),
            workers: design.workers(),
            design,
            seen: Seen::of(&hand),
            hand,
            number: COUNT.fetch_add(1, Ordering::Relaxed),
            warming: None,
            is_new: true,
            wanted: Vec::new(),
            size: (0.0, 0.0),
            playing: None,
            turn: 0,
        };
        board.warm(cx);
        board
    }

    /// The design it shows.
    #[must_use]
    pub const fn design(&self) -> &Design {
        &self.design
    }

    /// Where designs are looked after and drawn.
    #[must_use]
    pub const fn desk(&self) -> &Desk {
        &self.desk
    }

    /// The hand, to look at.
    #[must_use]
    pub const fn hand(&self) -> &Hand {
        &self.hand
    }

    /// The design as it is shown: with the change that is being made.
    #[must_use]
    pub fn doc(&self) -> &Document {
        self.hand.view().doc()
    }

    /// What it is called.
    #[must_use]
    pub fn title(&self) -> SharedString {
        let path = self.design.path();
        let name = path.file_name().unwrap_or(path.as_os_str());
        name.to_string_lossy().into_owned().into()
    }

    /// The folder its file is in.
    #[must_use]
    pub fn folder(&self) -> Option<PathBuf> {
        self.design.path().parent().map(PathBuf::from)
    }

    /// Everybody else who is at work in it.
    #[must_use]
    pub fn workers(&self) -> &[Worker] {
        &self.workers
    }

    /// Goes up whenever the canvas may have to show something else.
    #[must_use]
    pub const fn turn(&self) -> u64 {
        self.turn
    }

    /// The part of the page that can be seen.
    #[must_use]
    pub fn seen(&self) -> Rect {
        self.hand.camera().seen(self.size)
    }

    /// Whether the page can be seen. A big one takes a moment the first time.
    #[must_use]
    pub const fn is_ready(&self) -> bool {
        self.warming.is_none()
    }

    /// Does something with the hand, and everything that comes of it.
    pub fn with<R>(&mut self, cx: &mut Context<Self>, work: impl FnOnce(&mut Hand) -> R) -> R {
        let result = work(&mut self.hand);
        self.settle(cx);
        result
    }

    /// Asks the hand something, without doing anything with it.
    pub fn look<R>(&mut self, look: impl FnOnce(&mut Hand) -> R) -> R {
        look(&mut self.hand)
    }

    /// Does one of the things in the menus.
    pub fn act(&mut self, act: Act, cx: &mut Context<Self>) {
        self.with(cx, |hand| hand.act(act));
    }

    /// Gives the design what the hand has done.
    fn settle(&mut self, cx: &mut Context<Self>) {
        let mut has_edits = false;
        for deed in self.hand.deeds() {
            match deed {
                Deed::Edit(made) => {
                    has_edits = true;
                    if let Err(why) = self.commit(*made) {
                        cx.emit(Said::Refused(why.into()));
                    }
                }
                Deed::Comment { on, x, y } => cx.emit(Said::Comment { on, x, y }),
                Deed::Read(id) => cx.emit(Said::Read(id)),
                Deed::Name(id) => cx.emit(Said::Name(id)),
                Deed::Told(what) => cx.emit(Said::Told(what.into())),
                Deed::Refused(why) => cx.emit(Said::Refused(why.into())),
            }
        }
        if has_edits {
            let now = self.design.now();
            self.hand.meet(now.revision, &now.doc);
        }
        self.show(cx);
    }

    /// Hands an edit to the design. When somebody changed the same thing in
    /// the meantime, what is made by hand wins.
    fn commit(&self, made: Made) -> Result<(), String> {
        let mut edit = Edit {
            from: Moment {
                revision: made.from.0,
                doc: made.from.1,
            },
            doc: made.doc,
            what: made.what,
            group: made.group,
            part_of: None,
        };
        let change = Delta::between(&edit.from.doc, &edit.doc);
        for _ in 0..TRIES {
            match self.design.commit(&Author::User, &edit) {
                Ok(_) => return Ok(()),
                Err(Stopped::Refused(why)) => {
                    let clashes: Vec<String> =
                        why.clashes.iter().map(ToString::to_string).collect();
                    return Err(format!("This wasn't done: {}.", clashes.join(", ")));
                }
                Err(Stopped::Stale) => {
                    edit.from = self.design.now();
                    edit.doc = change.impose(&edit.from.doc);
                }
            }
        }
        Err("Others keep changing the same thing, so this wasn't done.".to_owned())
    }

    /// Somebody else changed the design, or something around it.
    pub fn catch_up(&mut self, cx: &mut Context<Self>) {
        let now = self.design.now();
        self.hand.meet(now.revision, &now.doc);
        self.settle(cx);
    }

    /// Somebody started or stopped working in it.
    pub fn look_who_works(&mut self, cx: &mut Context<Self>) {
        let workers = self.design.workers();
        if workers != self.workers {
            self.workers = workers;
            self.turn += 1;
            cx.notify();
        }
    }

    /// Some time has passed, so an agent may not be at work any more.
    pub fn stir(&mut self, cx: &mut Context<Self>) {
        if !self.workers.is_empty() {
            self.turn += 1;
            cx.notify();
        }
    }

    /// Has everything drawn again that shows something else now.
    fn show(&mut self, cx: &mut Context<Self>) {
        self.turn += 1;
        self.warm(cx);
        self.see_the_first_time();
        self.meet_playing(cx);
        let seen = Seen::of(&self.hand);
        let is_the_same = self.seen.is_the_same(&seen);
        self.seen = seen;
        self.design.select(self.selection());
        if !is_the_same {
            cx.notify();
        }
    }

    /// What agents are told when they ask what is selected.
    fn selection(&self) -> Selection {
        let camera = self.hand.camera();
        let seen = self.seen();
        Selection {
            page: Some(self.hand.page()),
            layers: self.hand.picked().to_vec(),
            view: (self.size.0 > 0.0).then_some(zoba_engine::View {
                x: seen.x,
                y: seen.y,
                w: seen.w,
                h: seen.h,
                zoom: camera.zoom,
            }),
        }
    }

    /// Lays a page out beside the window when that would hold it up.
    fn warm(&mut self, cx: &mut Context<Self>) {
        let page = self.hand.page();
        let view = Arc::clone(self.hand.view());
        if self.warming.as_ref().is_some_and(|(own, _)| *own == page) {
            return;
        }
        let tops = view.doc().children(&page.into());
        if tops.iter().filter(|top| !view.is_ready(**top)).count() <= FEW {
            self.warming = None;
            return;
        }
        let task = cx.spawn(async move |board, cx| {
            let laid = cx.background_spawn(async move { drop(view.page(page)) });
            laid.await;
            let done = board.update(cx, |board, cx| {
                board.warming = None;
                board.show(cx);
                cx.notify();
            });
            // The design may have been closed in the meantime.
            done.ok();
        });
        self.warming = Some((page, task));
    }

    /// Shows all of a page when it is seen for the first time, or what
    /// somebody waits for.
    fn see_the_first_time(&mut self) {
        if !self.is_ready() || self.size.0 <= 0.0 {
            return;
        }
        let wanted = std::mem::take(&mut self.wanted);
        if !wanted.is_empty() {
            self.is_new = false;
            self.hand.pick(wanted);
            self.hand.show_tops();
        } else if self.is_new {
            self.is_new = false;
            self.hand.show_all();
        }
    }

    /// Goes to where some layers are, selects them, and shows them from their
    /// top.
    pub fn see(&mut self, layers: &[Id], cx: &mut Context<Self>) {
        let page = layers.first().and_then(|id| self.doc().page_of(*id));
        if let Some(page) = page {
            self.turn_to(page, cx);
            self.wanted = layers.iter().map(|id| Path::from(*id)).collect();
            self.show(cx);
        }
    }

    /// Says how big the canvas is, in points.
    pub fn resize(&mut self, size: (f64, f64), cx: &mut Context<Self>) {
        if self.size != size {
            self.size = size;
            self.hand.resize(size);
            if let Some(play) = &mut self.playing {
                play.resize(size);
            }
            self.show(cx);
        }
    }

    /// Plays the page from the screen on that something is selected in, or
    /// from the first. Says whether there is anything to play.
    pub fn play(&mut self, cx: &mut Context<Self>) -> bool {
        self.with(cx, |hand| {
            hand.keep_tried();
            hand.take(Tool::Move);
        });
        if !self.is_ready() {
            return false;
        }
        let from = self.hand.picked().first().map(Path::first);
        self.playing = Play::new(self.hand.view(), self.hand.page(), from);
        if let Some(play) = &mut self.playing {
            play.resize(self.size);
            play.calm(cx.reduce_motion());
        }
        self.turn += 1;
        cx.notify();
        self.playing.is_some()
    }

    /// The page that is being played.
    #[must_use]
    pub const fn playing(&self) -> Option<&Play> {
        self.playing.as_ref()
    }

    /// Goes somewhere in the page that is being played.
    pub fn play_on(&mut self, cx: &mut Context<Self>, go: impl FnOnce(&mut Play)) {
        if let Some(play) = &mut self.playing {
            go(play);
            self.turn += 1;
            cx.notify();
        }
    }

    /// Goes back to the canvas, which is as it was.
    pub fn stop_playing(&mut self, cx: &mut Context<Self>) {
        if self.playing.take().is_some() {
            self.turn += 1;
            cx.notify();
        }
    }

    /// What is played is the design as it is now. When nothing is left of it,
    /// that is over.
    fn meet_playing(&mut self, cx: &mut Context<Self>) {
        // A page that isn't laid out yet comes here again once it is.
        if !self.is_ready() {
            return;
        }
        let view = Arc::clone(self.hand.view());
        if self.playing.as_mut().is_some_and(|play| !play.meet(&view)) {
            self.stop_playing(cx);
        }
    }

    /// Goes to another page.
    pub fn turn_to(&mut self, page: Id, cx: &mut Context<Self>) {
        if self.hand.page() == page {
            return;
        }
        self.with(cx, |hand| hand.turn_to(page));
        self.is_new = true;
        self.show(cx);
    }

    /// Shows the design in a theme, where the design itself doesn't say.
    pub fn see_in(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.with(cx, |hand| hand.see_in(theme));
    }

    /// Takes back the user's last change, or gives up what is being dragged.
    pub fn undo(&mut self, cx: &mut Context<Self>) {
        if self.hand.is_busy() {
            self.with(cx, Hand::cancel);
            return;
        }
        self.with(cx, Hand::keep_tried);
        let undone = self.design.undo(&Author::User);
        self.undone(undone, cx);
    }

    /// Makes the change again that was taken back last.
    pub fn redo(&mut self, cx: &mut Context<Self>) {
        let undone = self.design.redo(&Author::User);
        self.undone(undone, cx);
    }

    /// Takes back the last change of somebody else.
    pub fn take_back(&mut self, whose: &Author, cx: &mut Context<Self>) {
        let undone = self.design.take_back(&Author::User, whose);
        if undone.is_none() {
            cx.emit(Said::Told(
                format!("{whose} has nothing left to take back here.").into(),
            ));
        }
        self.undone(undone, cx);
    }

    fn undone(&mut self, undone: Option<Undone>, cx: &mut Context<Self>) {
        let Some(undone) = undone else {
            return;
        };
        self.hand.meet(undone.now.revision, &undone.now.doc);
        if !undone.kept.is_empty() {
            let kept: Vec<String> = undone.kept.iter().map(ToString::to_string).collect();
            cx.emit(Said::Told(
                format!("Changed since, so it stays as it is: {}.", kept.join(", ")).into(),
            ));
        }
        self.settle(cx);
    }

    /// Puts it on the canvas.
    pub fn paint(&mut self, shown: &mut Shown, inks: Inks, ground: Color, frame: Frame) {
        if !self.is_ready() {
            // What was there stays until this can be seen.
            return;
        }
        let mut recorder = PictureRecorder::new();
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a canvas is a few thousand points wide"
        )]
        let all = Bounds::from_wh(self.size.0 as f32, self.size.1 as f32);
        let folder = self.folder();
        if let Some(play) = &self.playing {
            let cast = play.cast();
            shown.scene = Some(Scene {
                design: self.number,
                tops: cast.tops,
                shifts: cast.shifts,
                fade: cast.fade,
                ground: play.ground(),
                camera: play.camera(),
                folder: folder.as_deref().map(Arc::from),
                live: None,
                plays: frame.plays,
            });
            play.draw(recorder.begin_recording(all, false));
            shown.marks = recorder.finish_recording_as_picture(None);
            return;
        }
        let page = self.hand.page();
        let ground = self
            .hand
            .view()
            .behind(page)
            .map_or(ground, |own| own.over(ground));
        shown.scene = Some(Scene {
            design: self.number,
            tops: self.hand.view().page(page),
            shifts: Vec::new(),
            fade: None,
            ground,
            camera: self.hand.camera(),
            folder: folder.as_deref().map(Arc::from),
            live: None,
            plays: frame.plays,
        });
        let now = self.desk.engine().now();
        let others: Vec<Busy> = self
            .workers
            .iter()
            .filter(|worker| !worker.who.is_user() && worker.is_busy(now))
            .map(|worker| {
                let name = worker.who.to_string();
                Busy {
                    color: Busy::color_of(&name),
                    name: name.into(),
                    on: worker.on.clone(),
                }
            })
            .collect();
        let showing = Showing {
            scale: frame.scale,
            inks: Inks {
                behind: ground,
                ..inks
            },
            others: &others,
            folder: folder.as_deref(),
            caret: frame.caret,
        };
        self.hand
            .draw(recorder.begin_recording(all, false), &showing);
        shown.marks = recorder.finish_recording_as_picture(None);
    }
}

/// How a board is put on the canvas.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    /// How many pixels a point has.
    pub scale: f64,
    /// Whether the caret can be seen while it blinks.
    pub caret: bool,
    /// Whether shaders move.
    pub plays: bool,
}

#[cfg(test)]
#[path = "board_tests.rs"]
mod tests;
