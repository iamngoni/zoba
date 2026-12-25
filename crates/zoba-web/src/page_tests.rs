//
//  Zoba
//  page_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for pages, on a site of their own.

use std::{ops::Deref, sync::mpsc};

use super::*;
use crate::{
    Combo,
    testing::{Lent, Site, browser},
};

const LONG: Duration = Duration::from_secs(20);

/// A page of a site, which is there with its browser for as long as this.
struct Open {
    page: Page,
    site: Site,
    _browser: Arc<Lent>,
}

impl Deref for Open {
    type Target = Page;

    fn deref(&self) -> &Page {
        &self.page
    }
}

const SMALL: Screen = Screen {
    w: 400,
    h: 300,
    density: 1.0,
    is_touched: false,
    is_dark: false,
};

/// Opens a page with this in its body.
fn open(body: &str) -> Open {
    let html = format!(
        "<!doctype html><title> A page </title><body style='margin:0;font:16px Helvetica'>{body}"
    );
    let site = Site::new(&[("/", &html)]);
    let browser = browser();
    let page = browser.open(SMALL).unwrap();
    let arrival = page.go(&site.at("/"), LONG).unwrap();
    assert_eq!(
        arrival,
        Arrival {
            is_loaded: true,
            status: 200
        }
    );
    Open {
        page,
        site,
        _browser: browser,
    }
}

fn text(page: &Page, what: &str) -> String {
    let script = format!("document.querySelector({}).textContent", json!(what));
    page.run(&script).unwrap().as_str().unwrap().to_owned()
}

#[test]
fn a_page_is_there_once_it_has_loaded() {
    let own = open("<h1>Hello</h1>");
    assert_eq!(own.title(), "A page");
    assert_eq!(own.address(), own.site.at("/"));
    assert!(!own.is_loading());
    own.site.send("/gone", 404, "text/html", b"<h1>Gone</h1>");
    let gone = own.go(&own.site.at("/gone"), LONG).unwrap();
    assert_eq!(gone.status, 404);
    // Another place on the same page is no other page.
    own.site.put("/two", "text/html", b"<h1 id=a>Two</h1>");
    own.go(&own.site.at("/two"), LONG).unwrap();
    own.run("window.mark = 1").unwrap();
    own.go(&own.site.at("/two#a"), LONG).unwrap();
    assert_eq!(own.run("window.mark").unwrap(), 1);
    assert!(own.address().ends_with("/two#a"));
    own.reload().unwrap();
    assert_eq!(own.run("window.mark ?? null").unwrap(), Json::Null);
    assert!(own.turn(true).unwrap() && own.turn(true).unwrap());
    assert!(own.address().ends_with("/gone"), "{}", own.address());
    assert!(own.turn(false).unwrap());
    assert!(own.address().ends_with("/two"));
}

#[test]
fn it_says_why_there_is_no_page() {
    let own = open("");
    let nobody = {
        let site = Site::new(&[]);
        site.at("/")
    };
    let why = |address: &str| own.go(address, LONG).unwrap_err().to_string();
    assert_eq!(
        why(&nobody),
        format!("{nobody} can't be opened: nothing answers there. Is its server running?")
    );
    assert!(why("file:///no/such.html").ends_with("there is no such file"));
    assert!(why("nonsense").contains("can't be opened") || why("nonsense").contains("refused"));
    for (own, said) in [
        (
            "net::ERR_CERT_DATE_INVALID",
            "its certificate can't be trusted",
        ),
        ("net::ERR_BLOCKED_BY_CLIENT", "blocked by client"),
    ] {
        assert_eq!(spoken(own), said);
    }
    // It still works after that.
    own.go(&own.site.at("/"), LONG).unwrap();
    assert_eq!(own.title(), "A page");
}

#[test]
fn a_page_that_goes_elsewhere_at_once_takes_everybody_along() {
    let own = open("");
    own.site.put(
        "/a",
        "text/html",
        b"<script>location.replace('/b')</script>",
    );
    own.site.put("/b", "text/html", b"<title>B</title>");
    own.go(&own.site.at("/a"), LONG).unwrap();
    let start = Instant::now();
    while own.title() != "B" && start.elapsed() < LONG {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(own.address().ends_with("/b"));
}

#[test]
fn things_are_found_by_selectors_and_by_words() {
    let own = open(
        "<p>Please sign in to go on</p><a id=in href='#x'>Sign in</a>
         <details><summary>More</summary><button>Buy two</button></details>
         <button class='big blue'>Buy <b>two</b></button>
         <button style='display:none'>Hidden</button><label for=name>Your name</label><input id=name>
         <input placeholder='Search'><my-el></my-el>
         <script>customElements.define('my-el', class extends HTMLElement {
             constructor() { super(); this.attachShadow({mode: 'open'}).innerHTML = '<button>Inside</button>'; }
         })</script>",
    );
    let name = |what: &str| own.find(what, false).unwrap().name;
    assert_eq!(name("#in"), "<a#in> \"Sign in\"");
    // What can be pressed goes before what only says so.
    assert_eq!(name("sign in"), "<a#in> \"Sign in\"");
    // And what is seen before what is folded away.
    assert_eq!(name("Buy two"), "<button.big.blue> \"Buy two\"");
    assert_eq!(name("Search"), "<input> \"Search\"");
    assert_eq!(name("Inside"), "<button> \"Inside\"");
    let field = own.find("#name", false).unwrap();
    assert_eq!(
        (&*field.tag, field.kind.as_deref()),
        ("input", Some("text"))
    );
    assert_eq!(own.find("button", false).unwrap().others, 1);
    let missing = own.find("Sell", false).unwrap_err();
    assert_eq!(missing.to_string(), "nothing on the page fits `Sell`");
}

#[test]
fn clicks_do_what_they_do_for_people() {
    let own = open(
        "<div style='height:2000px'></div>
         <button onclick=\"this.textContent = 'Thanks'; window.how = [event.detail, event.isTrusted]\">Buy</button>
         <a href='/next'>Next</a> <a href='/other' target=_blank>Other</a>
         <div id=under style='height:50px;width:100px'>Under</div>
         <div id=lid style='position:relative;top:-50px;height:50px;width:200px;background:#0008'></div>",
    );
    own.site
        .put("/next", "text/html", b"<title>Next one</title>");
    own.site
        .put("/other", "text/html", b"<title>Other one</title>");
    own.click("Buy", Button::Left, 1).unwrap();
    assert_eq!(text(&own, "button"), "Thanks");
    assert_eq!(own.run("window.how").unwrap(), json!([1, true]));
    own.click("Thanks", Button::Left, 2).unwrap();
    assert_eq!(own.run("window.how").unwrap(), json!([2, true]));
    let covered = own.click("#under", Button::Left, 1).unwrap_err();
    assert!(
        covered.to_string().ends_with("<div#lid> lies over it"),
        "{covered}"
    );
    own.click("Next", Button::Left, 1).unwrap();
    assert_eq!(own.title(), "Next one");
    own.turn(true).unwrap();
    // What would open in a window that nobody sees opens here.
    own.click("Other", Button::Left, 1).unwrap();
    let start = Instant::now();
    while own.title() != "Other one" && start.elapsed() < LONG {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(own.address().ends_with("/other"), "{}", own.address());
}

#[test]
fn fields_are_filled_in() {
    let own = open(
        "<form action='/sent'><input id=name value='Old'><textarea id=more></textarea>
         <select id=size><option>Small<option value=l>Large</select><input type=checkbox id=yes>
         <button>Send</button></form>
         <script>window.keys = []; document.querySelector('#name').addEventListener('keydown',
             (event) => keys.push(event.key))</script>",
    );
    own.site.put("/sent", "text/html", b"<title>Sent</title>");
    let value = |what: &str| {
        own.run(&format!("document.querySelector('{what}').value"))
            .unwrap()
    };
    own.fill("#name", "Zoë B").unwrap();
    assert_eq!(value("#name"), "Zoë B");
    assert_eq!(own.run("keys.join('')").unwrap(), "aZo B");
    let long = "All about it. ".repeat(30);
    own.fill("#more", &long).unwrap();
    assert_eq!(value("#more"), long.as_str());
    own.fill("#more", "").unwrap();
    assert_eq!(value("#more"), "");
    own.fill("#size", "large").unwrap();
    assert_eq!(value("#size"), "l");
    let why = own.fill("#size", "Huge").unwrap_err().to_string();
    assert!(why.contains("It has \"Small\", \"Large\""), "{why}");
    own.click("#yes", Button::Left, 1).unwrap();
    assert_eq!(
        own.run("document.querySelector('#yes').checked").unwrap(),
        true
    );
    own.fill("#name", "Ada").unwrap();
    own.press(&Combo::read("Enter").unwrap()).unwrap();
    assert_eq!(own.title(), "Sent");
}

#[test]
fn pages_scroll_wherever_they_do() {
    let own = open(
        "<div style='height:1000px'></div><h2 id=far>Far</h2><div style='height:900px'></div>",
    );
    let (top, most) = own.scroll(&json!(200)).unwrap();
    assert_eq!(top, 200.0);
    assert!(most > 1_600.0, "{most}");
    assert_eq!(own.scroll(&json!("bottom")).unwrap().0, most);
    assert_eq!(own.scroll(&json!("top")).unwrap().0, 0.0);
    let (far, _) = own.scroll(&json!("Far")).unwrap();
    assert!((1_000.0..1_040.0).contains(&far), "{far}");
    assert!(own.scroll(&json!("Nowhere")).is_err());
    // A tool that stands still, with a list that doesn't.
    let tool = open(
        "<div style='height:300px;overflow:hidden'><div id=list style='height:300px;overflow:auto'>
         <div style='height:2000px'></div></div></div>",
    );
    assert_eq!(tool.scroll(&json!(150)).unwrap(), (150.0, 1_700.0));
}

#[test]
fn what_comes_late_is_there_after_going_through_the_page() {
    let own = open(
        "<div style='height:3000px'></div><p id=late>…</p><script>
         new IntersectionObserver(([one]) => { if (one.isIntersecting) late.textContent = 'Here' })
             .observe(late)</script>",
    );
    assert_eq!(text(&own, "#late"), "…");
    own.unroll(Duration::from_secs(5)).unwrap();
    assert_eq!(text(&own, "#late"), "Here");
    assert_eq!(own.scrolled().unwrap(), (0.0, 0.0));
}

#[test]
fn pages_behind_others_go_on() {
    const FRAMES: &str = "await new Promise((done) => {
        let count = 0;
        const next = () => (++count < 20 ? requestAnimationFrame(next) : done(document.visibilityState));
        next();
    })";
    let all: Vec<_> = (0..4).map(|nth| open(&format!("<h1>{nth}</h1>"))).collect();
    for own in &all {
        let start = Instant::now();
        assert_eq!(own.run(FRAMES).unwrap(), "visible");
        let took = start.elapsed();
        assert!(took < Duration::from_secs(2), "it stood still for {took:?}");
    }
}

fn size_of(picture: &Picture) -> (usize, usize) {
    let size = imagesize::blob_size(&picture.file).unwrap();
    (size.width, size.height)
}

#[test]
fn pictures_show_the_screen_the_page_or_a_part() {
    let own = open(
        "<div style='height:500px;background:#fee'></div>
         <div id=card style='width:120px;height:80px;background:#C8562F'></div>
         <div style='height:420px'></div><i id=none></i>",
    );
    let seen = own.picture(Part::Seen).unwrap();
    assert_eq!(size_of(&seen), (400, 300));
    let all = own.picture(Part::All).unwrap();
    assert_eq!(size_of(&all), (400, 1_000));
    let card = own.picture(Part::Of("#card")).unwrap();
    assert_eq!(size_of(&card), (120, 80));
    assert_eq!(
        card.area,
        Area {
            x: 0.0,
            y: 500.0,
            w: 120.0,
            h: 80.0
        }
    );
    let part = Area {
        x: 10.0,
        y: 20.0,
        w: 30.0,
        h: 40.0,
    };
    let part = own.picture(Part::Area(part)).unwrap();
    assert_eq!(size_of(&part), (30, 40));
    let none = own.picture(Part::Of("#none")).unwrap_err().to_string();
    assert!(none.contains("it takes no room"), "{none}");
    assert!(own.picture(Part::Of("#nothing")).is_err());
    // On a sharp screen there is more to see, and very long pages still fit.
    own.show_on(Screen {
        density: 2.0,
        ..SMALL
    })
    .unwrap();
    assert_eq!(size_of(&own.picture(Part::Seen).unwrap()), (800, 600));
    own.run("document.body.style.height = '20000px'").unwrap();
    let long = size_of(&own.picture(Part::All).unwrap());
    assert!((15_990..=16_000).contains(&long.1), "{long:?}");
}

#[test]
fn long_pages_have_no_seams() {
    let own = open(
        "<style>html{background:#fff} body{margin:0;height:9000px;background:#C8562F}</style>",
    );
    // Parts of it end between two pixels when it is made smaller to fit.
    own.show_on(Screen {
        density: 2.0,
        ..SMALL
    })
    .unwrap();
    let all = own.picture(Part::All).unwrap();
    let all = image::load_from_memory(&all.file).unwrap().into_rgba8();
    assert!(all.height() >= 15_990, "{}", all.height());
    let others = all.pixels().filter(|own| own.0 != [0xC8, 0x56, 0x2F, 0xFF]);
    assert_eq!(others.count(), 0);
}

#[test]
fn phones_get_the_page_for_phones() {
    let own = open("<meta name=viewport content='width=device-width'><p>Hi</p>");
    let about = "[innerWidth, matchMedia('(prefers-color-scheme: dark)').matches,
                  navigator.maxTouchPoints, devicePixelRatio, navigator.userAgentData?.mobile ?? null]";
    assert_eq!(own.run(about).unwrap()[0], 400);
    let phone = Screen {
        w: 390,
        h: 800,
        density: 3.0,
        is_touched: true,
        is_dark: true,
    };
    own.show_on(phone).unwrap();
    assert_eq!(own.screen(), phone);
    own.reload().unwrap();
    let all = own.run(about).unwrap();
    assert_eq!(
        (&all[0], &all[1], &all[2], &all[3]),
        (&json!(390), &json!(true), &json!(5), &json!(3))
    );
    let asked = own.site.asked();
    let last = asked
        .iter()
        .rev()
        .find(|own| own.contains("GET / "))
        .unwrap();
    assert!(
        last.contains("android") && last.contains("mobile"),
        "{last}"
    );
    own.show_on(SMALL).unwrap();
    assert_eq!(own.run(about).unwrap()[2], 0);
}

#[test]
fn elements_are_told_in_a_few_lines() {
    let own = open(
        "<main id=top><div><div><h1>Fresh bread</h1></div></div>
         <ul class='list tight'><li>One<li>Two</ul><img src='/a.png' alt='A loaf' width=20 height=20>
         <script>1</script><p style='display:none'>No</p></main>",
    );
    let (lines, left) = own.outline(None, 100).unwrap();
    let all = lines.join("\n");
    assert_eq!(left, 0);
    assert!(all.contains("\n  main#top ["), "{all}");
    // What only holds something else goes without saying.
    assert!(
        all.contains("\n    h1 [0,") && all.contains("\"Fresh bread\""),
        "{all}"
    );
    assert!(
        all.contains("ul.list.tight") && all.contains("\n      li ["),
        "{all}"
    );
    assert!(all.contains("img src=\"/a.png\" alt=\"A loaf\" ["), "{all}");
    assert!(!all.contains("script") && !all.contains("No"), "{all}");
    let (lines, left) = own.outline(Some("ul"), 2).unwrap();
    assert_eq!((lines.len(), left), (2, 1));
    assert!(own.outline(Some("table"), 9).is_err());
    let (name, styles) = own.styles("h1").unwrap();
    assert_eq!(name, "<h1> \"Fresh bread\"");
    let family = styles
        .iter()
        .find(|(name, _)| name == "font-family")
        .unwrap();
    assert_eq!(family.1, "Helvetica");
    assert!(
        styles.iter().all(|(name, _)| name != "font-weight"),
        "{styles:?}"
    );
    assert!(own.styles("table").is_err());
    assert!(
        own.html(Some("ul"))
            .unwrap()
            .starts_with("<ul class=\"list tight\"><li>One")
    );
    assert!(own.html(None).unwrap().starts_with("<html>"));
}

#[test]
fn what_goes_wrong_on_a_page_can_be_asked_for() {
    let own = open(
        "<script>console.error('No rates', {a: 1}); setTimeout(() => { lost.x }, 0)</script>
         <img src='/none.png'><button onclick=\"window.said = confirm('Sure?')\">Ask</button>",
    );
    let start = Instant::now();
    let mut all = Vec::new();
    while all.len() < 3 && start.elapsed() < LONG {
        all.extend(own.troubles());
        std::thread::sleep(Duration::from_millis(20));
    }
    let all = all.join("\n");
    assert!(
        all.contains("No rates") && all.contains("lost is not defined"),
        "{all}"
    );
    assert!(all.contains("404") && all.contains("/none.png"), "{all}");
    assert_eq!(own.troubles(), [] as [String; 0]);
    own.click("Ask", Button::Left, 1).unwrap();
    assert_eq!(own.run("window.said").unwrap(), true);
    assert_eq!(own.questions(), ["confirm: Sure?"]);
}

#[test]
fn scripts_give_what_they_end_with() {
    let own = open("");
    assert_eq!(own.run("const a = 2; a * 3").unwrap(), 6);
    assert_eq!(
        own.run("await new Promise((done) => setTimeout(() => done('ok'), 10))")
            .unwrap(),
        "ok"
    );
    assert_eq!(
        own.run("({a: [1, null]})").unwrap(),
        json!({"a": [1, null]})
    );
    assert_eq!(own.run("Promise.resolve([2])").unwrap(), json!([2]));
    let why = own.run("Promise.reject(new Error('no'))").unwrap_err();
    assert_eq!(why.to_string(), "the script failed: Error: no");
    assert_eq!(own.run("0 / 0").unwrap(), "NaN");
    assert_eq!(own.run("undefined").unwrap(), Json::Null);
    let why = own.run("let x = 1; x.y.z").unwrap_err();
    assert!(
        why.to_string().starts_with("the script failed: TypeError"),
        "{why}"
    );
    assert!(!why.to_string().contains(" at "), "{why}");
    // A page can't get at Zoba's own tools, or break them.
    assert_eq!(own.run("typeof zoba").unwrap(), "undefined");
    own.run("document.querySelector = () => { throw 1 }; Array.prototype.filter = null")
        .unwrap();
    assert!(own.find("body", false).is_ok());
}

#[test]
fn devtools_commands_go_to_this_page_only() {
    let own = open("<h1>Hello</h1>");
    let ask = json!({"expression": "document.body.innerText", "returnByValue": true});
    let answer = own.command("Runtime.evaluate", ask).unwrap();
    assert_eq!(answer["result"]["value"], "Hello");
    own.site.put("/two", "text/html", b"<title>Two</title>");
    own.command("Page.navigate", json!({"url": own.site.at("/two")}))
        .unwrap();
    assert_eq!(own.title(), "Two");
    let why = own
        .command("Browser.close", json!({}))
        .unwrap_err()
        .to_string();
    assert!(why.contains("which others use too"), "{why}");
    let why = own
        .command("Page.nonsense", json!({}))
        .unwrap_err()
        .to_string();
    assert!(
        why.starts_with("the browser refused Page.nonsense:"),
        "{why}"
    );
}

#[test]
fn whoever_watches_a_page_sees_it_change() {
    let own = open(
        "<body style='background:#fff'><button onclick=\"document.body.style.background='#000'\">Dark</button>",
    );
    let (tell, hear) = mpsc::channel();
    own.watch(400, move |change| drop(tell.send(change)))
        .unwrap();
    let next = |wanted: fn(&Change) -> bool| {
        let start = Instant::now();
        while start.elapsed() < LONG {
            if let Ok(change) = hear.recv_timeout(LONG)
                && wanted(&change)
            {
                return change;
            }
        }
        panic!("it didn't come")
    };
    let Change::Looks(first) = next(|own| matches!(own, Change::Looks(_))) else {
        panic!("a picture")
    };
    let size = imagesize::blob_size(first.file()).unwrap();
    assert_eq!((size.width, size.height), (400, 300));
    assert_eq!(
        format!("{first:?}"),
        format!("Frame({})", first.file().len())
    );
    drop(first);
    own.point(
        Pointed::Pressed(Button::Left, 1),
        (20.0, 10.0),
        crate::Held::default(),
    );
    own.point(
        Pointed::Released(Button::Left, 1),
        (20.0, 10.0),
        crate::Held::default(),
    );
    next(|own| matches!(own, Change::Looks(_)));
    own.run("location.hash = 'x'").unwrap();
    next(|own| matches!(own, Change::Went));
    own.rest();
}

#[test]
fn pictures_only_come_as_fast_as_they_are_used() {
    let own = open(
        "<div id=a style='width:50px;height:50px;background:red'></div><script>
         let at = 0; const turn = () => { a.style.marginLeft = (at++ % 200) + 'px'; requestAnimationFrame(turn) }; turn()</script>",
    );
    let (tell, hear) = mpsc::channel();
    own.watch(400, move |change| drop(tell.send(change)))
        .unwrap();
    // As many as are on their way at once come, and then no more.
    let held = |wait: Duration| {
        let mut all = Vec::new();
        while let Ok(change) = hear.recv_timeout(wait) {
            all.push(change);
        }
        all
    };
    let first = held(Duration::from_secs(1));
    assert!((1..=4).contains(&first.len()), "{}", first.len());
    drop(first);
    // They go on once those are gone.
    let start = Instant::now();
    let mut count = 0;
    while count < 20 && start.elapsed() < LONG {
        count += usize::from(hear.recv_timeout(LONG).is_ok());
    }
    assert_eq!(count, 20);
    own.rest();
}

#[test]
fn a_page_that_crashes_or_closes_is_gone_at_once() {
    let crashes = open("");
    let start = Instant::now();
    let why = crashes.command("Page.crash", json!({}));
    assert_eq!(why, Err(CantBrowse::Gone));
    assert!(crashes.is_gone() && start.elapsed() < LONG);
    let closes = open("");
    closes.command("Page.close", json!({})).ok();
    assert_eq!(closes.run("new Promise(() => {})"), Err(CantBrowse::Gone));
    assert!(closes.is_gone() && start.elapsed() < LONG);
    assert_eq!(closes.picture(Part::Seen), Err(CantBrowse::Gone));
}

#[test]
fn a_page_stands_still_while_nobody_looks() {
    let own = open(
        "<script>window.count = 0; const turn = () => { count++; requestAnimationFrame(turn) }; turn()</script>",
    );
    let count = || own.run("count").unwrap().as_u64().unwrap();
    let moves = |wait: u64| {
        let before = count();
        std::thread::sleep(Duration::from_millis(wait));
        count() - before
    };
    for _ in 0..2 {
        assert!(moves(300) > 2);
        // Other tests open pages all the time.
        let start = Instant::now();
        let mut is_still = false;
        while !is_still && start.elapsed() < LONG {
            own.hold(true);
            moves(50);
            is_still = moves(200) == 0;
        }
        assert!(is_still);
        let picture = own.picture(Part::Seen).unwrap();
        assert_eq!(imagesize::blob_size(&picture.file).unwrap().width, 400);
        own.hold(false);
    }
    assert!(moves(300) > 2);
}

#[test]
fn pictures_are_as_sharp_as_somebody_wants_them() {
    let own = open("<p style='margin:0;width:200px;height:900px;background:#00f'>");
    let size = |part: Part<'_>, density: f64| {
        let picture = own.picture_at(part, density).unwrap();
        let size = imagesize::blob_size(&picture.file).unwrap();
        (size.width, size.height)
    };
    assert_eq!(size(Part::Seen, 2.0), (800, 600));
    assert_eq!(size(Part::Seen, 1.0), (400, 300));
    assert_eq!(size(Part::Seen, 0.5), (200, 150));
    assert_eq!(size(Part::Of("p"), 3.0), (600, 2_700));
    assert_eq!(size(Part::All, 1.0), (400, 900));
}

#[test]
fn what_the_user_does_reaches_the_page() {
    let own = open(
        "<input id=a autofocus><div style='height:2000px'></div><script>window.seen = [];
         for (const kind of ['mousemove', 'mousedown', 'mouseup', 'wheel', 'keydown'])
             addEventListener(kind, (event) => seen.push(kind + (event.shiftKey ? '+' : '')))</script>",
    );
    let held = crate::Held {
        shift: true,
        ..crate::Held::default()
    };
    own.point(Pointed::Moved(None), (30.0, 12.0), held);
    own.point(
        Pointed::Pressed(Button::Left, 1),
        (30.0, 12.0),
        crate::Held::default(),
    );
    own.point(
        Pointed::Released(Button::Left, 1),
        (30.0, 12.0),
        crate::Held::default(),
    );
    own.put_in("Zoë");
    own.hit(&Combo::read("!").unwrap());
    own.point(
        Pointed::Scrolled(0.0, 120.0),
        (30.0, 100.0),
        crate::Held::default(),
    );
    let start = Instant::now();
    while own.scrolled().unwrap().1 < 120.0 && start.elapsed() < LONG {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(own.run("a.value").unwrap(), "Zoë!");
    let seen = own.run("[...new Set(seen)].join(' ')").unwrap();
    assert_eq!(seen, "mousemove+ mousedown mouseup keydown wheel");
}

#[test]
fn the_files_a_page_shows_can_be_had() {
    let open = open("<p>Nothing yet</p>");
    let dot = BASE64_DOT.trim();
    let file = open
        .file(&format!("data:image/gif;base64,{dot}"), LONG)
        .unwrap();
    assert!(file.starts_with(b"GIF89a"), "{file:?}");
    open.site.put("/dot.gif", "image/gif", &file);
    open.site.put(
        "/dot.svg",
        "image/svg+xml",
        b"<svg xmlns='http://www.w3.org/2000/svg'/>",
    );
    open.run(
        "for (const own of ['/dot.gif', '/dot.svg']) document.body.append(Object.assign(new Image(), { src: own }))",
    )
    .unwrap();
    open.settle(LONG).unwrap();
    let before = open.site.asked().len();
    assert_eq!(open.file(&open.site.at("/dot.gif"), LONG).unwrap(), file);
    let svg = open.file(&open.site.at("/dot.svg"), LONG).unwrap();
    assert!(svg.starts_with(b"<svg"), "text comes as it is");
    assert_eq!(
        open.site.asked().len(),
        before,
        "the browser still had them, so the site isn't asked again"
    );
    let blob = open.run("URL.createObjectURL(new Blob(['in the page only']))");
    let blob = blob.unwrap();
    assert_eq!(
        open.file(blob.as_str().unwrap(), LONG).unwrap(),
        b"in the page only"
    );
    let missing = open.file(&open.site.at("/nowhere.png"), LONG).unwrap_err();
    assert!(matches!(missing, CantBrowse::Nothing(_)), "{missing}");
}

#[test]
fn a_page_from_disk_shows_files_beside_it() {
    let folder = tempfile::tempdir().unwrap();
    let dot = zoba_decode(BASE64_DOT);
    std::fs::write(folder.path().join("a dot.gif"), &dot).unwrap();
    std::fs::write(folder.path().join("other.gif"), &dot).unwrap();
    let page = folder.path().join("page.html");
    std::fs::write(
        &page,
        "<div style=\"background:url('a dot.gif');height:9px\">Dot</div>",
    )
    .unwrap();
    let open = open("<p>Nothing yet</p>");
    let address = format!("file://{}", page.display());
    open.go(&address, LONG).unwrap();
    let shown = open.run("getComputedStyle(document.querySelector('div')).backgroundImage");
    let shown = shown.unwrap();
    let shown = shown.as_str().unwrap();
    let shown = shown.trim_start_matches("url(\"").trim_end_matches("\")");
    assert_eq!(open.file(shown, LONG).unwrap(), dot);
    // One that the page doesn't show is none of its business.
    let other = shown.replace("a%20dot", "other");
    assert!(open.file(&other, LONG).is_err());
}

fn zoba_decode(text: &str) -> Vec<u8> {
    super::look::decoded(text).unwrap()
}

/// A picture of one dot.
const BASE64_DOT: &str = "R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";

#[test]
fn zobas_own_scripts_are_out_of_the_pages_sight() {
    let open = open("<p id=own>Here</p><script>window.mine = 1</script>");
    let within = |script: &str| open.within(script, LONG);
    assert_eq!(within("own.textContent").unwrap(), "Here");
    assert_eq!(within("typeof mine").unwrap(), "undefined");
    assert_eq!(
        within("globalThis.yours = 2; Promise.resolve(yours)").unwrap(),
        2
    );
    assert_eq!(open.run("typeof yours").unwrap(), "undefined");
    let wrong = within("nothing.here").unwrap_err();
    assert!(matches!(wrong, CantBrowse::Script(_)), "{wrong}");
}
