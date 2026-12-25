//
//  Zoba
//  updates_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use gpui_kit::TestAppContext;
use zoba_update::testing::Stage;

use super::*;
use crate::testing::Room;

/// A Zoba without a window, and a place that publishes newer ones.
struct Run<'a> {
    cx: &'a mut TestAppContext,
    room: Room,
    stage: Stage,
}

impl<'a> Run<'a> {
    fn new(cx: &'a mut TestAppContext) -> Self {
        let room = Room::new();
        let stage = Stage::new(&room.folder.join("stage"));
        cx.update(|cx| settings::open(room.folder.join("settings.json"), cx));
        Self { cx, room, stage }
    }

    /// Starts Zoba, or starts it once more.
    fn start(&mut self) {
        let updates = self.stage.updates();
        self.start_with(updates);
    }

    fn start_with(&mut self, updates: Updates) {
        let desk = self.room.desk.clone();
        self.cx.update(|cx| begin(&desk, move || updates, cx));
        self.cx.run_until_parked();
    }

    /// Lets some time go by.
    fn wait(&mut self, milliseconds: i64) {
        self.room.clock.advance(milliseconds);
        self.update(tick);
    }

    fn update<R>(&mut self, work: impl FnOnce(&mut App) -> R) -> R {
        let done = self.cx.update(work);
        self.cx.run_until_parked();
        done
    }

    fn known(&mut self) -> Known {
        self.cx.update(|cx| known(cx))
    }

    fn kept(&mut self) -> Kept {
        self.cx.update(|cx| settings::of(cx).updates)
    }

    /// What was asked for since the last time, by name.
    fn asked(&self) -> Vec<String> {
        let all = self.stage.site.asked();
        let name = |own: &String| own.rsplit('/').next().unwrap_or_default().to_owned();
        all.iter().map(name).collect()
    }

    /// Whether anybody has looked since the last time.
    fn has_looked(&self) -> bool {
        self.asked().iter().any(|own| own == "SHA256SUMS")
    }
}

fn version(words: &str) -> Version {
    Version::read(words).unwrap()
}

/// This one, as it is published.
fn publish_own(stage: &Stage) {
    stage.publish(&Version::OWN.to_string(), "the old one");
}

#[gpui_kit::test]
fn it_looks_once_a_day(cx: &mut TestAppContext) {
    let mut run = Run::new(cx);
    publish_own(&run.stage);
    run.start();
    assert_eq!(run.known(), Known::Newest);
    assert!(run.has_looked());
    let looked = run.kept().looked;
    assert_eq!(looked, Some(run.room.clock.now()));
    run.wait(A_DAY - 1);
    assert!(!run.has_looked());
    run.wait(1);
    assert!(run.has_looked());
    // Nor does it look again only because it was started again.
    run.wait(A_DAY / 2);
    run.start();
    assert!(!run.has_looked());
    assert_eq!(run.known(), Known::Nothing);
    // Somebody has set the clock back.
    run.wait(-A_DAY);
    assert!(run.has_looked());
}

#[gpui_kit::test]
fn it_tries_again_an_hour_after_it_went_wrong(cx: &mut TestAppContext) {
    let mut run = Run::new(cx);
    // Nothing was ever published there.
    run.start();
    assert!(matches!(run.known(), Known::Unknown(why) if why == "GitHub answered with 404"));
    assert_eq!(run.kept().looked, None);
    drop(run.asked());
    run.wait(AN_HOUR - 1);
    assert!(!run.has_looked());
    publish_own(&run.stage);
    run.wait(1);
    assert_eq!(run.known(), Known::Newest);
}

#[gpui_kit::test]
fn a_newer_one_arrives_and_waits(cx: &mut TestAppContext) {
    let mut run = Run::new(cx);
    run.stage.publish("90.0.0", "the new one");
    run.start();
    assert_eq!(run.known(), Known::Ready(version("90.0.0")));
    assert_eq!(run.asked().len(), 3);
    assert_eq!(run.stage.installed(), "the old one");
    // The next day it is still the newest, and isn't fetched again.
    run.wait(A_DAY);
    assert_eq!(run.known(), Known::Ready(version("90.0.0")));
    assert_eq!(run.asked(), ["SHA256SUMS", "SHA256SUMS.sig"]);
    // Asking changes nothing either.
    run.update(ask);
    assert!(run.asked().is_empty());
    // Without a network it is still there.
    let site = run.stage.site.clone();
    site.take_away("90.0.0", "SHA256SUMS");
    run.wait(A_DAY);
    assert!(run.has_looked());
    assert_eq!(run.known(), Known::Ready(version("90.0.0")));
    // Then an even newer one comes.
    run.stage.publish("90.0.1", "the newest one");
    run.wait(AN_HOUR);
    assert_eq!(run.known(), Known::Ready(version("90.0.1")));
    run.update(leave);
    assert_eq!(run.stage.installed(), "the newest one");
}

#[gpui_kit::test]
fn one_that_was_withdrawn_stays_out(cx: &mut TestAppContext) {
    let mut run = Run::new(cx);
    run.stage.publish("90.0.0", "a bad one");
    run.start();
    assert_eq!(run.known(), Known::Ready(version("90.0.0")));
    publish_own(&run.stage);
    run.wait(A_DAY);
    assert_eq!(run.known(), Known::Newest);
    run.update(leave);
    assert_eq!(run.stage.installed(), "the old one");
}

#[gpui_kit::test]
fn it_goes_on_with_what_has_begun(cx: &mut TestAppContext) {
    let mut run = Run::new(cx);
    run.stage.publish("90.0.0", "the new one");
    run.start();
    assert_eq!(run.known(), Known::Ready(version("90.0.0")));
    drop(run.asked());
    // Zoba was killed, and is started again a minute later.
    run.wait(60_000);
    run.start();
    assert_eq!(run.known(), Known::Ready(version("90.0.0")));
    assert_eq!(run.asked(), ["SHA256SUMS", "SHA256SUMS.sig"]);
}

#[gpui_kit::test]
fn somebody_can_keep_it_from_looking(cx: &mut TestAppContext) {
    let mut run = Run::new(cx);
    run.update(|cx| decide(When::Asked, cx));
    run.stage.publish("90.0.0", "the new one");
    run.start();
    run.wait(9 * A_DAY);
    assert!(!run.has_looked());
    assert_eq!(run.known(), Known::Nothing);
    // Whoever asks gets it, and it goes in when they leave.
    run.update(ask);
    assert_eq!(run.known(), Known::Ready(version("90.0.0")));
    run.update(|cx| decide(When::Asked, cx));
    assert_eq!(run.known(), Known::Ready(version("90.0.0")));
    run.update(leave);
    assert_eq!(run.stage.installed(), "the new one");
}

#[gpui_kit::test]
fn what_came_by_itself_goes_when_nobody_wants_that(cx: &mut TestAppContext) {
    let mut run = Run::new(cx);
    run.stage.publish("90.0.0", "the new one");
    run.start();
    assert_eq!(run.known(), Known::Ready(version("90.0.0")));
    run.update(|cx| decide(When::Asked, cx));
    assert_eq!(run.known(), Known::Nothing);
    run.update(leave);
    assert_eq!(run.stage.installed(), "the old one");
    // Then somebody wants it after all, and looks at once.
    run.wait(A_DAY);
    run.update(|cx| decide(When::ByItself, cx));
    assert_eq!(run.known(), Known::Ready(version("90.0.0")));
}

#[gpui_kit::test]
fn it_says_how_far_it_is(cx: &mut TestAppContext) {
    let mut run = Run::new(cx);
    run.stage.publish("90.0.0", &"the new one".repeat(100_000));
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let own = std::rc::Rc::clone(&seen);
    let _watch = run
        .cx
        .update(|cx| cx.observe_global::<Updater>(move |cx| own.borrow_mut().push(known(cx))));
    run.start();
    let seen = seen.borrow();
    let shares: Vec<_> = seen
        .iter()
        .filter_map(|own| match own {
            Known::Arriving(_, share) => Some(*share),
            _ => None,
        })
        .collect();
    assert_eq!(shares.first(), Some(&0));
    assert_eq!(shares.last(), Some(&100));
    assert!(shares.is_sorted(), "{shares:?}");
    assert_eq!(seen.last(), Some(&Known::Ready(version("90.0.0"))));
}

#[gpui_kit::test]
fn one_that_doesnt_work_here_is_only_tried_again_when_asked(cx: &mut TestAppContext) {
    let mut run = Run::new(cx);
    run.stage
        .publish("90.0.0", "wrong: it needs a newer computer");
    run.start();
    let by_hand = Known::ByHand(
        version("90.0.0"),
        "Zoba 90.0.0 doesn't work here: it needs a newer computer".to_owned(),
    );
    assert_eq!(run.known(), by_hand);
    assert_eq!(run.asked().len(), 3);
    run.wait(A_DAY);
    assert_eq!(run.known(), by_hand);
    assert_eq!(run.asked().len(), 2);
    run.update(ask);
    assert_eq!(run.asked().len(), 3);
    assert_eq!(run.known(), by_hand);
}

#[gpui_kit::test]
fn one_that_cant_go_in_by_itself_is_told_of_once(cx: &mut TestAppContext) {
    let mut run = Run::new(cx);
    run.stage.publish("90.0.0", "the new one");
    let stuck = run.stage.stuck(Stuck::NotMoved);
    run.start_with(stuck);
    let known = run.known();
    assert!(matches!(&known, Known::ByHand(_, why) if why.contains("Applications")));
    assert_eq!(run.kept().told, None);
    run.update(seen);
    assert_eq!(run.kept().told.as_deref(), Some("90.0.0"));
    // It is still known when GitHub can't be asked for a while.
    run.stage.site.take_away("90.0.0", "SHA256SUMS");
    run.wait(A_DAY);
    assert_eq!(run.known(), known);
    run.update(leave);
    assert_eq!(run.stage.installed(), "the old one");
}

#[gpui_kit::test]
fn one_that_somebody_built_only_looks_when_asked(cx: &mut TestAppContext) {
    let mut run = Run::new(cx);
    run.stage.publish("90.0.0", "the new one");
    assert!(run.update(|cx| is_own_build(cx)), "nobody knows yet");
    let own = run.stage.stuck(Stuck::OwnBuild);
    run.start_with(own);
    assert!(run.update(|cx| is_own_build(cx)));
    run.wait(9 * A_DAY);
    assert!(!run.has_looked());
    run.update(ask);
    assert!(matches!(run.known(), Known::ByHand(own, _) if own == version("90.0.0")));
}

#[gpui_kit::test]
fn somebody_can_ask_before_it_is_clear_how_zoba_got_here(cx: &mut TestAppContext) {
    let mut run = Run::new(cx);
    publish_own(&run.stage);
    run.update(|cx| decide(When::Asked, cx));
    let (desk, updates) = (run.room.desk.clone(), run.stage.updates());
    run.cx.update(|cx| {
        begin(&desk, move || updates, cx);
        ask(cx);
        assert_eq!(known(cx), Known::Looking);
    });
    run.cx.run_until_parked();
    assert_eq!(run.known(), Known::Newest);
}

#[gpui_kit::test]
fn a_restart_starts_the_newer_one(cx: &mut TestAppContext) {
    let mut run = Run::new(cx);
    run.stage.publish("90.0.0", "the new one");
    run.start();
    let mut started = run.cx.expect_restart();
    run.cx.update(restart);
    assert_eq!(run.known(), Known::Coming(version("90.0.0")));
    run.cx.run_until_parked();
    let (app, with) = started.try_recv().unwrap().unwrap();
    assert_eq!(app, Some(run.stage.app()));
    assert!(with.is_empty());
    assert_eq!(run.stage.installed(), "the new one");
}

#[gpui_kit::test]
fn a_restart_that_goes_wrong_changes_nothing(cx: &mut TestAppContext) {
    let mut run = Run::new(cx);
    run.stage.publish("90.0.0", "stuck: somebody sits on it");
    run.start();
    let mut started = run.cx.expect_restart();
    run.update(restart);
    let failed = Known::Failed(version("90.0.0"), "somebody sits on it".to_owned());
    assert_eq!(run.known(), failed);
    assert_eq!(started.try_recv().unwrap(), None);
    assert_eq!(run.stage.installed(), "the old one");
    // There is nothing to restart with any more, until somebody tries again.
    run.update(restart);
    assert_eq!(run.known(), failed);
    run.update(ask);
    assert_eq!(run.known(), Known::Ready(version("90.0.0")));
}

#[gpui_kit::test]
fn nothing_happens_where_nobody_looks(cx: &mut TestAppContext) {
    let room = Room::new();
    cx.update(|cx| {
        settings::open(room.folder.join("settings.json"), cx);
        for work in [tick, ask, seen, restart, leave] {
            work(cx);
        }
        decide(When::Asked, cx);
        assert_eq!(known(cx), Known::Nothing);
    });
    cx.run_until_parked();
}

#[test]
fn what_is_kept_is_read_again() {
    let own = Kept {
        when: When::Asked,
        looked: Some(1_800_000_000_000),
        ran: Some("0.2.0".to_owned()),
        told: None,
    };
    let text = serde_json::to_string(&own).unwrap();
    assert!(text.contains(r#""when":"asked""#), "{text}");
    assert_eq!(serde_json::from_str::<Kept>(&text).unwrap(), own);
    assert_eq!(serde_json::from_str::<Kept>("{}").unwrap(), Kept::default());
}
