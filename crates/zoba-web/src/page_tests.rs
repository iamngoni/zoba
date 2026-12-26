//
//  Zoba
//  page_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for pages, on a site of their own.

use std::{net::TcpListener, ops::Deref};

use proptest::prelude::*;

use super::*;
use crate::testing::{Lent, Site, browser};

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

/// Opens a page with this in its body, on a small screen.
fn open(body: &str) -> Open {
    open_on(SMALL, body)
}

fn open_on(screen: Screen, body: &str) -> Open {
    let html = format!(
        "<!doctype html><title> A page </title><body style='margin:0;font:16px Helvetica'>{body}"
    );
    let site = Site::new(&[("/", &html)]);
    let browser = browser();
    let page = browser.open(screen).unwrap();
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

/// What some JavaScript on the page comes to, as text.
fn told(page: &Page, script: &str) -> String {
    let own = page.run(script).unwrap();
    own.as_str()
        .map_or_else(|| own.to_string(), ToOwned::to_owned)
}

/// Waits until some JavaScript on the page comes to this.
fn until(page: &Page, script: &str, wanted: &str) {
    let start = Instant::now();
    while told(page, script) != wanted {
        assert!(start.elapsed() < LONG, "`{script}` never was {wanted}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_page_is_there_once_it_has_loaded() {
    let own = open("<h1>Hello</h1>");
    assert_eq!(told(&own, "document.title"), "A page");
    assert_eq!(own.address(), own.site.at("/"));
    assert_eq!(own.screen(), SMALL);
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
    own.site.put("/all.zip", "application/zip", b"PK");
    let file = why(&own.site.at("/all.zip"));
    assert!(file.ends_with("it is no page, but something to download"));
    // One that lets everybody wait.
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let silent = (silent.local_addr().unwrap(), silent);
    let late = own.go(&format!("http://{}/", silent.0), Duration::from_secs(1));
    let late = late.unwrap_err().to_string();
    assert!(late.ends_with("nothing came within 1 seconds"), "{late}");
    // It still works after that.
    own.go(&own.site.at("/"), LONG).unwrap();
    assert_eq!(told(&own, "document.title"), "A page");
}

#[test]
fn what_the_browser_says_is_told_in_words() {
    for (own, said) in [
        ("NAME_NOT_RESOLVED", "there is no such address"),
        ("INVALID_URL", "it isn't an address"),
        ("CONNECTION_TIMED_OUT", "nothing answers there"),
        ("EMPTY_RESPONSE", "its server hung up without an answer"),
        ("SSL_PROTOCOL_ERROR", "it doesn't speak https"),
        ("CERT_DATE_INVALID", "its certificate can't be trusted"),
        ("BLOCKED_BY_CLIENT", "blocked by client"),
    ] {
        assert_eq!(spoken(&format!("net::ERR_{own}")), said);
    }
    let here = format!("{} isn't online", crate::HERE);
    assert_eq!(spoken("net::ERR_INTERNET_DISCONNECTED"), here);
}

#[test]
fn a_file_that_the_browser_may_not_see_is_still_there() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("a page.html");
    std::fs::write(&path, "").unwrap();
    let says = |address: &str, blind| unreachable(address, "net::ERR_FILE_NOT_FOUND", blind);
    let here = crate::of_file(&path);
    let why = "Chrome sees little";
    let said = says(&here, Some(why)).to_string();
    assert_eq!(said, format!("{here} can't be opened: {why}"));
    // Others see every file, so it must have gone just now.
    assert!(says(&here, None).to_string().contains("no such file"));
    let gone = says("file:///no/such/page.html", Some(why)).to_string();
    assert!(gone.contains("no such file"), "{gone}");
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
    until(&own, "document.title", "B");
    assert!(own.address().ends_with("/b"));
    // Nor is one that does so a little later what there is to see.
    own.site.put(
        "/c",
        "text/html",
        b"<script>onload = () => setTimeout(() => location.replace('/b'), 100)</script>",
    );
    own.go(&own.site.at("/c"), LONG).unwrap();
    assert_eq!(told(&own, "document.title"), "B");
}

#[test]
fn no_page_opens_others() {
    let own = open("");
    own.site.put(
        "/a",
        "text/html",
        b"<a id=link href='/other' target=_blank>Other</a><script>
            var count = 0;
            setInterval(() => { open('/other'); link.click(); count++ }, 20);
        </script>",
    );
    own.go(&own.site.at("/a"), LONG).unwrap();
    // What Zoba does there doesn't count as a click by somebody.
    own.unroll(None, LONG).unwrap();
    own.run("link.click(); open('/other')").unwrap();
    let count = own.run("count").unwrap();
    until(&own, &format!("count > {count} + 5"), "true");
    let asked = own.site.asked();
    assert!(!asked.iter().any(|own| own.contains("/other")), "{asked:?}");
    assert!(own.address().ends_with("/a"));
}

#[test]
fn a_page_that_breaks_down_takes_nobody_along() {
    let (own, other) = (open(""), open("<p>Fine</p>"));
    let most = Duration::from_secs(10);
    let gone = own.call_for("Page.crash", json!({}), most).unwrap_err();
    assert_eq!(gone, CantBrowse::Gone);
    assert!(own.is_gone());
    assert_eq!(own.run("1"), Err(CantBrowse::Gone));
    let again = own.go(&own.site.at("/"), LONG).unwrap_err();
    assert_eq!(again, CantBrowse::Gone);
    assert_eq!(told(&other, "document.body.innerText"), "Fine");
}

#[test]
fn the_first_page_of_all_can_be_looked_at_as_well() {
    let page = browser().open(SMALL).unwrap();
    assert_eq!(page.address(), "about:blank");
    let count = |page: &Page| page.within("zoba.find('body').length", LONG);
    assert_eq!(count(&page).unwrap(), 1);
    assert_eq!(count(&page).unwrap(), 1);
}

#[test]
fn pages_and_pictures_are_named_in_few_words() {
    let own = open("");
    assert_eq!(
        format!("{:?}", own.page),
        format!("Page({:?})", own.address())
    );
    let seen = own.picture(Part::Seen).unwrap();
    let words = format!("{seen:?}");
    assert!(words.starts_with(&format!("Picture {{ bytes: {}, ", seen.file.len())));
    assert!(words.len() < 120, "{words}");
}

#[test]
fn boxes_that_stop_everything_are_answered() {
    let own = open("");
    assert_eq!(own.run("confirm('Sure?')").unwrap(), true);
    assert_eq!(own.run("prompt('Name?', 'Ada')").unwrap(), "Ada");
}

#[test]
fn things_are_found_wherever_they_are() {
    let own = open(
        "<button style='display:none'>Hidden</button><button>Seen</button><my-el></my-el>
         <script>customElements.define('my-el', class extends HTMLElement {
             constructor() { super(); this.attachShadow({mode: 'open'}).innerHTML = '<i>Inside</i>'; }
         })</script>",
    );
    let first = |what: &str| {
        let script = format!("zoba.find('{what}')[0]?.textContent ?? null");
        own.within(&script, LONG).unwrap()
    };
    // What is seen goes before what is folded away.
    assert_eq!(first("button"), "Seen");
    assert_eq!(first("i"), "Inside");
    assert_eq!(first("b"), Json::Null);
    assert_eq!(first("!"), Json::Null);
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
    // What is beside the page has nothing to show.
    let below = Area {
        x: 0.0,
        y: 900.0,
        w: 400.0,
        h: 200.0,
    };
    let below = own.picture(Part::Area(below)).unwrap();
    assert_eq!(size_of(&below), (400, 200));
    let below = image::load_from_memory(&below.file).unwrap().into_rgba8();
    let ends = [99, 100].map(|y| below.get_pixel(200, y).0[3]);
    assert_eq!(ends, [255, 0]);
    let none = own.picture(Part::Of("#none")).unwrap_err().to_string();
    assert!(none.contains("it takes no room"), "{none}");
    assert!(own.picture(Part::Of("#nothing")).is_err());
    // On a sharp screen there is more to see, and very long pages still fit.
    let sharp = Screen {
        density: 2.0,
        ..SMALL
    };
    let own = open_on(sharp, "<div style='height:20000px'></div>");
    assert_eq!(size_of(&own.picture(Part::Seen).unwrap()), (800, 600));
    let long = size_of(&own.picture(Part::All).unwrap());
    assert!((15_990..=16_000).contains(&long.1), "{long:?}");
}

#[test]
fn long_pages_have_no_seams() {
    // Parts of it end between two pixels when it is made smaller to fit.
    let sharp = Screen {
        density: 2.0,
        ..SMALL
    };
    let own = open_on(
        sharp,
        "<style>html{background:#fff} body{margin:0;height:9000px;background:#C8562F}</style>",
    );
    let all = own.picture(Part::All).unwrap();
    let all = image::load_from_memory(&all.file).unwrap().into_rgba8();
    assert!(all.height() >= 15_990, "{}", all.height());
    let others = all.pixels().filter(|own| own.0 != [0xC8, 0x56, 0x2F, 0xFF]);
    assert_eq!(others.count(), 0);
}

#[test]
fn what_is_cut_out_has_nothing_behind_it() {
    let own = open(
        "<div style='height:500px'></div>
         <i id=own style='display:block;width:60px;height:40px;border-radius:20px;background:#C8562F'></i>
         <div style='height:3000px'></div>",
    );
    let read = |file: &[u8]| image::load_from_memory(file).unwrap().into_rgba8();
    let area = Area {
        x: 0.0,
        y: 500.0,
        w: 60.0,
        h: 40.0,
    };
    let cut = read(&own.cut(area, 2.0).unwrap());
    assert_eq!(cut.dimensions(), (120, 80));
    assert_eq!(cut.get_pixel(60, 40).0, [0xC8, 0x56, 0x2F, 0xFF]);
    assert_eq!(cut.get_pixel(0, 0).0[3], 0, "nothing is behind its corners");
    // It is in several parts when the screen can't show it at once.
    let long = Area {
        y: 0.0,
        h: 2_000.0,
        ..area
    };
    let long = read(&own.cut(long, 1.0).unwrap());
    assert_eq!(long.dimensions(), (60, 2_000));
    let rows = (0..2_000).filter(|y| long.get_pixel(30, *y).0[3] > 0);
    let rows: Vec<_> = rows.collect();
    assert_eq!(rows, (500..540).collect::<Vec<_>>());
    // Afterwards the page has its ground again.
    let seen = read(&own.picture(Part::Seen).unwrap().file);
    assert_eq!(seen.get_pixel(0, 0).0, [0xFF; 4]);
}

#[test]
fn phones_get_the_page_for_phones() {
    let page = "<meta name=viewport content='width=device-width'><p>Hi</p>";
    let about = "[innerWidth, matchMedia('(prefers-color-scheme: dark)').matches,
                  navigator.maxTouchPoints, devicePixelRatio]";
    let own = open(page);
    assert_eq!(own.run(about).unwrap(), json!([400, false, 0, 1]));
    let phone = Screen {
        w: 390,
        h: 800,
        density: 3.0,
        is_touched: true,
        is_dark: true,
    };
    let own = open_on(phone, page);
    assert_eq!(own.screen(), phone);
    assert_eq!(own.run(about).unwrap(), json!([390, true, 5, 3]));
    let asked = own.site.asked();
    let first = asked.iter().find(|own| own.contains("GET / ")).unwrap();
    assert!(
        first.contains("android") && first.contains("mobile"),
        "{first}"
    );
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
    // Not everybody throws errors.
    let said = |script: &str| own.run(script).unwrap_err().to_string();
    assert_eq!(said("throw 'words'"), "the script failed: words");
    assert_eq!(said("throw null"), "the script failed: Uncaught");
    // A page can't get at Zoba's own tools, or break them.
    assert_eq!(own.run("typeof zoba").unwrap(), "undefined");
    own.run("document.querySelector = () => { throw 1 }; Array.prototype.filter = null")
        .unwrap();
    let found = own.within("zoba.find('body').length", LONG);
    assert_eq!(found.unwrap(), 1);
}

#[test]
fn devtools_commands_go_to_this_page() {
    let own = open("<h1>Hello</h1>");
    let ask = json!({"expression": "document.body.innerText", "returnByValue": true});
    let answer = own.command("Runtime.evaluate", ask).unwrap();
    assert_eq!(answer["result"]["value"], "Hello");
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
fn the_files_a_page_shows_can_be_had() {
    let open = open("<p>Nothing yet</p>");
    let file = open
        .file(&format!("data:image/gif;base64,{DOT}"), LONG)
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
    // Not every file is a picture.
    let page = open.file(&open.site.at("/"), LONG).unwrap();
    assert!(page.starts_with(b"<!doctype html>"), "{page:?}");
    let missing = open.file(&open.site.at("/nowhere.png"), LONG).unwrap_err();
    assert!(matches!(missing, CantBrowse::Nothing(_)), "{missing}");
}

#[test]
fn a_page_from_disk_shows_files_beside_it() {
    let folder = tempfile::tempdir().unwrap();
    let dot = decoded(DOT);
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

fn decoded(text: &str) -> Vec<u8> {
    look::decoded(text).unwrap()
}

/// A picture of one dot.
const DOT: &str = "R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";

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

/// Some room above or below something on a page, so that nobody sees it from
/// its top.
const ROOM: &str = "<div style='height:900px'></div>";

/// Calls this with whether something is seen, whenever that changes.
const WATCH: &str = "<script>const watch = (what, then, share = 0.5) => {
    for (const own of document.querySelectorAll(what))
        new IntersectionObserver(([one]) => then(own, one.isIntersecting), { threshold: share }).observe(own);
}</script>";

/// Goes through a page, and has it look as it did when it could be seen best.
fn walk(own: &Page) {
    own.unroll(None, LONG).unwrap();
    recall(own);
}

fn recall(own: &Page) {
    own.within("globalThis.back = zoba.recall(); 0", LONG)
        .unwrap();
}

/// Has it look again as the page itself wants it.
fn put_back(own: &Page) {
    own.within("back(); 0", LONG).unwrap();
}

#[test]
fn something_moves_until_it_stands_still() {
    const SLIDE: &str = "<style>@keyframes slide{to{transform:translateX(200px)}}
        i{display:block;width:50px;height:50px;background:red}</style>";
    let own = open("<h1>Hello</h1>");
    assert!(own.still(LONG).unwrap());
    let own = open(&format!(
        "{SLIDE}<i style='animation:slide 1s infinite'></i>"
    ));
    assert!(!own.still(Duration::from_millis(300)).unwrap());
    let own = open(&format!(
        "{SLIDE}<i style='animation:slide .6s forwards'></i>"
    ));
    assert!(own.still(LONG).unwrap());
    let at = told(
        &own,
        "document.querySelector('i').getBoundingClientRect().x",
    );
    assert_eq!(at, "200");
}

#[test]
fn what_scripts_begin_is_waited_for_unless_it_never_ends() {
    let own = open(&format!(
        "{ROOM}<p id=own style='opacity:0;transition:opacity .7s'>Hello</p>{ROOM}{WATCH}
         <script>watch('p', (own, isSeen) => {{ if (isSeen) own.style.opacity = 1 }});
         document.body.animate({{ color: ['red', 'blue'] }}, {{ duration: 90, iterations: Infinity }})</script>",
    ));
    own.within("zoba.way(null), zoba.step(700)", LONG).unwrap();
    let start = Instant::now();
    own.within("zoba.rest(9000)", LONG).unwrap();
    assert_eq!(told(&own, "getComputedStyle(own).opacity"), "1");
    // The other one goes on for ever.
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn what_comes_late_is_there_after_going_through_the_page() {
    let own = open(
        "<div style='height:3000px'></div><p id=late>…</p>
         <div style='width:100px;overflow:hidden'><img loading=lazy src='/beside.gif' style='margin-left:9000px'></div>
         <script>new IntersectionObserver(([one]) => { if (one.isIntersecting) late.textContent = 'Here' })
             .observe(late)</script>",
    );
    own.site.put("/beside.gif", "image/gif", &decoded(DOT));
    assert_eq!(told(&own, "late.textContent"), "…");
    own.unroll(None, LONG).unwrap();
    assert_eq!(told(&own, "late.textContent"), "Here");
    assert_eq!(told(&own, "scrollY"), "0");
    // Nobody would ever have got to see that one.
    let asked = own.site.asked().join("\n");
    assert!(asked.contains("/beside.gif"), "{asked}");
}

/// Sections of a page that know whether somebody was there.
fn sections(count: usize) -> String {
    let all: Vec<String> = (0..count)
        .map(|nth| format!("<section id=s{nth} style='height:300px'>{nth}</section>"))
        .collect();
    let all = all.concat();
    format!(
        "{all}{WATCH}<script>watch('section', (own, isSeen) => {{
             if (isSeen) own.dataset.seen = 'yes';
         }}, 0.1)</script>"
    )
}

const UNSEEN: &str =
    "[...document.querySelectorAll('section:not([data-seen])')].map((own) => own.id).join(' ')";

#[test]
fn a_long_page_is_seen_to_its_end_with_little_time() {
    let own = open(&sections(14));
    let start = Instant::now();
    own.unroll(None, Duration::from_millis(500)).unwrap();
    assert_eq!(told(&own, UNSEEN), "");
    assert!(start.elapsed() < LONG / 2);
}

#[test]
fn only_the_wanted_part_of_a_page_is_gone_to() {
    let own = open(&sections(12));
    own.unroll(Some("#s8"), LONG).unwrap();
    assert_eq!(told(&own, UNSEEN), "s1 s2 s3 s4 s5 s6 s10 s11");
    assert_eq!(told(&own, "scrollY"), "0");
    // One that only comes later is looked for on the way down.
    let own = open(&format!(
        "{}<script>watch('#s4', (own, isSeen) => {{
             if (!isSeen || document.querySelector('#late')) return;
             s4.insertAdjacentHTML('afterend', '<p id=late style=\"height:100px\">Late</p>');
         }})</script>",
        sections(12)
    ));
    own.unroll(Some("#late"), LONG).unwrap();
    assert_eq!(told(&own, "late.textContent"), "Late");
    assert_eq!(told(&own, UNSEEN), "s6 s7 s8 s9 s10 s11");
}

#[test]
fn a_page_that_scrolls_inside_is_gone_through_as_well() {
    let own = open(&format!(
        "<style>html,body{{height:100%;overflow:hidden}}</style>
         <nav style='height:100px'></nav><main id=main style='height:200px;overflow:auto'>{}</main>",
        sections(6)
    ));
    own.unroll(None, LONG).unwrap();
    assert_eq!(told(&own, UNSEEN), "");
    assert_eq!(told(&own, "main.scrollTop"), "0");
}

#[test]
fn what_fades_away_again_is_as_it_was_seen() {
    let own = open(&format!(
        "<style>p{{opacity:0;transition:.2s}} .on{{opacity:1}}
         #tall{{position:relative;height:900px}} #tall::after{{content:'';position:absolute;inset:0;opacity:var(--fade, 0)}}</style>
         {ROOM}<p class=again>Hello</p><p class=once>Hello</p><b id=count>0</b>{ROOM}<div id=tall></div>{ROOM}{WATCH}
         <script>watch('.again', (own, isSeen) => own.classList.toggle('on', isSeen));
         watch('.once', (own, isSeen) => {{ if (isSeen) own.classList.add('on') }});
         watch('#count', (own, isSeen) => own.textContent = isSeen ? '1,977' : '0');
         watch('#tall', (own, isSeen) => own.style.setProperty('--fade', isSeen ? 1 : 0), 0.2)</script>",
    ));
    let now = "[...document.querySelectorAll('p')].map((own) => getComputedStyle(own).opacity)
        .concat(getComputedStyle(tall, '::after').opacity, count.textContent).join(' ')";
    own.unroll(None, LONG).unwrap();
    until(&own, now, "0 1 0 0");
    recall(&own);
    assert_eq!(told(&own, now), "1 1 1 1,977");
    put_back(&own);
    until(&own, now, "0 1 0 0");
}

#[test]
fn what_belongs_together_is_from_one_moment() {
    // Both can be seen best at other times when each is looked at alone.
    let own = open(&format!(
        "{ROOM}<div style='height:180px'><i id=a>0</i><i id=b style='display:block;margin-top:140px'>0</i></div>{ROOM}
         <script>addEventListener('scroll', () => a.textContent = b.textContent = Math.round(scrollY))</script>",
    ));
    walk(&own);
    let [a, b] = ["a.textContent", "b.textContent"].map(|own_| told(&own, own_));
    assert_eq!(a, b);
    let at: f64 = a.parse().unwrap();
    assert!((780.0..=900.0).contains(&at), "all of it is seen at {at}");
}

#[test]
fn what_is_seen_from_the_top_is_as_it_is_there() {
    let own = open(&format!(
        "<style>#bar{{position:fixed;top:0;left:0;width:100%;height:80px}} .small{{height:40px!important}}
         #up{{position:fixed;bottom:9px;right:9px;opacity:0}} #tip{{position:fixed;top:99px;left:9px;display:none}}
         .on{{opacity:1!important;display:block!important}}
         #bird{{position:absolute;top:250px;height:100px;width:20px}}</style>
         <div id=bar></div><i id=up>Up</i><i id=tip>Tip</i><i id=bird></i>{ROOM}{ROOM}{ROOM}
         <script>addEventListener('scroll', () => {{
             const isDown = scrollY > 50;
             bar.classList.toggle('small', isDown);
             up.classList.toggle('on', isDown);
             tip.classList.toggle('on', isDown);
             bird.style.transform = `translateY(${{scrollY}}px)`;
         }})</script>",
    ));
    walk(&own);
    let now =
        "[bar.offsetHeight, up.className, tip.className, bird.getBoundingClientRect().top].join()";
    assert_eq!(told(&own, now), "80,,,250");
}

#[test]
fn drawings_that_were_emptied_stay_so() {
    let own = open(&format!(
        "{ROOM}<canvas id=own width=100 height=50></canvas>{ROOM}{WATCH}
         <script>watch('canvas', (own, isSeen) => own.width = isSeen ? 120 : 0)</script>",
    ));
    walk(&own);
    assert_eq!(told(&own, "own.width"), "0");
}

/// What a part of a page may do when somebody gets there, and leaves again.
const HABITS: [&str; 6] = [
    "own.classList.toggle('on', isSeen)",
    "own.style.opacity = isSeen ? 1 : 0.2",
    "if (isSeen) own.textContent = 'Seen'",
    "own.textContent = isSeen ? 'Seen' : 'Gone'",
    "own.hidden = !isSeen && own.dataset.was === 'yes'; own.dataset.was = 'yes'",
    "own.style.transform = isSeen ? '' : 'translateX(300px)'",
];

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 6,
        failure_persistence: None,
        rng_seed: proptest::test_runner::RngSeed::Fixed(26),
        ..ProptestConfig::default()
    })]

    #[test]
    fn a_page_is_as_it_was_after_it_was_looked_at(
        habits in prop::collection::vec((0..HABITS.len(), 20..500_u32), 3..9)
    ) {
        let parts: Vec<String> = habits.iter().enumerate().map(|(nth, (habit, high))| {
            format!(
                "<p id=p{nth} style='height:{high}px'>{nth}</p><script>new IntersectionObserver(([one]) => {{
                     const [own, isSeen] = [p{nth}, one.isIntersecting]; {}
                 }}, {{ threshold: 0.3 }}).observe(p{nth})</script>",
                HABITS[*habit]
            )
        }).collect();
        let own = open(&format!("<style>.on{{color:red}}</style>{}", parts.concat()));
        own.unroll(None, LONG).unwrap();
        let html = "document.documentElement.outerHTML";
        let before = told(&own, html);
        // Without anything in between that the page could answer to.
        let after = own.within(&format!("zoba.recall()(); {html}"), LONG).unwrap();
        prop_assert_eq!(after.as_str().unwrap(), before);
    }
}
