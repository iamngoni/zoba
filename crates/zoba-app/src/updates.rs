//
//  Zoba
//  updates.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Newer versions of Zoba: when to look for one, how far it has come, and when
//! it takes the place of this one.
//!
//! Zoba looks once a day, and fetches what is newer while somebody works. It
//! goes in when they press the button for that, or when they leave Zoba. How any
//! of this is done is up to `zoba-update`.

use std::{
    ops::ControlFlow,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use futures::{StreamExt as _, channel::mpsc::unbounded};
use gpui_kit::{App, AsyncApp, Global, Task};
use serde::{Deserialize, Serialize};
use zoba_mcp::Desk;
use zoba_update::{CantUpdate, Newer, News, Progress, Ready, Stuck, Updates, Version, own_news};

use crate::{
    app::{system, with_window},
    settings,
};

/// How long it takes until Zoba looks again, in milliseconds.
const A_DAY: i64 = 86_400_000;
/// The same after that went wrong.
const AN_HOUR: i64 = 3_600_000;

/// When Zoba looks for newer versions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum When {
    /// Once a day.
    #[default]
    ByItself,
    /// Only when somebody wants to know.
    Asked,
}

impl When {
    /// All of them.
    pub const ALL: [Self; 2] = [Self::ByItself, Self::Asked];

    /// What it is called.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::ByItself => "By itself",
            Self::Asked => "Only when I ask",
        }
    }
}

/// What is kept about them until the next time.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// When Zoba looks for them.
    pub when: When,
    /// When that went well the last time, in milliseconds since 1970.
    pub looked: Option<i64>,
    /// The version that ran here last.
    pub ran: Option<String>,
    /// The version that somebody knows they have to get themselves.
    pub told: Option<String>,
}

/// What is known about newer versions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Known {
    /// Nobody has looked yet.
    #[default]
    Nothing,
    /// Zoba is looking.
    Looking,
    /// This one is the newest.
    Newest,
    /// One is on its way, and so many percent of it are here.
    Arriving(Version, u8),
    /// One is here, and goes in when somebody leaves this one.
    Ready(Version),
    /// There is one that can't take the place of this one by itself, and why.
    ByHand(Version, String),
    /// One is taking the place of this one.
    Coming(Version),
    /// It isn't known which one is the newest, and why.
    Unknown(String),
    /// One didn't come, or couldn't go in, and why.
    Failed(Version, String),
}

impl Known {
    /// The newer version there is, if there is one.
    #[must_use]
    pub const fn newer(&self) -> Option<Version> {
        match self {
            Self::Arriving(version, _)
            | Self::Ready(version)
            | Self::ByHand(version, _)
            | Self::Coming(version)
            | Self::Failed(version, _) => Some(*version),
            Self::Nothing | Self::Looking | Self::Newest | Self::Unknown(_) => None,
        }
    }
}

/// Everything about newer versions. Whoever shows any of it watches this.
#[derive(Debug)]
pub struct Updater {
    desk: Desk,
    /// What finds them, once it is clear how this one got here.
    updates: Option<Updates>,
    known: Known,
    /// What the newest one says is new in it and in those before it.
    news: Vec<News>,
    ready: Option<Ready>,
    work: Option<Work>,
    /// Whether somebody asked for what goes on, or for what is ready.
    is_asked: bool,
    /// Whether something of a newer one arrived before this one was started.
    has_begun: bool,
    /// When it went wrong the last time.
    failed: Option<i64>,
}

impl Global for Updater {}

/// Something that goes on. It stops when nobody has this any more.
#[derive(Debug)]
struct Work {
    stop: Arc<AtomicBool>,
    _task: Task<()>,
}

impl Drop for Work {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Updater {
    /// Whether it is time to look.
    fn is_due(&self, kept: &Kept) -> bool {
        let Some(updates) = &self.updates else {
            return false;
        };
        if self.work.is_some() || kept.when == When::Asked || updates.is_own_build() {
            return false;
        }
        let now = self.desk.engine().now();
        // A clock can go back too.
        let is_over = |since: i64, long| !(0..long).contains(&(now - since));
        match self.failed {
            Some(failed) => is_over(failed, AN_HOUR),
            None => self.has_begun || kept.looked.is_none_or(|looked| is_over(looked, A_DAY)),
        }
    }
}

/// What is known by now. Without a window there is nothing to know.
#[must_use]
pub fn known(cx: &App) -> Known {
    cx.try_global::<Updater>()
        .map_or_default(|own| own.known.clone())
}

/// What is new, the newest version first: in this Zoba, and in a newer one when
/// there is one that says so.
#[must_use]
pub fn news(cx: &App) -> Vec<News> {
    let own = cx.try_global::<Updater>();
    let newer = own.filter(|own| {
        own.known
            .newer()
            .is_some_and(|version| has(&own.news, version))
    });
    newer.map_or_else(own_news, |own| own.news.clone())
}

fn has(news: &[News], version: Version) -> bool {
    news.iter().any(|own| own.version == version)
}

/// Whether Zoba can look by itself at all.
#[must_use]
pub fn is_own_build(cx: &App) -> bool {
    let own = cx.try_global::<Updater>();
    let updates = own.and_then(|own| own.updates.as_ref());
    updates.is_none_or(Updates::is_own_build)
}

/// Finds out how this Zoba got here, which takes a moment, and throws away what
/// the last update has left. Then it looks, when it is time to.
pub fn start(desk: &Desk, cx: &mut App) {
    let data = desk.engine().places().data.clone();
    begin(desk, move || Updates::here(&data), cx);
}

/// The same with anything that finds newer versions.
pub(crate) fn begin(desk: &Desk, here: impl FnOnce() -> Updates + Send + 'static, cx: &mut App) {
    cx.set_global(Updater {
        desk: desk.clone(),
        updates: None,
        known: Known::Nothing,
        news: Vec::new(),
        ready: None,
        work: None,
        is_asked: false,
        has_begun: false,
        failed: None,
    });
    let found = apart(
        move || {
            let updates = here();
            updates.tidy();
            let has_begun = updates.has_begun();
            (updates, has_begun)
        },
        cx,
    );
    cx.spawn(async move |cx| {
        let (updates, has_begun) = found.await;
        cx.update(|cx| {
            let own = cx.global_mut::<Updater>();
            own.updates = Some(updates);
            own.has_begun = has_begun;
            if own.known == Known::Looking {
                // Somebody couldn't wait.
                look(cx);
            } else {
                tick(cx);
            }
        });
    })
    .detach();
}

/// Does something that takes long on a thread of its own, so that nothing else
/// has to wait for it.
fn apart<R: Send + Sync + 'static>(work: impl FnOnce() -> R + Send + 'static, cx: &App) -> Task<R> {
    let all = cx.background_executor().scheduler_executor();
    all.spawn_dedicated(move |_| async move { work() })
}

/// Looks for a newer version when it is time to. This is called again and again.
pub fn tick(cx: &mut App) {
    let Some(own) = cx.try_global::<Updater>() else {
        return;
    };
    if own.is_due(&settings::of(cx).updates) {
        cx.global_mut::<Updater>().is_asked = false;
        look(cx);
    }
}

/// Looks for a newer version because somebody wants to know, and fetches it.
pub fn ask(cx: &mut App) {
    if !cx.has_global::<Updater>() {
        return;
    }
    let own = cx.global_mut::<Updater>();
    // Then there is something to see already.
    if own.ready.is_none() && own.work.is_none() {
        own.is_asked = true;
        own.known = Known::Looking;
        look(cx);
    }
}

/// Decides when Zoba looks. What came by itself goes again when somebody doesn't
/// want that any more.
pub fn decide(when: When, cx: &mut App) {
    settings::change(cx, |kept| kept.updates.when = when);
    if !cx.has_global::<Updater>() {
        return;
    }
    let own = cx.global_mut::<Updater>();
    if when == When::Asked && !own.is_asked {
        own.work = None;
        own.ready = None;
        own.known = Known::Nothing;
    }
    tick(cx);
}

/// Somebody has seen what is known. Nobody has to tell them again.
pub fn seen(cx: &mut App) {
    if let Known::ByHand(version, _) = known(cx) {
        settings::change(cx, |kept| kept.updates.told = Some(version.to_string()));
    }
}

/// Gets going, once it is clear how this Zoba got here.
fn look(cx: &mut App) {
    let Some(updates) = cx.global::<Updater>().updates.clone() else {
        return;
    };
    let stop = Arc::new(AtomicBool::new(false));
    let own = Arc::clone(&stop);
    let task = cx.spawn(async move |cx| {
        let done = fetch(updates, own, cx).await;
        cx.update(|cx| end(done, cx));
    });
    cx.global_mut::<Updater>().work = Some(Work { stop, _task: task });
}

/// What can go wrong on the way, and with which version, if that is known.
type Wrong = (Option<Version>, CantUpdate);

/// Finds out which version is the newest, and gets it ready.
async fn fetch(updates: Updates, stop: Arc<AtomicBool>, cx: &mut AsyncApp) -> Result<Known, Wrong> {
    let own = updates.clone();
    let newer = cx.update(|cx| apart(move || own.look(), cx)).await;
    let newer = newer.map_err(|why| (None, why))?;
    let Some(newer) = newer else {
        // What was ready may have been withdrawn.
        cx.update(|cx| cx.global_mut::<Updater>().ready = None);
        return Ok(Known::Newest);
    };
    let version = newer.version();
    let (is_here, is_asked) = cx.update(|cx| {
        let own = cx.global_mut::<Updater>();
        own.news = newer.news().to_vec();
        // One that isn't the newest any more makes room.
        own.ready = own.ready.take().filter(|own| own.version() == version);
        (own.ready.is_some(), own.is_asked)
    });
    if is_here {
        return Ok(Known::Ready(version));
    }
    let before = (!is_asked).then(|| updates.refused(&newer)).flatten();
    if let Some(why) = newer.stuck().cloned().or(before) {
        return Ok(Known::ByHand(version, why.to_string()));
    }
    match arrive(updates, newer, stop, cx).await {
        Ok(ready) => {
            cx.update(|cx| cx.global_mut::<Updater>().ready = Some(ready));
            Ok(Known::Ready(version))
        }
        Err(CantUpdate::Unfit(why)) => {
            let why = Stuck::Unfit(version, why);
            Ok(Known::ByHand(version, why.to_string()))
        }
        Err(why) => Err((Some(version), why)),
    }
}

/// Fetches a version, and says how far it is all the while.
async fn arrive(
    updates: Updates,
    newer: Newer,
    stop: Arc<AtomicBool>,
    cx: &mut AsyncApp,
) -> Result<Ready, CantUpdate> {
    let version = newer.version();
    let (tell, mut told) = unbounded();
    let mut last = 0;
    let hear = move |now: Progress| {
        let share = now.percent().unwrap_or(0);
        if share != last {
            last = share;
            drop(tell.unbounded_send(share));
        }
        if stop.load(Ordering::Relaxed) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    };
    let ready = cx.update(|cx| {
        cx.global_mut::<Updater>().known = Known::Arriving(version, 0);
        let mut hear = hear;
        apart(move || updates.prepare(&newer, &mut hear), cx)
    });
    while let Some(share) = told.next().await {
        cx.update(|cx| cx.global_mut::<Updater>().known = Known::Arriving(version, share));
    }
    ready.await
}

/// It is over, for now.
fn end(done: Result<Known, Wrong>, cx: &mut App) {
    let own = cx.global_mut::<Updater>();
    own.work = None;
    let now = own.desk.engine().now();
    match done {
        Ok(known) => {
            own.known = known;
            own.failed = None;
            own.has_begun = false;
            settings::change(cx, |kept| kept.updates.looked = Some(now));
        }
        Err((version, why)) => {
            own.failed = Some(now);
            own.known = match (&own.known, version) {
                // That is still so.
                (known @ (Known::Ready(_) | Known::ByHand(..)), None) => known.clone(),
                (_, Some(version)) => Known::Failed(version, words(&why)),
                (_, None) => Known::Unknown(words(&why)),
            };
        }
    }
}

/// What went wrong, for somebody who can't do much about most of it.
fn words(why: &CantUpdate) -> String {
    match why {
        CantUpdate::Unreachable(_) => {
            "GitHub can't be reached. Is this computer online?".to_owned()
        }
        why => why.to_string(),
    }
}

/// Has the newer version take the place of this one, and starts it.
pub fn restart(cx: &mut App) {
    if !cx.has_global::<Updater>() {
        return;
    }
    let own = cx.global_mut::<Updater>();
    let Some(ready) = own.ready.take() else {
        return;
    };
    let version = ready.version();
    own.is_asked = true;
    own.known = Known::Coming(version);
    let put = apart(move || ready.put(), cx);
    let task = cx.spawn(async move |cx| {
        let done = put.await;
        cx.update(|cx| match done {
            Ok(app) => {
                cx.set_restart_path(app);
                // It opens again what is open now.
                cx.set_restart_arguments(Vec::new());
                cx.restart();
            }
            Err(why) => end(Err((Some(version), why)), cx),
        });
    });
    // Nothing can stop this one half way.
    cx.global_mut::<Updater>().work = Some(Work {
        stop: Arc::default(),
        _task: task,
    });
}

/// Puts what is ready in the place of this Zoba, which ends right after.
pub fn leave(cx: &mut App) {
    if !cx.has_global::<Updater>() {
        return;
    }
    let own = cx.global_mut::<Updater>();
    own.work = None;
    let ready = own.ready.take();
    if let Some(ready) = ready.filter(|_| system::has_a_moment(cx)) {
        // When it goes wrong, this one is still there, and the next time says
        // why.
        drop(ready.put());
    }
}

/// Says so when this Zoba is newer than the one that ran here before. Where nobody
/// sees the window, they hear of it the next time.
pub fn greet(is_seen: bool, cx: &mut App) {
    if is_newer_than_before(is_seen, cx) {
        with_window(cx, crate::window::Shell::open_news);
    }
}

/// Whether there is something to say, which is only so once.
pub(crate) fn is_newer_than_before(is_seen: bool, cx: &mut App) -> bool {
    let own = Version::OWN;
    let before = settings::of(cx).updates.ran;
    let before = before.as_deref().and_then(Version::read);
    let is_newer = before.is_some_and(|before| before < own);
    if is_seen || !is_newer {
        settings::change(cx, |kept| kept.updates.ran = Some(own.to_string()));
    }
    is_seen && is_newer
}

/// Has everybody believe something, for pictures of it.
#[cfg(test)]
pub(crate) fn pretend(known: Known, cx: &mut App) {
    cx.global_mut::<Updater>().known = known;
}

#[cfg(test)]
#[path = "updates_tests.rs"]
mod tests;
