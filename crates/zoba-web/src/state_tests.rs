//
//  Zoba
//  state_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what is known of a page.

use std::{sync::Arc, thread};

use super::*;

fn page() -> Seen {
    Seen {
        frame: "main".to_owned(),
        loader: "one".to_owned(),
        ..Seen::default()
    }
}

fn life(loader: &str, name: &str) -> Json {
    json!({"frameId": "main", "loaderId": loader, "name": name})
}

#[test]
fn it_knows_where_it_is_and_whether_that_is_all_there() {
    let mut page = page();
    let went = json!({"frame": {"id": "main", "loaderId": "two", "url": "https://a.b/c",
                                "urlFragment": "#d"}});
    page.hear("Page.frameNavigated", &went);
    assert_eq!((&*page.address, &*page.loader), ("https://a.b/c#d", "two"));
    // News of the page before don't count any more.
    page.hear("Page.lifecycleEvent", &life("one", "load"));
    assert!(!page.is_loaded);
    page.hear("Page.lifecycleEvent", &life("two", "load"));
    page.hear("Page.lifecycleEvent", &life("two", "networkAlmostIdle"));
    page.hear("Page.lifecycleEvent", &life("two", "firstPaint"));
    assert!(page.is_loaded && page.is_quiet);
    // A frame inside it goes its own ways.
    let inside = json!({"frame": {"id": "ad", "loaderId": "x", "url": "https://ad"}});
    page.hear("Page.frameNavigated", &inside);
    page.hear(
        "Page.navigatedWithinDocument",
        &json!({"frameId": "ad", "url": "https://ad#1"}),
    );
    assert_eq!(page.address, "https://a.b/c#d");
    page.hear(
        "Page.navigatedWithinDocument",
        &json!({"frameId": "main", "url": "https://a.b/#e"}),
    );
    assert_eq!((&*page.address, page.is_loaded), ("https://a.b/#e", true));
    let lost = json!({"frame": {"id": "main", "loaderId": "3", "url": "chrome-error://x",
                                "unreachableUrl": "http://localhost:1/"}});
    page.hear("Page.frameNavigated", &lost);
    assert_eq!(page.address, "http://localhost:1/");
}

#[test]
fn it_knows_the_world_of_zobas_scripts() {
    let mut page = page();
    let made = |id: u64, name: &str, frame: &str| json!({"context": {"id": id, "name": name, "auxData": {"frameId": frame}}});
    page.hear("Runtime.executionContextCreated", &made(1, "", "main"));
    page.hear("Runtime.executionContextCreated", &made(2, WORLD, "ad"));
    assert_eq!(page.world, None);
    page.hear("Runtime.executionContextCreated", &made(3, WORLD, "main"));
    page.hear(
        "Runtime.executionContextDestroyed",
        &json!({"executionContextId": 1}),
    );
    assert_eq!(page.world, Some(3));
    page.hear(
        "Runtime.executionContextDestroyed",
        &json!({"executionContextId": 3}),
    );
    assert_eq!(page.world, None);
    page.world = Some(4);
    page.hear("Runtime.executionContextsCleared", &Json::Null);
    assert_eq!(page.world, None);
}

#[test]
fn boxes_that_stop_everything_are_answered() {
    let mut page = page();
    let ask = json!({"type": "prompt", "message": "Name?", "defaultPrompt": "Ada"});
    let (method, params) = page.hear("Page.javascriptDialogOpening", &ask).unwrap();
    assert_eq!(method, "Page.handleJavaScriptDialog");
    assert_eq!(params, json!({"accept": true, "promptText": "Ada"}));
}

#[test]
fn it_knows_when_a_page_last_looked_different() {
    let mut page = page();
    let frame = json!({"data": "abc", "sessionId": 5});
    let (method, params) = page.hear("Page.screencastFrame", &frame).unwrap();
    // Without an answer the browser would send no more.
    assert_eq!(
        (method, params),
        ("Page.screencastFrameAck", json!({"sessionId": 5}))
    );
    assert!(page.drawn.is_some());
}

const SHORT: Duration = Duration::from_millis(20);
const LONG: Duration = Duration::from_secs(20);

#[test]
fn waiting_ends_when_it_is_so_or_when_the_page_goes() {
    let sight = Arc::new(Sight::default());
    assert!(!sight.wait(SHORT, |seen| seen.address == "a"));
    assert!(sight.wait(SHORT, |seen| seen.address.is_empty()));
    let own = Arc::clone(&sight);
    let waits = thread::spawn(move || own.wait(LONG, |seen| seen.address == "a"));
    sight.hear(
        "Page.navigatedWithinDocument",
        &json!({"frameId": "", "url": "a"}),
    );
    assert!(waits.join().unwrap());
    let own = Arc::clone(&sight);
    let waits = thread::spawn(move || own.wait(LONG, |seen| seen.address == "b"));
    sight.hear(OVER, &Json::Null);
    assert!(!waits.join().unwrap());
    assert!(!sight.wait(SHORT, |_| true));
}

#[test]
fn a_page_stands_still_once_it_has_looked_the_same_for_a_while() {
    let sight = Arc::new(Sight::default());
    let start = Instant::now();
    assert!(sight.rest(SHORT, LONG));
    assert!((SHORT..LONG / 4).contains(&start.elapsed()));
    // There may not be enough time to find that out.
    assert!(!sight.rest(SHORT, Duration::ZERO));
    // Something moves for a while.
    let own = Arc::clone(&sight);
    let moves = thread::spawn(move || {
        for _ in 0..10 {
            own.hear("Page.screencastFrame", &Json::Null);
            thread::sleep(SHORT / 2);
        }
    });
    let still = SHORT * 20;
    assert!(!sight.rest(still, SHORT), "it takes no longer than that");
    assert!(sight.rest(still, LONG));
    assert!(moves.is_finished(), "it hadn't stopped yet");
    let own = Arc::clone(&sight);
    let waits = thread::spawn(move || own.rest(LONG, LONG));
    sight.hear("Inspector.targetCrashed", &Json::Null);
    assert!(!waits.join().unwrap());
}
