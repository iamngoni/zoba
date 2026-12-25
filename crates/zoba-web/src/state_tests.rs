//
//  Zoba
//  state_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what is known of a page.

use std::sync::atomic::{AtomicU32, Ordering};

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
    assert_eq!(
        (&*page.address, &*page.loader, page.went),
        ("https://a.b/c#d", "two", 1)
    );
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
    assert_eq!(page.went, 1);
    page.hear(
        "Page.navigatedWithinDocument",
        &json!({"frameId": "main", "url": "https://a.b/#e"}),
    );
    assert_eq!(
        (&*page.address, page.went, page.is_loaded),
        ("https://a.b/#e", 2, true)
    );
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
fn errors_are_kept_once_and_not_for_ever() {
    let mut page = page();
    let error = json!({"type": "error", "args": [
        {"value": "Failed"}, {"value": 7}, {"description": "Error: no\n    at x"}]});
    page.hear("Runtime.consoleAPICalled", &error);
    page.hear("Runtime.consoleAPICalled", &error);
    page.hear(
        "Runtime.consoleAPICalled",
        &json!({"type": "log", "args": [{"value": "hi"}]}),
    );
    let thrown = json!({"exceptionDetails": {"text": "Uncaught", "exception":
        {"description": "TypeError: x is null"}}});
    page.hear("Runtime.exceptionThrown", &thrown);
    page.hear(
        "Runtime.exceptionThrown",
        &json!({"exceptionDetails": {"text": "Uncaught"}}),
    );
    let missing =
        |level: &str| json!({"entry": {"level": level, "text": "404", "url": "https://a/b.js"}});
    page.hear("Log.entryAdded", &missing("error"));
    page.hear("Log.entryAdded", &missing("warning"));
    assert_eq!(
        page.troubles,
        [
            "Failed 7 Error: no\n    at x",
            "TypeError: x is null",
            "Uncaught",
            "404 https://a/b.js"
        ]
    );
    for at in 0..KEPT + 3 {
        let long = json!({"exceptionDetails": {"text": format!("{at} {}", "é".repeat(500))}});
        page.hear("Runtime.exceptionThrown", &long);
    }
    assert_eq!(page.troubles.len(), KEPT);
    assert!(page.troubles[0].starts_with("3 é") && page.troubles[0].ends_with('…'));
}

#[test]
fn boxes_that_stop_everything_are_answered() {
    let mut page = page();
    let ask = json!({"type": "prompt", "message": "Name?", "defaultPrompt": "Ada"});
    let (method, params) = page.hear("Page.javascriptDialogOpening", &ask).unwrap();
    assert_eq!(method, "Page.handleJavaScriptDialog");
    assert_eq!(params, json!({"accept": true, "promptText": "Ada"}));
    let leaves = json!({"type": "beforeunload", "message": ""});
    assert!(page.hear("Page.javascriptDialogOpening", &leaves).is_some());
    assert_eq!(page.questions, ["prompt: Name?"]);
}

#[test]
fn whoever_watches_hears_what_happens() {
    let sight = Arc::new(Sight::default());
    sight.now().frame = "main".to_owned();
    let count = Arc::new(AtomicU32::new(0));
    let own = Arc::clone(&count);
    let hears = move |news: News<'_>| {
        let worth = match news {
            News::Frame(picture, (method, params)) => {
                assert_eq!(method, "Page.screencastFrameAck");
                assert_eq!(params, json!({"sessionId": 5}));
                u32::try_from(picture.len()).unwrap()
            }
            News::Went => 100,
            News::Gone => 1_000,
        };
        own.fetch_add(worth, Ordering::Relaxed);
    };
    sight.watch(Some(Arc::new(hears)));
    let frame = json!({"data": "abc", "sessionId": 5});
    // Whoever got it says when the next may come.
    assert!(sight.hear("Page.screencastFrame", &frame).is_none());
    sight.hear(
        "Page.navigatedWithinDocument",
        &json!({"frameId": "main", "url": "a"}),
    );
    sight.hear("Page.lifecycleEvent", &life("", "load"));
    // It only goes once.
    sight.hear("Inspector.targetCrashed", &Json::Null);
    sight.hear(OVER, &Json::Null);
    assert_eq!(count.load(Ordering::Relaxed), 1_103);
    sight.watch(None);
    let (method, params) = sight.hear("Page.screencastFrame", &frame).unwrap();
    assert_eq!(
        (method, params),
        ("Page.screencastFrameAck", json!({"sessionId": 5}))
    );
    assert_eq!(count.load(Ordering::Relaxed), 1_103);
}

#[test]
fn waiting_ends_when_it_is_so_or_when_the_page_goes() {
    let sight = Arc::new(Sight::default());
    let short = Duration::from_millis(20);
    assert!(!sight.wait(short, |seen| seen.went > 0));
    assert!(sight.wait(short, |seen| seen.went == 0));
    let own = Arc::clone(&sight);
    let long = Duration::from_secs(20);
    let waits = std::thread::spawn(move || own.wait(long, |seen| seen.went > 0));
    sight.hear(
        "Page.navigatedWithinDocument",
        &json!({"frameId": "", "url": "a"}),
    );
    assert!(waits.join().unwrap());
    let own = Arc::clone(&sight);
    let waits = std::thread::spawn(move || own.wait(long, |seen| seen.went > 9));
    sight.hear(OVER, &Json::Null);
    assert!(!waits.join().unwrap());
    assert!(!sight.wait(short, |_| true));
}
