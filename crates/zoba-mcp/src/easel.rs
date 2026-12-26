//
//  Zoba
//  easel.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Makes the pictures that designs wish for, while everybody goes on working.
//!
//! A picture takes from a second to a few minutes. So whoever wants one gets a
//! stand-in at once, and the picture takes its place when it is there. It is a
//! part of the change it was wanted in, so both are taken back together.

mod find;
mod land;
mod make;
mod wish;

use std::{
    any::Any,
    collections::{BTreeMap, HashSet, VecDeque},
    env, fmt,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc, Condvar, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use zoba_engine::{Author, Design};
use zoba_file::{AssetId, Color};
use zoba_image::{Net, Reach, Ways, Web};
use zoba_web::Browser;

use self::{
    find::{Asked, Search},
    make::Made,
};
pub(crate) use land::{capital, lost};
pub use wish::{Kind, Source, Tint, Wish, credit};
pub(crate) use wish::{Place, is_address, is_wish, lift, stand_ins};

use crate::{Desk, connect, desk::lock};

/// How many jobs are remembered after they are done.
const KEPT: usize = 200;

/// How long jobs get to stop when Zoba does.
const TO_STOP: Duration = Duration::from_secs(5);

/// How long the user's shell may take to say where programs are.
const TO_SAY: Duration = Duration::from_secs(10);

/// What pictures are made with, and what reads web pages.
pub struct Supplies {
    /// Where photos and art come from.
    pub net: Arc<dyn Net>,
    /// Where pictures come from whose address somebody gives.
    pub near: Arc<dyn Net>,
    /// Finds the programs of the user that make pictures. This may take a
    /// while, so it is only asked when somebody wants one.
    pub ways: Box<dyn Fn() -> Ways + Send + Sync>,
    /// What reads web pages. Without one it is the browser that the user has,
    /// with a profile in Zoba's own folder.
    pub browser: Option<Browser>,
}

impl fmt::Debug for Supplies {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Supplies").finish_non_exhaustive()
    }
}

impl Default for Supplies {
    /// The web, and what is on this Mac.
    fn default() -> Self {
        let ways = || {
            let shell = env::var_os("SHELL").unwrap_or_else(connect::usual_shell);
            let path = connect::path_of_shell(&shell, TO_SAY);
            Ways::of_user(path.or_else(|| env::var_os("PATH")).unwrap_or_default())
        };
        Self {
            net: Arc::new(Web::new(Reach::Public)),
            near: Arc::new(Web::new(Reach::Near)),
            ways: Box::new(ways),
            browser: None,
        }
    }
}

/// Somebody's wish, and the place its picture goes.
#[derive(Clone, Debug)]
pub struct Order {
    /// The design.
    pub design: Design,
    /// Who wants it.
    pub by: Author,
    /// The version it is a part of.
    pub part_of: Option<u64>,
    /// What is wanted.
    pub wish: Wish,
    /// The pictures that stand in for it, and how large each is shown. Icons
    /// have one each, and everything else has one.
    pub stand_ins: Vec<(AssetId, Option<(f64, f64)>)>,
    /// The colours it will be seen on, as far as anybody can tell.
    pub on: Vec<Color>,
    /// Whether it is wanted although no layer shows it yet.
    pub is_loose: bool,
}

/// What a job needs, which others may need too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lane {
    /// A program of the user's that makes pictures.
    Painter,
    /// Something from the web.
    Web,
    /// Only this Mac.
    Here,
}

impl Lane {
    fn of(wish: &Wish) -> Self {
        match &wish.kind {
            Kind::New(_)
            | Kind::Drawing(_)
            | Kind::Icons { .. }
            | Kind::Background { .. }
            | Kind::Change { .. } => Self::Painter,
            Kind::Photo(_)
            | Kind::Art(_)
            | Kind::Is(Source::At(_))
            | Kind::Trace(Source::At(_)) => Self::Web,
            Kind::Is(Source::Is(_)) | Kind::Trace(Source::Is(_)) => Self::Here,
        }
    }

    /// How long one of its jobs takes, for people.
    const fn takes(self) -> &'static str {
        match self {
            Self::Painter => "a minute or two",
            Self::Web => "a few seconds",
            Self::Here => "a moment",
        }
    }

    /// How many of its jobs are done at once.
    const fn most(self) -> usize {
        match self {
            Self::Painter => 3,
            Self::Web => 5,
            Self::Here => 2,
        }
    }
}

impl Wish {
    /// How long it takes to come true, for people.
    #[must_use]
    pub fn takes(&self) -> &'static str {
        Lane::of(self).takes()
    }
}

/// How far a job is.
#[derive(Debug)]
enum Stage {
    Waiting,
    Working,
    /// It is done. The lines say how it went.
    Done(Vec<String>),
}

#[derive(Debug)]
struct Job {
    order: Arc<Order>,
    lane: Lane,
    stage: Stage,
    /// Whether its author knows how it went.
    is_told: bool,
    /// The page of the picture it took, so that no other takes it too.
    took: Option<String>,
}

impl Job {
    const fn is_done(&self) -> bool {
        matches!(self.stage, Stage::Done(_))
    }
}

/// How a job ended.
pub(super) struct Ended {
    /// What there is to say about it.
    lines: Vec<String>,
    /// What was made for a design that doesn't want it at the moment.
    made: Option<Made>,
}

impl Ended {
    fn failed(order: &Order, why: &str) -> Self {
        let titles = (0..order.stand_ins.len().max(1)).map(|it| order.wish.title(it));
        let titles: Vec<_> = titles.collect();
        Self {
            lines: vec![format!("There is no {}: {why}", bare(&titles.join(", ")))],
            made: None,
        }
    }
}

/// Something without the word in front of it that says which one.
fn bare(title: &str) -> &str {
    title.strip_prefix("the ").unwrap_or(title)
}

/// Makes pictures. Clones are the same easel.
#[derive(Clone)]
pub struct Easel(Arc<Inner>);

struct Inner {
    supplies: Supplies,
    state: Mutex<State>,
    /// Told whenever a job is done or a search has ended.
    changed: Condvar,
    is_stopping: AtomicBool,
}

#[derive(Default)]
struct State {
    /// How many jobs there have been.
    count: u64,
    jobs: BTreeMap<u64, Job>,
    /// How many threads each lane has.
    working: [usize; 3],
    /// The designs that jobs are for, with how many each has.
    held: Vec<(Design, usize)>,
    /// What stood in for what, for those who still have the old name.
    landed: VecDeque<(AssetId, AssetId)>,
    /// What was made for a design that had taken the wish back by then. It
    /// may come again.
    unwanted: VecDeque<(Arc<Order>, Made)>,
    searches: VecDeque<Search>,
    /// What somebody is looking for just now.
    searching: HashSet<Asked>,
    ways: Option<Ways>,
}

impl fmt::Debug for Easel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Easel").finish_non_exhaustive()
    }
}

impl Desk {
    /// Has a picture made. It takes the place of its stand-in by itself.
    pub fn order(&self, order: Order) {
        self.easel().begin(self, order);
    }
}

/// Who keeps a design open while there is work for it.
fn holder() -> Author {
    Author::Agent {
        name: "Zoba".into(),
        session: "the easel".into(),
    }
}

impl Easel {
    pub(crate) fn new(supplies: Supplies) -> Self {
        Self(Arc::new(Inner {
            supplies,
            state: Mutex::default(),
            changed: Condvar::new(),
            is_stopping: AtomicBool::new(false),
        }))
    }

    fn begin(&self, desk: &Desk, order: Order) {
        let lane = Lane::of(&order.wish);
        self.hold(desk, &order.design);
        let mut state = lock(&self.0.state);
        state.count += 1;
        let number = state.count;
        let job = Job {
            order: Arc::new(order),
            lane,
            stage: Stage::Waiting,
            is_told: false,
            took: None,
        };
        state.jobs.insert(number, job);
        // Those that everybody knows the end of can go.
        while state.jobs.len() > KEPT
            && let Some((old, _)) = state.jobs.iter().find(|(_, job)| job.is_done())
        {
            let old = *old;
            state.jobs.remove(&old);
        }
        if state.working[lane as usize] < lane.most() {
            state.working[lane as usize] += 1;
            drop(state);
            let (own, desk) = (self.clone(), desk.clone());
            let thread = thread::Builder::new().name("easel".to_owned());
            if thread.spawn(move || own.work(&desk, lane)).is_err() {
                // Whoever works in this lane next takes it.
                lock(&self.0.state).working[lane as usize] -= 1;
            }
        }
    }

    /// Does the jobs of a lane until there are none.
    fn work(&self, desk: &Desk, lane: Lane) {
        while let Some((number, order)) = self.next(lane) {
            let done = catch_unwind(AssertUnwindSafe(|| self.carry_out(desk, number, &order)));
            let ended = done.unwrap_or_else(|panic| {
                Ended::failed(&order, &format!("Zoba made a mistake, {}", words(&*panic)))
            });
            let mut state = lock(&self.0.state);
            if let Some(made) = ended.made {
                state.unwanted.push_back((Arc::clone(&order), made));
                if state.unwanted.len() > KEPT / 10 {
                    state.unwanted.pop_front();
                }
            }
            if let Some(job) = state.jobs.get_mut(&number) {
                job.is_told = ended.lines.is_empty();
                job.stage = Stage::Done(ended.lines);
            }
            drop(state);
            self.let_go(desk, &order.design);
            self.0.changed.notify_all();
        }
    }

    /// The next job of a lane. Without one, whoever asks is done.
    fn next(&self, lane: Lane) -> Option<(u64, Arc<Order>)> {
        let mut state = lock(&self.0.state);
        let mut jobs = state.jobs.iter_mut();
        let next = jobs.find(|(_, job)| job.lane == lane && matches!(job.stage, Stage::Waiting));
        let Some((number, job)) = next.filter(|_| !self.is_stopping()) else {
            state.working[lane as usize] -= 1;
            return None;
        };
        job.stage = Stage::Working;
        Some((*number, Arc::clone(&job.order)))
    }

    fn carry_out(&self, desk: &Desk, number: u64, order: &Order) -> Ended {
        // Somebody may have changed their mind while it waited.
        if !land::is_wanted(order) {
            return Ended {
                lines: Vec::new(),
                made: None,
            };
        }
        match self.make(desk, number, order) {
            Ok(made) => match land::land(self, desk, order, &made) {
                Ok(lines) if lines.is_empty() => Ended {
                    lines,
                    made: Some(made),
                },
                Ok(lines) => Ended { lines, made: None },
                Err(why) => Ended::failed(order, &why),
            },
            Err(why) => {
                land::take_away(order);
                Ended::failed(order, &why)
            }
        }
    }

    fn is_stopping(&self) -> bool {
        self.0.is_stopping.load(Ordering::Relaxed)
    }

    /// Keeps a design open. Its last tab may be closed before its pictures are
    /// there.
    fn hold(&self, desk: &Desk, design: &Design) {
        let mut state = lock(&self.0.state);
        if let Some((_, count)) = state.held.iter_mut().find(|(own, _)| own == design) {
            *count += 1;
            return;
        }
        state.held.push((design.clone(), 1));
        drop(state);
        // Without its file there is nothing to keep open.
        drop(desk.engine().open(&design.path(), &holder()));
    }

    fn let_go(&self, desk: &Desk, design: &Design) {
        let mut state = lock(&self.0.state);
        let Some(at) = state.held.iter().position(|(own, _)| own == design) else {
            return;
        };
        state.held[at].1 -= 1;
        if state.held[at].1 > 0 {
            return;
        }
        state.held.remove(at);
        drop(state);
        // When it can't be saved, whoever looks at it hears of that.
        drop(desk.engine().close(design, &holder()));
    }

    /// Puts what was made into a design that wants it after all, because
    /// somebody took back that they took it back.
    pub(crate) fn look_again(&self, desk: &Desk, design: &Design) {
        let mut state = lock(&self.0.state);
        if state.unwanted.is_empty() {
            return;
        }
        let all = std::mem::take(&mut state.unwanted);
        drop(state);
        let is_wanted = |order: &Order| order.design == *design && land::is_wanted(order);
        let (now, later): (VecDeque<_>, _) = all.into_iter().partition(|(own, _)| is_wanted(own));
        lock(&self.0.state).unwanted.extend(later);
        for (order, made) in now {
            let (own, desk) = (self.clone(), desk.clone());
            // Whoever tells of a change can't make one.
            let thread = thread::Builder::new().name("easel".to_owned());
            drop(thread.spawn(move || {
                drop(land::land(&own, &desk, &order, &made));
            }));
        }
    }

    /// Whether anything is being made.
    #[must_use]
    pub fn is_busy(&self) -> bool {
        lock(&self.0.state).jobs.values().any(|job| !job.is_done())
    }

    /// The stand-ins in a design whose pictures are still being made, each
    /// with what it will be.
    #[must_use]
    pub fn under_way(&self, design: &Design) -> Vec<(AssetId, String)> {
        let state = lock(&self.0.state);
        let jobs = state.jobs.values();
        let jobs = jobs.filter(|job| !job.is_done() && job.order.design == *design);
        let each = jobs.flat_map(|job| {
            let wish = &job.order.wish;
            let stand_ins = job.order.stand_ins.iter().enumerate();
            stand_ins.map(|(it, (id, _))| (id.clone(), wish.title(it)))
        });
        each.collect()
    }

    /// Waits until the pictures for some stand-ins are there, or it is clear
    /// that they won't be. `quick` doesn't wait for a painter, who takes a
    /// minute or more.
    pub fn wait(&self, design: &Design, stand_ins: &[AssetId], quick: bool, most: Duration) {
        let is_left = |state: &mut State| {
            let mut jobs = state.jobs.values().filter(|job| {
                let mut own = job.order.stand_ins.iter();
                !job.is_done()
                    && job.order.design == *design
                    && own.any(|(id, _)| stand_ins.contains(id))
            });
            !self.is_stopping() && jobs.any(|job| !(quick && job.lane == Lane::Painter))
        };
        let state = lock(&self.0.state);
        let waited = self.0.changed.wait_timeout_while(state, most, is_left);
        drop(waited.unwrap_or_else(PoisonError::into_inner));
    }

    /// How the pictures somebody wanted for a design turned out, since they
    /// last asked.
    #[must_use]
    pub fn news(&self, by: &Author, design: &Design) -> Vec<String> {
        let mut state = lock(&self.0.state);
        let mut lines = Vec::new();
        for job in state.jobs.values_mut() {
            if let Stage::Done(own) = &job.stage
                && !job.is_told
                && job.order.by == *by
                && job.order.design == *design
            {
                lines.extend(own.iter().cloned());
                job.is_told = true;
            }
        }
        lines
    }

    /// What became of a stand-in.
    #[must_use]
    pub fn became(&self, stand_in: &AssetId) -> Option<AssetId> {
        let state = lock(&self.0.state);
        let mut landed = state.landed.iter().rev();
        let found = landed.find(|(old, _)| old == stand_in);
        found.map(|(_, new)| new.clone())
    }

    fn note(&self, stand_in: &AssetId, new: &AssetId) {
        let mut state = lock(&self.0.state);
        state.landed.push_back((stand_in.clone(), new.clone()));
        if state.landed.len() > KEPT {
            state.landed.pop_front();
        }
    }

    /// Stops everything. Pictures that aren't there by then never come.
    pub fn stop(&self) {
        self.0.is_stopping.store(true, Ordering::Relaxed);
        self.0.changed.notify_all();
        let state = lock(&self.0.state);
        let is_working = |state: &mut State| {
            let mut jobs = state.jobs.values();
            jobs.any(|job| matches!(job.stage, Stage::Working))
        };
        let waited = self
            .0
            .changed
            .wait_timeout_while(state, TO_STOP, is_working);
        drop(waited.unwrap_or_else(PoisonError::into_inner));
    }
}

/// What a panic says.
fn words(panic: &(dyn Any + Send)) -> &str {
    let text = panic.downcast_ref::<String>().map(String::as_str);
    text.or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or("which it can't explain")
}

#[cfg(test)]
#[path = "easel_tests.rs"]
mod tests;
