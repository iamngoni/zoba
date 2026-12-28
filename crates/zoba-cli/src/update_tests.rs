//
//  Zoba
//  update_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use zoba_mcp::Desk;
use zoba_update::testing::{Mishap, Stage};
use zoba_view::Studio;

use super::*;

/// A Zoba that is at work in a folder.
fn zoba(places: &Places) -> (Desk, Door) {
    // A program that another test starts right now holds on to what the last one
    // here had open, for an instant.
    let until = Instant::now() + Duration::from_secs(5);
    let engine = loop {
        match Engine::start(places.clone(), Clock::default()) {
            Err(EngineError::Running) if Instant::now() < until => {
                thread::sleep(Duration::from_millis(20));
            }
            done => break done.unwrap(),
        }
    };
    let studio = Studio::open(places.fonts()).unwrap();
    let desk = Desk::new(engine, studio);
    let door = Door::open(&desk, places).unwrap();
    (desk, door)
}

/// How the command ends, and what it says before that.
fn told(
    updates: &Updates,
    places: &Places,
    only_looks: bool,
) -> (Result<ExitCode, String>, String) {
    let mut out = Vec::new();
    let end = bring(updates, places, only_looks, &mut out);
    (end, String::from_utf8(out).unwrap())
}

/// What it says first when Zoba 9.0.0 is out.
fn is_out() -> String {
    format!("Zoba 9.0.0 is out, and this is {}\n", Version::OWN)
}

#[test]
fn a_newer_one_takes_the_place_of_this_one() {
    let home = tempfile::tempdir().unwrap();
    let places = Places::in_home(home.path());
    let stage = Stage::new(&home.path().join("there"));
    stage.publish("9.0.0", "the new one");
    let updates = stage.updates();
    // First only to know.
    let (end, words) = told(&updates, &places, true);
    assert_eq!((end, words), (Ok(ExitCode::SUCCESS), is_out()));
    assert_eq!(stage.installed(), "the old one");
    let (end, words) = told(&updates, &places, false);
    assert_eq!(end, Ok(ExitCode::SUCCESS));
    assert_eq!(words, is_out() + "Zoba is 9.0.0 now\n");
    assert_eq!(stage.installed(), "the new one");
    // Whoever comes next can work.
    drop(Engine::start(places, Clock::default()).unwrap());
}

#[test]
fn it_says_what_is_new_since_this_one() {
    let home = tempfile::tempdir().unwrap();
    let places = Places::in_home(home.path());
    let stage = Stage::new(&home.path().join("there"));
    let news = format!(
        r#"[{{"version": "9.0.0", "about": "Much is new.",
              "new": [{{"title": "Wings", "words": "It flies."}}],
              "know": [{{"title": "Wind", "words": "It needs some."}}]}},
            {{"version": "8.0.0", "about": "A little."}},
            {{"version": "{}", "about": "Known already."}}]"#,
        Version::OWN
    );
    stage.publish_with_news("9.0.0", "the new one", &news);
    let (end, words) = told(&stage.updates(), &places, true);
    assert_eq!(end, Ok(ExitCode::SUCCESS));
    let wanted = "\nNew in 9.0.0: Much is new.\n- Wings. It flies.\n- Wind. It needs some.\n\n\
                  New in 8.0.0: A little.\n\n";
    assert_eq!(words, is_out() + wanted);
}

#[test]
fn the_newest_stays() {
    let home = tempfile::tempdir().unwrap();
    let places = Places::in_home(home.path());
    let stage = Stage::new(&home.path().join("there"));
    let own = Version::OWN.to_string();
    for version in ["0.0.1", &own] {
        stage.publish(version, "another one");
        for only_looks in [true, false] {
            let (end, words) = told(&stage.updates(), &places, only_looks);
            assert_eq!(end, Ok(ExitCode::SUCCESS));
            assert_eq!(words, format!("Zoba {own} is the newest\n"));
        }
    }
    assert_eq!(stage.installed(), "the old one");
}

#[test]
fn one_that_cannot_be_replaced_says_where_to_get_it() {
    let home = tempfile::tempdir().unwrap();
    let places = Places::in_home(home.path());
    let stage = Stage::new(&home.path().join("there"));
    stage.publish("9.0.0", "the new one");
    let updates = stage.stuck(Stuck::OnImage);
    let wanted = is_out()
        + "It can't take the place of this one by itself: Zoba runs from its disk image. \
           Drag it to the Applications folder\nGet it from https://zoba.dev/download\n";
    let looked = told(&updates, &places, true);
    assert_eq!(looked, (Ok(ExitCode::SUCCESS), wanted.clone()));
    let tried = told(&updates, &places, false);
    assert_eq!(tried, (Ok(ExitCode::FAILURE), wanted));
}

#[test]
fn it_says_what_went_wrong() {
    let home = tempfile::tempdir().unwrap();
    let places = Places::in_home(home.path());
    let stage = Stage::new(&home.path().join("there"));
    let fails = |starts: &str| {
        let (end, _) = told(&stage.updates(), &places, false);
        let why = end.unwrap_err();
        assert!(why.starts_with(starts), "{why}");
        assert_eq!(stage.installed(), "the old one");
    };
    stage.publish("9.0.0", "stuck: no room");
    stage.site.go_wrong(&[Mishap::Refuse(404)]);
    fails("it can't tell whether there is a newer one: ");
    fails("it can't take the place of this one: ");
    stage.publish("9.0.1", "wrong: too old");
    fails("Zoba 9.0.1 doesn't work here: ");
}

#[test]
fn nothing_is_fetched_while_zoba_is_open() {
    let home = tempfile::tempdir().unwrap();
    let places = Places::in_home(home.path());
    let stage = Stage::new(&home.path().join("there"));
    stage.publish("9.0.0", "the new one");
    let (_desk, door) = zoba(&places);
    door.open_with(|_| panic!("nobody asked to see it"));
    let (end, words) = told(&stage.updates(), &places, false);
    assert!(end.unwrap_err().starts_with("Zoba is open. "));
    assert_eq!(words, is_out());
    let asked = stage.site.asked();
    assert!(
        asked.iter().all(|file| file.contains("SHA256SUMS")),
        "{asked:?}"
    );
}

#[test]
fn one_without_a_window_makes_room() {
    let home = tempfile::tempdir().unwrap();
    let places = Places::in_home(home.path());
    drop(alone(&places).unwrap());
    let own = places.clone();
    let (tell, told) = std::sync::mpsc::channel();
    let working = thread::spawn(move || {
        let (desk, door) = zoba(&own);
        tell.send(()).unwrap();
        door.wait(None);
        drop(door);
        drop(desk.engine().shut_down());
    });
    told.recv().unwrap();
    let alone = alone(&places).unwrap();
    working.join().unwrap();
    // Nobody else can come in now.
    let other = Engine::start(places, Clock::default());
    assert!(matches!(other, Err(EngineError::Running)));
    drop(alone);
}

#[test]
fn one_with_a_window_is_left_alone() {
    let home = tempfile::tempdir().unwrap();
    let places = Places::in_home(home.path());
    let (_desk, door) = zoba(&places);
    door.open_with(|_| panic!("nobody asked to see it"));
    let since = Instant::now();
    let why = alone(&places).unwrap_err();
    assert!(why.starts_with("Zoba is open. "), "{why}");
    assert!(since.elapsed() < Duration::from_secs(5));
}

#[test]
fn it_says_how_far_it_is() {
    let at = |here, all| far(Progress { here, all });
    assert_eq!(at(0, Some(31_935_560)), "Fetching it: 0% of 32 MB");
    assert_eq!(
        at(16_000_000, Some(31_935_560)),
        "Fetching it: 50% of 32 MB"
    );
    assert_eq!(
        at(31_935_560, Some(31_935_560)),
        "Fetching it: 100% of 32 MB"
    );
    assert_eq!(at(2_000_001, None), "Fetching it: 3 MB");
    assert_eq!(at(0, Some(0)), "Fetching it: 0% of 0 MB");
    let mut line = Line {
        is_seen: false,
        said: None,
    };
    let now = Progress { here: 1, all: None };
    assert!(line.tell(now).is_continue());
    assert_eq!(line.said, None);
    line.is_seen = true;
    assert!(line.tell(now).is_continue());
    assert_eq!(line.said.as_deref(), Some("Fetching it: 1 MB"));
    line.end();
}
