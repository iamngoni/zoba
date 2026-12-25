//
//  Zoba
//  relay_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for an agent's side: how it finds Zoba, starts it, and goes on when
//! it was closed in the meantime.

use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::json;
use zoba_doc::testing::map;

use super::*;
use crate::{
    Desk, Door, socket,
    testing::{HOME, Office, screen},
};

/// A Zoba that can be started and closed, and counts how often it was.
struct Zoba {
    desk: Desk,
    door: Mutex<Option<Door>>,
    started: AtomicUsize,
}

impl Zoba {
    fn new(office: &Office) -> Arc<Self> {
        office.add(HOME, &[screen()]);
        Arc::new(Self {
            desk: office.desk.clone(),
            door: Mutex::default(),
            started: AtomicUsize::new(0),
        })
    }

    fn open(&self) {
        let door = Door::open(&self.desk, self.desk.engine().places());
        *lock(&self.door) = Some(door.unwrap());
    }

    fn close(&self) {
        let door = lock(&self.door).take();
        drop(door);
    }

    fn started(&self) -> usize {
        self.started.load(Ordering::SeqCst)
    }
}

/// An agent's side that starts this Zoba. It takes a moment to open.
fn relay(office: &Office, zoba: &Arc<Zoba>) -> Relay {
    let zoba = Arc::clone(zoba);
    let places = office.desk.engine().places();
    Relay::new(places, Some(office.at("")), move || {
        zoba.started.fetch_add(1, Ordering::SeqCst);
        let zoba = Arc::clone(&zoba);
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(60));
            zoba.open();
        });
        Ok(())
    })
}

/// One that soon gives up, and has another way to start Zoba.
fn hasty(office: &Office, start: impl Fn() -> io::Result<()> + Send + Sync + 'static) -> Relay {
    let mut relay = Relay::new(office.desk.engine().places(), None, start);
    relay.patience = Duration::from_millis(80);
    relay
}

/// One that expects Zoba to be there.
fn alone(office: &Office) -> Relay {
    hasty(office, || Err(io::Error::other("it is broken")))
}

fn read(relay: &Relay) -> Result<Answer, Unheard> {
    let args = json!({"file": HOME, "layers": ["Rent"]});
    relay.call("Claude", "read", &map(&args), true)
}

fn edit(relay: &Relay, code: &str) -> Result<Answer, Unheard> {
    let args = json!({"file": HOME, "code": code});
    relay.call("Claude", "edit", &map(&args), false)
}

fn words(answer: &Answer) -> String {
    let texts = answer.parts.iter().filter_map(|part| match part {
        Said::Text(text) => Some(text.as_str()),
        Said::Picture { .. } => None,
    });
    texts.collect::<Vec<_>>().join("\n")
}

/// Something that comes in where Zoba would, and does what a test says with
/// each connection. It is given what was asked first.
fn pretend(
    office: &Office,
    welcome: &Welcome,
    serve: impl Fn(&mut Stream, usize, Call) + Send + 'static,
) {
    let path = way_in(&office.desk.engine().places().data).unwrap();
    let listener = socket::open(&path).unwrap();
    let welcome = serde_json::to_vec(welcome).unwrap();
    thread::spawn(move || {
        for at in 0..=usize::MAX {
            let mut line = listener.accept().unwrap().0;
            let mut from = BufReader::new(line.try_clone().unwrap());
            let _: Hello = hear(&mut from).unwrap().unwrap();
            io::Write::write_all(&mut line, &welcome).unwrap();
            io::Write::write_all(&mut line, b"\n").unwrap();
            while let Ok(Some(call)) = hear::<Call>(&mut from) {
                serve(&mut line, at, call);
            }
        }
    });
}

fn same() -> Welcome {
    Welcome {
        zoba: VERSION,
        release: RELEASE.to_owned(),
        ..Welcome::default()
    }
}

fn done(id: u64) -> Word {
    Word::Done(id, crate::Reply::text("done").into())
}

#[test]
fn zoba_is_started_when_there_is_something_to_do() {
    let office = Office::new();
    let zoba = Zoba::new(&office);
    let relay = relay(&office, &zoba);
    assert_eq!(zoba.started(), 0);
    assert!(words(&read(&relay).unwrap()).contains("Rent"));
    edit(&relay, "update('Rent', {text: 'Gas'})").unwrap();
    assert_eq!(zoba.started(), 1);
    let names = || {
        let agents = office.desk.engine().agents();
        agents.iter().map(ToString::to_string).collect::<Vec<_>>()
    };
    assert_eq!(names(), ["Claude"]);
    // Zoba knows when it has gone.
    drop(relay);
    let since = Instant::now();
    while !names().is_empty() {
        assert!(since.elapsed() < Duration::from_secs(20));
        thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn it_goes_on_when_zoba_was_closed_in_the_meantime() {
    let office = Office::new();
    let zoba = Zoba::new(&office);
    zoba.open();
    let relay = relay(&office, &zoba);
    edit(&relay, "update('Rent', {text: 'Gas'})").unwrap();
    assert_eq!(zoba.started(), 0);
    zoba.close();
    let answer = edit(&relay, "update('Rent', {text: 'Water'})").unwrap();
    assert!(!answer.is_error, "{}", words(&answer));
    assert_eq!(zoba.started(), 1);
    assert!(words(&read(&relay).unwrap()).contains("Water"));
}

#[test]
fn every_call_gets_its_own_answer() {
    let office = Office::new();
    let zoba = Zoba::new(&office);
    let relay = relay(&office, &zoba);
    thread::scope(|scope| {
        for number in 0..12 {
            let relay = &relay;
            scope.spawn(move || {
                let code = format!("print('this is {number}')");
                let said = words(&edit(relay, &code).unwrap());
                let first = said.lines().next().unwrap();
                assert_eq!(first, format!("this is {number}"));
            });
        }
    });
    assert_eq!(zoba.started(), 1, "they wait for the same one");
}

#[test]
fn a_zoba_that_stops_is_asked_again_only_when_that_does_no_harm() {
    let office = Office::new();
    // Three of the connections are cut in the middle of a call.
    let asked = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&asked);
    pretend(&office, &same(), move |line, at, call| {
        count.fetch_add(1, Ordering::SeqCst);
        if at != 0 {
            say(line, &Word::Begun(call.id)).unwrap();
        }
        if at < 3 {
            line.shutdown(Shutdown::Both).unwrap();
        } else {
            say(line, &done(call.id)).unwrap();
        }
    });
    let relay = alone(&office);
    // Zoba never began with the first call, so it is made again. With the
    // second it had, and nobody knows how far it came.
    let error = edit(&relay, "remove('Rent')").unwrap_err();
    assert!(matches!(error, Unheard::Stopped));
    assert!(error.to_string().contains("may be done or not"), "{error}");
    assert_eq!(asked.load(Ordering::SeqCst), 2);
    // Looking does no harm.
    assert_eq!(words(&read(&relay).unwrap()), "done");
    assert_eq!(asked.load(Ordering::SeqCst), 4);
}

#[test]
fn it_does_not_try_forever() {
    let office = Office::new();
    pretend(&office, &same(), |line, _, _| {
        line.shutdown(Shutdown::Both).unwrap();
    });
    assert!(matches!(read(&alone(&office)), Err(Unheard::Stopped)));
}

#[test]
fn a_call_that_came_too_late_goes_to_the_next_zoba() {
    let office = Office::new();
    pretend(&office, &same(), |line, at, call| {
        let word = if at == 0 {
            Word::Closing(call.id)
        } else {
            done(call.id)
        };
        say(line, &word).unwrap();
    });
    let answer = edit(&alone(&office), "remove('Rent')").unwrap();
    assert_eq!(words(&answer), "done");
}

#[test]
fn an_agent_hears_once_that_another_version_is_open() {
    let office = Office::new();
    let older = Welcome {
        release: "0.0.1".to_owned(),
        ..same()
    };
    pretend(&office, &older, |line, _, call| {
        // It may say things that nobody asked for.
        say(line, &done(99)).unwrap();
        say(line, &done(call.id)).unwrap();
    });
    let relay = alone(&office);
    let first = words(&read(&relay).unwrap());
    assert!(
        first.contains("the one that is open is still 0.0.1"),
        "{first}"
    );
    assert_eq!(words(&read(&relay).unwrap()), "done");
}

#[test]
fn an_agent_goes_on_as_before_when_zoba_updated_itself() {
    let office = Office::new();
    let newer = Welcome {
        release: "99.0.0".to_owned(),
        ..same()
    };
    pretend(&office, &newer, |line, _, call| {
        say(line, &done(call.id)).unwrap();
    });
    assert_eq!(words(&read(&alone(&office)).unwrap()), "done");
}

#[test]
fn it_says_why_there_is_no_zoba() {
    let office = Office::new();
    let relay = alone(&office);
    let error = read(&relay).unwrap_err().to_string();
    assert_eq!(error, "Zoba couldn't be started: it is broken");
    let idle = hasty(&office, || Ok(()));
    let error = read(&idle).unwrap_err();
    assert!(matches!(error, Unheard::NeverCame), "{error}");
    assert!(format!("{idle:?}").starts_with("Relay"));
}

#[test]
fn it_says_which_side_is_too_old() {
    for (release, wanted) in [
        (
            "0.0.1",
            "the Zoba that is open is version 0.0.1, which can't",
        ),
        (
            "99.0.0",
            "Zoba was updated to version 99.0.0, and your side",
        ),
    ] {
        let office = Office::new();
        let other = Welcome {
            zoba: VERSION + 1,
            release: release.to_owned(),
            ..Welcome::default()
        };
        pretend(&office, &other, |_, _, _| {});
        let error = read(&alone(&office)).unwrap_err().to_string();
        assert!(error.starts_with(wanted), "{error}");
    }
}

#[test]
fn an_agent_works_in_a_project_or_in_none() {
    let office = Office::new();
    let (home, own) = (office.folder.join("home"), office.at(""));
    let some = |path: &Path| Some(path.to_owned());
    assert_eq!(project(some(&own), some(&home), &home), some(&own));
    assert_eq!(project(None, some(&own), &home), some(&own));
    // Chats are started in the home folder, or nowhere.
    assert_eq!(project(None, some(&home), &home), None);
    assert_eq!(
        project(None, some(own.ancestors().last().unwrap()), &home),
        None
    );
    assert_eq!(project(None, None, &home), None);
    let gone = office.at("gone");
    assert_eq!(project(some(&gone), some(&own), &home), some(&own));
}
