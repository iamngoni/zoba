//
//  Zoba
//  update_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use zoba_mcp::Desk;
use zoba_view::Studio;

use super::*;

/// A Zoba that is at work in a folder.
fn zoba(places: &Places) -> (Desk, Door) {
    let engine = Engine::start(places.clone(), Clock::default()).unwrap();
    let studio = Studio::open(places.fonts()).unwrap();
    let desk = Desk::new(engine, studio);
    let door = Door::open(&desk, places).unwrap();
    (desk, door)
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
