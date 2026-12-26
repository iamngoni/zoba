//
//  Zoba
//  wire_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for speaking with a browser, with somebody else at the other end.

use std::{
    io::{PipeReader, PipeWriter, pipe},
    sync::mpsc::Receiver,
    time::Instant,
};

use proptest::prelude::*;

use super::*;

/// The other end of a wire.
struct Other {
    from: BufReader<PipeReader>,
    to: PipeWriter,
}

impl Other {
    fn new() -> (Arc<Wire>, Self) {
        let (own_from, to) = pipe().unwrap();
        let (from, own_to) = pipe().unwrap();
        let wire = Wire::new(own_to, own_from).unwrap();
        let from = BufReader::new(from);
        (wire, Self { from, to })
    }

    fn hear(&mut self) -> Json {
        let mut line = Vec::new();
        self.from.read_until(0, &mut line).unwrap();
        assert_eq!(line.pop(), Some(0));
        serde_json::from_slice(&line).unwrap()
    }

    fn say(&mut self, message: &Json) {
        self.to
            .write_all(format!("{message}\0").as_bytes())
            .unwrap();
    }
}

fn command(method: &str, most: Duration) -> Command<'_> {
    Command {
        session: "one",
        method,
        params: json!({"a": 1}),
        most,
    }
}

const LONG: Duration = Duration::from_secs(20);

/// Calls on another thread, because the answer comes from this one.
fn calls(wire: &Arc<Wire>, method: &'static str) -> Receiver<Result<Json, CantBrowse>> {
    let (tell, hear) = mpsc::channel();
    let wire = Arc::clone(wire);
    thread::spawn(move || tell.send(wire.call(&command(method, LONG))));
    hear
}

#[test]
fn answers_find_whoever_asked() {
    let (wire, mut other) = Other::new();
    let first = calls(&wire, "Page.first");
    let one = other.hear();
    let second = calls(&wire, "Page.second");
    let two = other.hear();
    assert_eq!(one["method"], "Page.first");
    assert_eq!(
        (&one["sessionId"], &one["params"]["a"]),
        (&json!("one"), &json!(1))
    );
    other.say(&json!({"id": two["id"], "result": {"is": "second"}}));
    other.say(&json!({"id": one["id"], "error": {"code": -1, "message": "No", "data": "never"}}));
    assert_eq!(second.recv().unwrap(), Ok(json!({"is": "second"})));
    let refused = first.recv().unwrap().unwrap_err();
    assert_eq!(
        refused.to_string(),
        "the browser refused Page.first: No: never"
    );
}

#[test]
fn news_goes_to_whoever_listens_to_that_page() {
    let (wire, mut other) = Other::new();
    let (tell, hear) = mpsc::channel();
    for session in ["one", "two"] {
        let tell = tell.clone();
        let hears = move |method: &str, params: &Json| {
            drop(tell.send((session, method.to_owned(), params.clone())));
        };
        wire.listen(session, Arc::new(hears));
    }
    let news = |session: &str, at: u32| json!({"method": "Page.loaded", "sessionId": session, "params": {"at": at}});
    other.say(&news("two", 1));
    other.say(&news("three", 2));
    other.say(&json!("what is this"));
    other.say(&news("one", 3));
    let (session, method, params) = hear.recv().unwrap();
    assert_eq!(
        (session, &*method, &params["at"]),
        ("two", "Page.loaded", &json!(1))
    );
    assert_eq!(hear.recv().unwrap().0, "one");
    wire.forget("one");
    other.say(&news("one", 4));
    other.say(&news("two", 5));
    assert_eq!(hear.recv().unwrap().2["at"], 5);
}

#[test]
fn whoever_waits_hears_that_the_browser_has_ended() {
    let (wire, mut other) = Other::new();
    let (tell, hear) = mpsc::channel();
    let hears = move |method: &str, _: &Json| drop(tell.send(method.to_owned()));
    wire.listen("one", Arc::new(hears));
    let waiting = calls(&wire, "Page.first");
    other.hear();
    drop(other);
    assert_eq!(waiting.recv().unwrap(), Err(CantBrowse::Gone));
    assert_eq!(hear.recv().unwrap(), OVER);
    assert!(wire.is_over());
    assert_eq!(wire.call(&command("Page.x", LONG)), Err(CantBrowse::Gone));
    wire.tell("one", "Page.x", Json::Null);
}

#[test]
fn whoever_waits_for_a_page_hears_that_it_is_gone() {
    for gone in [
        json!({"method": "Inspector.targetCrashed", "params": {}, "sessionId": "one"}),
        json!({"method": "Target.detachedFromTarget", "params": {"sessionId": "one"}}),
    ] {
        let (wire, mut other) = Other::new();
        let (tell, hear) = mpsc::channel();
        let tell = Mutex::new(tell);
        let news = move |method: &str, _: &Json| {
            drop(tell.lock().unwrap().send(method.to_owned()));
        };
        wire.listen("one", Arc::new(news));
        let waits = calls(&wire, "Page.slow");
        other.hear();
        // One of another page isn't gone.
        let elsewhere = Arc::clone(&wire);
        let stays = thread::spawn(move || {
            elsewhere.call(&Command {
                session: "two",
                ..command("Page.other", LONG)
            })
        });
        let asked = other.hear();
        other.say(&gone);
        assert_eq!(waits.recv().unwrap(), Err(CantBrowse::Gone));
        assert_eq!(hear.iter().last().as_deref(), Some(OVER));
        other.say(&json!({"id": asked["id"], "result": 7}));
        assert_eq!(stays.join().unwrap(), Ok(json!(7)));
    }
}

#[test]
fn a_page_that_nobody_names_is_nobodys() {
    let (wire, mut other) = Other::new();
    let waits = calls(&wire, "Page.slow");
    let asked = other.hear();
    other.say(&json!({"method": "Inspector.detached", "params": {}}));
    other.say(&json!({"id": asked["id"], "result": 7}));
    assert_eq!(waits.recv().unwrap(), Ok(json!(7)));
}

#[test]
fn a_browser_that_hears_nothing_any_more_is_gone() {
    let (wire, Other { from, to }) = Other::new();
    drop(from);
    let start = Instant::now();
    let short = Duration::from_millis(20);
    // Whatever was started at that moment may hold on to its end for a while.
    while wire.call(&command("Page.x", short)) != Err(CantBrowse::Gone) {
        assert!(start.elapsed() < LONG, "it still is there");
    }
    assert!(wire.state().waiting.is_empty());
    drop(to);
}

#[test]
fn nobody_waits_for_good() {
    let (wire, mut other) = Other::new();
    let short = Duration::from_millis(30);
    let late = wire.call(&command("Page.slow", short)).unwrap_err();
    assert_eq!(late.to_string(), "the page took longer than 0.03 seconds");
    // An answer after that bothers nobody.
    let slow = other.hear();
    other.say(&json!({"id": slow["id"], "result": {}}));
    let next = calls(&wire, "Page.next");
    let own = other.hear();
    other.say(&json!({"id": own["id"], "result": 7}));
    assert_eq!(next.recv().unwrap(), Ok(json!(7)));
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 40,
        rng_seed: proptest::test_runner::RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    /// However its bytes arrive, every message is heard once and in order.
    #[test]
    fn messages_come_through_in_any_pieces(
        words in prop::collection::vec("\\PC{0,300}", 1..12),
        piece in 1..200usize,
    ) {
        let (wire, mut other) = Other::new();
        let (tell, hear) = mpsc::channel();
        let hears = move |_: &str, params: &Json| drop(tell.send(params.clone()));
        wire.listen("", Arc::new(hears));
        let mut all = Vec::new();
        for own in &words {
            all.extend(json!({"method": "say", "params": own}).to_string().into_bytes());
            all.push(0);
        }
        for part in all.chunks(piece) {
            other.to.write_all(part).unwrap();
            other.to.flush().unwrap();
        }
        for own in &words {
            prop_assert_eq!(&hear.recv_timeout(LONG).unwrap(), &json!(own));
        }
    }
}
